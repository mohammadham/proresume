//! Mirror of Front\CheckoutController (membership checkout, trial/free/offline
//! flows and the store() user provisioning) plus the web login route.

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Json, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::config::site::Site;
use crate::http::handlers::misc;
use crate::support::helpers;
use crate::support::i18n;
use crate::support::mail;
use crate::support::rows::LanguageRow;

fn push_error(errors: &mut Map<String, Value>, field: &str, message: impl Into<String>) {
    let entry = errors
        .entry(field.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(arr) = entry.as_array_mut() {
        arr.push(Value::String(message.into()));
    }
}

pub(crate) async fn current_lang(session: &Session) -> laravel::Result<LanguageRow> {
    let selected: Option<LanguageRow> = if let Some(code) = session.get::<String>("lang") {
        db::query!("SELECT id, name, code, is_default, rtl FROM languages WHERE code = {code} LIMIT 1")
            .select_one_as::<LanguageRow>()
            .await?
    } else {
        None
    };
    if let Some(l) = selected {
        return Ok(l);
    }
    db::query!("SELECT id, name, code, is_default, rtl FROM languages WHERE is_default = 1 LIMIT 1")
        .select_one_as::<LanguageRow>()
        .await?
        .or_abort(500)
}

pub(crate) fn trans(lang: &LanguageRow, key: &str) -> String {
    i18n::trans(lang.code.as_deref().unwrap_or("en"), key)
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CheckoutExtendedRow {
    #[serde(rename = "language_id")]
    language_id: i64,
    #[serde(rename = "base_currency_symbol")]
    base_currency_symbol: Option<String>,
    #[serde(rename = "base_currency_symbol_position")]
    base_currency_symbol_position: String,
    #[serde(rename = "base_currency_text")]
    base_currency_text: Option<String>,
    #[serde(rename = "base_currency_text_position")]
    base_currency_text_position: String,
    #[serde(rename = "base_currency_rate")]
    base_currency_rate: String,
    #[serde(rename = "contact_addresses")]
    contact_addresses: Option<String>,
    #[serde(rename = "contact_numbers")]
    contact_numbers: Option<String>,
    #[serde(rename = "contact_mails")]
    contact_mails: Option<String>,
    #[serde(rename = "package_features")]
    package_features: Option<String>,
    #[serde(rename = "is_smtp")]
    is_smtp: i64,
    #[serde(rename = "to_mail")]
    to_mail: Option<String>,
    #[serde(rename = "from_mail")]
    from_mail: Option<String>,
    #[serde(rename = "from_name")]
    from_name: Option<String>,
}

async fn extended_for(lang_id: i64) -> laravel::Result<CheckoutExtendedRow> {
    db::query!(
        "SELECT language_id, CAST(base_currency_symbol AS CHAR) AS base_currency_symbol, base_currency_symbol_position, base_currency_text, base_currency_text_position, CAST(base_currency_rate AS CHAR) AS base_currency_rate, CAST(contact_addresses AS CHAR) AS contact_addresses, CAST(contact_numbers AS CHAR) AS contact_numbers, CAST(contact_mails AS CHAR) AS contact_mails, CAST(package_features AS CHAR) AS package_features, is_smtp, CAST(to_mail AS CHAR) AS to_mail, CAST(from_mail AS CHAR) AS from_mail, CAST(from_name AS CHAR) AS from_name FROM basic_extendeds WHERE language_id = {lang_id} LIMIT 1"
    )
    .select_one_as::<CheckoutExtendedRow>()
    .await?
    .or_abort(500)
}

#[derive(Debug, Serialize, db::FromRow)]
struct PackageCheckoutRow {
    id: i64,
    title: Option<String>,
    price: f64,
    features: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct IdRow {
    id: i64,
}

#[derive(Debug, Serialize, db::FromRow)]
struct LangSeedRow {
    name: String,
    code: String,
    is_default: i64,
    rtl: i64,
    keywords: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct TitleRow {
    website_title: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct CouponLimitRow {
    maximum_uses_limit: Option<String>,
    total_uses: Option<String>,
}

/// `uniqidReal(n)`: n random alphanumeric characters (PHP helper).
/// Uses the operating system's secure random source.
fn uniqid_real(len: usize) -> String {
    laravel::str::random(len)
}

/// Convert a `d-m-Y` checkout date into the `Y-m-d` MariaDB DATE value.
fn dmy_to_ymd(raw: &str) -> Option<String> {
    let parts: Vec<&str> = raw.trim().split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let d: u32 = parts[0].trim().parse().ok()?;
    let m: u32 = parts[1].trim().parse().ok()?;
    let y: i32 = parts[2].trim().parse().ok()?;
    Some(format!("{:04}-{:02}-{:02}", y, m, d))
}

#[laravel::input]
#[validate(anyone)]
pub struct CheckoutInput {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub district: Option<String>,
    pub address: Option<String>,
    pub post_code: Option<String>,
    pub company_name: Option<String>,
    pub price: Option<String>,
    pub package_id: Option<String>,
    pub package_type: Option<String>,
    pub payment_method: Option<String>,
    pub is_receipt: Option<String>,
    pub trial_days: Option<String>,
    pub start_date: Option<String>,
    pub expire_date: Option<String>,
    pub receipt: Option<UploadedFile>,
}

/// Everything CheckoutController@store needs from the request.
pub(crate) struct StoreArgs {
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    username: String,
    password_hash: String,
    status: i64,
    address: Option<String>,
    city: Option<String>,
    state: Option<String>,
    country: Option<String>,
    zip_code: Option<String>,
    payment_method: String,
    transaction_id: String,
    transaction_details: Option<String>,
    amount: f64,
    package_price: f64,
    package_id: i64,
    package_features: Option<String>,
    is_trial: i64,
    trial_days: i64,
    receipt: Option<String>,
    start_date: Option<String>,
    expire_date: Option<String>,
    settings_json: String,
    currency: String,
    currency_symbol: String,
    website_title: String,
    coupon: Option<String>,
    coupon_amount: f64,
    language_id: i64,
    site_url: String,
    mode: String,
}

/// Rebuild StoreArgs from the checkout payload saved on the transaction.
pub(crate) fn store_args_from_payload(
    p: &Value,
    transaction_id: &str,
    transaction_details: String,
) -> Option<StoreArgs> {
    let s = |key: &str| p.get(key).and_then(|v| v.as_str()).map(|v| v.to_string());
    let opt = |key: &str| s(key).filter(|v| !v.is_empty());
    Some(StoreArgs {
        first_name: s("first_name")?,
        last_name: s("last_name")?,
        email: s("email")?,
        phone: s("phone")?,
        username: s("username")?,
        password_hash: s("password_hash")?,
        status: p.get("status").and_then(|v| v.as_i64()).unwrap_or(1),
        address: opt("address"),
        city: opt("city"),
        state: opt("state"),
        country: opt("country"),
        zip_code: opt("zip_code"),
        payment_method: s("payment_method")?,
        transaction_id: transaction_id.to_string(),
        transaction_details: Some(transaction_details),
        amount: p.get("price").and_then(|v| v.as_f64())?,
        package_price: p.get("package_price").and_then(|v| v.as_f64()).unwrap_or(0.0),
        package_id: p.get("package_id").and_then(|v| v.as_i64())?,
        package_features: s("package_features"),
        is_trial: p.get("is_trial").and_then(|v| v.as_i64()).unwrap_or(0),
        trial_days: p.get("trial_days").and_then(|v| v.as_i64()).unwrap_or(0),
        receipt: None,
        start_date: s("start_date"),
        expire_date: s("expire_date"),
        settings_json: s("settings_json").unwrap_or_else(|| "{}".to_string()),
        currency: s("currency").unwrap_or_else(|| "USD".to_string()),
        currency_symbol: s("currency_symbol").unwrap_or_default(),
        website_title: s("website_title").unwrap_or_default(),
        coupon: opt("coupon"),
        coupon_amount: p.get("coupon_amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
        language_id: p.get("language_id").and_then(|v| v.as_i64()).unwrap_or(0),
        site_url: s("site_url").unwrap_or_default(),
        mode: s("mode").filter(|m| !m.is_empty()).unwrap_or_else(|| "online".to_string()),
    })
}

async fn send_invoice(invoice: &mail::InvoiceMail<'_>) {
    if let Err(e) = mail::send_invoice_email(invoice).await {
        tracing::warn!("invoice email failed: {}", e);
    }
}

/// Mirror of CheckoutController@store: finds or creates the user and all of the
/// default rows a new account gets (languages, home texts, membership,
/// permissions, basic settings, days, user gateways, email templates).
pub(crate) async fn store(args: StoreArgs) -> laravel::Result<i64> {
    let username = args.username.clone();
    let existing = db::query!("SELECT id FROM users WHERE username = {username} LIMIT 1")
        .select_one_as::<IdRow>()
        .await?;

    let user_id = match existing {
        Some(row) => row.id,
        None => {
            let first_name = args.first_name.clone();
            let last_name = args.last_name.clone();
            let email = args.email.clone();
            let phone = args.phone.clone();
            let username = args.username.clone();
            let password_hash = args.password_hash.clone();
            let status = args.status;
            let address = args.address.clone();
            let city = args.city.clone();
            let state = args.state.clone();
            let country = args.country.clone();
            let zip_code = args.zip_code.clone();
            let token = uniqid_real(32);
            let new_id = db::query!(
                "INSERT INTO users (first_name, last_name, email, phone, username, password, status, address, city, state, country, zip_code, verification_link, created_at, updated_at) VALUES ({first_name}, {last_name}, {email}, {phone}, {username}, {password_hash}, {status}, {address}, {city}, {state}, {country}, {zip_code}, {token}, NOW(), NOW())"
            )
            .insert_returning_id()
            .await?
            .or_abort(500)?;

            let lang_count = db::query!(
                "SELECT COUNT(*) FROM user_languages WHERE user_id = {new_id} AND is_default = 1"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
            if lang_count == 0 {
                let admin_langs = db::query!(
                    "SELECT name, code, is_default, rtl, CAST(customer_keywords AS CHAR) AS keywords FROM languages ORDER BY id"
                )
                .select_as::<LangSeedRow>()
                .await?;
                for lang in admin_langs {
                    let name = lang.name;
                    let code = lang.code;
                    let is_default = lang.is_default;
                    let rtl = lang.rtl;
                    let keywords = lang.keywords;
                    let language_id = db::query!(
                        "INSERT INTO user_languages (name, code, is_default, rtl, user_id, type, keywords, created_at, updated_at) VALUES ({name}, {code}, {is_default}, {rtl}, {new_id}, 'admin', {keywords}, NOW(), NOW())"
                    )
                    .insert_returning_id()
                    .await?
                    .or_abort(500)?;
                    db::query!(
                        "INSERT INTO user_home_page_texts (user_id, language_id, created_at, updated_at) VALUES ({new_id}, {language_id}, NOW(), NOW())"
                    )
                    .insert()
                    .await?;
                }
            }

            let package_price = args.package_price;
            let discount = args.coupon_amount;
            let coupon = args.coupon.clone();
            let amount = args.amount;
            let currency = args.currency.clone();
            let currency_symbol = args.currency_symbol.clone();
            let payment_method = args.payment_method.clone();
            let transaction_id = args.transaction_id.clone();
            let status = args.status;
            let is_trial = args.is_trial;
            let trial_days = args.trial_days;
            let receipt = args.receipt.clone();
            let transaction_details = args.transaction_details.clone();
            let settings = args.settings_json.clone();
            let package_id = args.package_id;
            let new_id_2 = new_id;
            let start_date = args.start_date.clone();
            let expire_date = args.expire_date.clone();
            db::query!(
                "INSERT INTO memberships (package_price, discount, coupon_code, price, currency, currency_symbol, payment_method, transaction_id, status, is_trial, trial_days, receipt, transaction_details, settings, package_id, user_id, start_date, expire_date, created_at, updated_at) VALUES ({package_price}, {discount}, {coupon}, {amount}, {currency}, {currency_symbol}, {payment_method}, {transaction_id}, {status}, {is_trial}, {trial_days}, {receipt}, {transaction_details}, {settings}, {package_id}, {new_id_2}, {start_date}, {expire_date}, NOW(), NOW())"
            )
            .insert()
            .await?;

            let mut features = helpers::json_array(args.package_features.as_deref());
            features.push("Contact".to_string());
            features.push("Footer Mail".to_string());
            features.push("Profile Listing".to_string());
            let permissions = serde_json::to_string(&features).unwrap_or_else(|_| "[]".to_string());
            let package_id_2 = args.package_id;
            let new_id_3 = new_id;
            db::query!(
                "INSERT INTO user_permissions (package_id, user_id, permissions, created_at, updated_at) VALUES ({package_id_2}, {new_id_3}, {permissions}, NOW(), NOW())"
            )
            .insert()
            .await?;

            let email = args.email.clone();
            let website_title = args.website_title.clone();
            let from_name = args.username.clone();
            let new_id_4 = new_id;
            db::query!(
                "INSERT INTO user_basic_settings (user_id, email, website_title, from_name, created_at, updated_at) VALUES ({new_id_4}, {email}, {website_title}, {from_name}, NOW(), NOW())"
            )
            .insert()
            .await?;

            let days = [
                ("Sunday", 0),
                ("Monday", 1),
                ("Tuesday", 2),
                ("Wednesday", 3),
                ("Thursday", 4),
                ("Friday", 5),
                ("Saturday", 6),
            ];
            for (day, index) in days {
                let new_id_d = new_id;
                db::query!(
                    "INSERT INTO user_days (user_id, day, `index`, created_at, updated_at) VALUES ({new_id_d}, {day}, {index}, NOW(), NOW())"
                )
                .insert()
                .await?;
            }

            let payment_keywords = [
                ("flutterwave", "Flutterwave"),
                ("razorpay", "Razorpay"),
                ("paytm", "Paytm"),
                ("paystack", "Paystack"),
                ("instamojo", "Instamojo"),
                ("stripe", "Stripe"),
                ("paypal", "Paypal"),
                ("mollie", "Mollie"),
                ("mercadopago", "Mercadopago"),
                ("authorize.net", "Authorize.net"),
            ];
            for (keyword, name) in payment_keywords {
                let new_id_g = new_id;
                db::query!(
                    "INSERT INTO user_payment_gateways (title, user_id, details, keyword, subtitle, name, type, information, created_at, updated_at) VALUES (NULL, {new_id_g}, NULL, {keyword}, NULL, {name}, 'automatic', NULL, NOW(), NOW())"
                )
                .insert()
                .await?;
            }

            for template in ["email_verification", "appointment_booking_notification", "reset_password"] {
                let subject = template.replace('_', " ");
                let new_id_t = new_id;
                db::query!(
                    "INSERT INTO user_email_templates (user_id, email_type, email_subject, email_body, created_at, updated_at) VALUES ({new_id_t}, {template}, {subject}, '<p></p>', NOW(), NOW())"
                )
                .insert()
                .await?;
            }

            // Account verification email (MegaMailer with `email_verification`).
            // A mail failure must not roll back a created account, like PHP.
            if let Err(e) = mail::send_verification_email(
                args.language_id,
                &args.site_url,
                &args.mode,
                &email,
                &first_name,
                &token,
                &website_title,
            )
            .await
            {
                tracing::warn!("verification email failed: {}", e);
            }

            new_id
        }
    };

    if let Some(code) = args.coupon.clone() {
        db::query!(
            "UPDATE coupons SET total_uses = CAST(total_uses AS UNSIGNED) + 1, updated_at = NOW() WHERE code = {code}"
        )
        .update()
        .await?;
    }
    Ok(user_id)
}

pub async fn membership_checkout(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    // `validate` (unlike `parse`) can decode the uploaded receipt file.
    let input = request.validate::<CheckoutInput>().await?;
    let base = site.base_url();
    let first_name = input.first_name.clone().unwrap_or_default().trim().to_string();
    let last_name = input.last_name.clone().unwrap_or_default().trim().to_string();
    let username = input.username.clone().unwrap_or_default().trim().to_string();
    let password = input.password.clone().unwrap_or_default();
    let email = input.email.clone().unwrap_or_default().trim().to_string();
    let phone = input.phone.clone().unwrap_or_default().trim().to_string();
    let city = input.city.clone().unwrap_or_default().trim().to_string();
    let country = input.country.clone().unwrap_or_default().trim().to_string();
    let district = input.district.clone().unwrap_or_default().trim().to_string();
    let address = input.address.clone().unwrap_or_default().trim().to_string();
    let post_code = input.post_code.clone().unwrap_or_default().trim().to_string();
    let package_id_raw = input.package_id.clone().unwrap_or_default().trim().to_string();
    let package_type = input
        .package_type
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "regular".to_string());
    let payment_method = input.payment_method.clone().unwrap_or_default().trim().to_string();
    let price_raw = input.price.clone().unwrap_or_default().trim().to_string();
    let is_receipt_flag = input.is_receipt.as_deref().map(|s| s.trim() == "1").unwrap_or(false);
    let trial_days: i64 = input.trial_days.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(0);

    let mut errors = Map::new();
    if first_name.is_empty() {
        push_error(&mut errors, "first_name", "The first name field is required.");
    }
    if last_name.is_empty() {
        push_error(&mut errors, "last_name", "The last name field is required.");
    }
    if username.is_empty() {
        push_error(&mut errors, "username", "The username field is required.");
    }
    if password.is_empty() {
        push_error(&mut errors, "password", "The password field is required.");
    }
    if email.is_empty() {
        push_error(&mut errors, "email", "The email field is required.");
    } else if !helpers::is_valid_email(&email) {
        push_error(&mut errors, "email", "The email field must be a valid email address.");
    }
    if phone.is_empty() {
        push_error(&mut errors, "phone", "The phone field is required.");
    }
    if city.is_empty() {
        push_error(&mut errors, "city", "The city field is required.");
    }
    if country.is_empty() {
        push_error(&mut errors, "country", "The country field is required.");
    }
    if price_raw.is_empty() {
        push_error(&mut errors, "price", "The price field is required.");
    }
    if is_receipt_flag {
        match &input.receipt {
            None => push_error(
                &mut errors,
                "receipt",
                "The receipt field image is required when instruction required receipt image",
            ),
            Some(file) => {
                // Check the file's real content type, not the name the client sent.
                let mime_ok = matches!(file.content_type(), Some("image/jpeg") | Some("image/png"));
                if !mime_ok {
                    push_error(&mut errors, "receipt", "The receipt field must be a file of type: jpeg, jpg, png.");
                }
            }
        }
    }
    if !errors.is_empty() {
        return Ok(Json(json!({"errors": errors}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }

    let lang = current_lang(&session).await?;
    let coupon_code: Option<String> = session.get::<String>("coupon");

    // Coupon maximum-use guard (CheckoutController@checkout, first block).
    if let Some(code) = coupon_code.clone() {
        let row = db::query!(
            "SELECT CAST(maximum_uses_limit AS CHAR) AS maximum_uses_limit, CAST(total_uses AS CHAR) AS total_uses FROM coupons WHERE code = {code} LIMIT 1"
        )
        .select_one_as::<CouponLimitRow>()
        .await?;
        if let Some(c) = row {
            let total: i64 = c.total_uses.as_deref().unwrap_or("0").trim().parse().unwrap_or(0);
            let max: i64 = c.maximum_uses_limit.as_deref().unwrap_or("0").trim().parse().unwrap_or(0);
            if max != 999999 && total == max {
                session.forget("coupon");
                let msg = trans(&lang, "This coupon reached maximum limit");
                session.flash("warning", msg);
                let back = request
                    .header("referer")
                    .map(|s| s.to_string())
                    .filter(|r| r.starts_with(&format!("{}/", base.trim_end_matches('/'))))
                    .unwrap_or_else(|| format!("{}/registration/final-step", base));
                return Ok(Json(json!({"redirect": back})).into_response());
            }
        }
    }

    let pid: i64 = package_id_raw.parse().unwrap_or(-1);
    let package = db::query!(
        "SELECT id, title, price, CAST(features AS CHAR) AS features FROM packages WHERE id = {pid} LIMIT 1"
    )
    .select_one_as::<PackageCheckoutRow>()
    .await?;
    let Some(package) = package else {
        return Ok(Json(json!({"message": format!("No query results for model [App\\Models\\Package] {}", package_id_raw)}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    };

    let be = extended_for(lang.id).await?;
    let coupon_amount: f64 = session
        .get::<Value>("coupon_amount")
        .map(|v| match v {
            Value::Number(n) => n.as_f64().unwrap_or(0.0),
            Value::String(s) => s.parse().unwrap_or(0.0),
            _ => 0.0,
        })
        .unwrap_or(0.0);
    // Compute the payable price on the server: a client can not make a paid
    // package free by posting price=0.
    let price = if package_type == "trial" {
        0.0
    } else {
        (((package.price - coupon_amount).max(0.0)) * 100.0).round() / 100.0
    };
    if price > 0.0 && payment_method.is_empty() {
        let mut err = Map::new();
        push_error(&mut err, "payment_method", "The payment method field is required when price is not 0.");
        return Ok(Json(json!({"errors": err}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let lid = lang.id;
    let bs_title: Option<String> = db::query!(
        "SELECT website_title FROM basic_settings WHERE language_id = {lid} LIMIT 1"
    )
    .select_one_as::<TitleRow>()
    .await?
    .and_then(|r| r.website_title);
    let settings_json = serde_json::to_string(&be).unwrap_or_else(|_| "{}".to_string());
    let currency = be.base_currency_text.clone().unwrap_or_else(|| "USD".to_string());
    let currency_symbol = be
        .base_currency_symbol
        .clone()
        .unwrap_or_else(|| currency.clone());

    let start_ymd = input.start_date.as_deref().and_then(dmy_to_ymd);
    let expire_ymd = input.expire_date.as_deref().and_then(dmy_to_ymd);
    let clean = |s: &str| -> Option<String> {
        if s.is_empty() { None } else { Some(s.to_string()) }
    };
    // Hash once; the online gateway flow stores only the hash in the
    // transaction payload, never the plain password.
    let password_hash = laravel::hash::make(&password).await?.as_str().to_string();

    if package_type == "trial" {
        let transaction_id = uniqid_real(8);
        store(StoreArgs {
            first_name: first_name.clone(),
            last_name: last_name.clone(),
            email: email.clone(),
            phone: phone.clone(),
            username: username.clone(),
            password_hash: password_hash.clone(),
            status: 1,
            address: clean(&address),
            city: clean(&city),
            state: clean(&district),
            country: clean(&country),
            zip_code: clean(&post_code),
            payment_method: "-".to_string(),
            transaction_id: transaction_id.clone(),
            transaction_details: Some("Trial".to_string()),
            amount: 0.0,
            package_price: package.price,
            package_id: package.id,
            package_features: package.features.clone(),
            is_trial: 1,
            trial_days,
            receipt: None,
            start_date: start_ymd.clone(),
            expire_date: expire_ymd.clone(),
            settings_json: settings_json.clone(),
            currency: currency.clone(),
            currency_symbol: currency_symbol.clone(),
            website_title: bs_title.clone().unwrap_or_else(|| username.clone()),
            coupon: coupon_code.clone(),
            coupon_amount,
            language_id: lid,
            site_url: base.clone(),
            mode: "online".to_string(),
        })
        .await?;
        send_invoice(
            &mail::InvoiceMail {
                language_id: lid,
                template_type: "registration_with_trial_package",
                first_name: &first_name,
                last_name: &last_name,
                username: &username,
                email: &email,
                phone: &phone,
                package_title: package.title.as_deref().unwrap_or(""),
                package_price: package.price,
                amount: 0.0,
                payment_method: "Trial",
                start_date: start_ymd.as_deref(),
                expire_date: expire_ymd.as_deref(),
                currency: &currency,
                currency_position: &be.base_currency_text_position,
                website_title: bs_title.as_deref().unwrap_or(&username),
                order_id: &transaction_id,
            },
        )
        .await;
        session.flash("success", trans(&lang, "successful payment"));
        return Ok(Json(json!({"redirect": format!("{}/membership/trial/success", base)})).into_response());
    }

    if price == 0.0 {
        let transaction_id = uniqid_real(8);
        store(StoreArgs {
            first_name: first_name.clone(),
            last_name: last_name.clone(),
            email: email.clone(),
            phone: phone.clone(),
            username: username.clone(),
            password_hash: password_hash.clone(),
            status: 1,
            address: clean(&address),
            city: clean(&city),
            state: clean(&district),
            country: clean(&country),
            zip_code: clean(&post_code),
            payment_method: "-".to_string(),
            transaction_id: transaction_id.clone(),
            transaction_details: Some("Free".to_string()),
            amount: 0.0,
            package_price: package.price,
            package_id: package.id,
            package_features: package.features.clone(),
            is_trial: 0,
            trial_days: 0,
            receipt: None,
            start_date: start_ymd.clone(),
            expire_date: expire_ymd.clone(),
            settings_json: settings_json.clone(),
            currency: currency.clone(),
            currency_symbol: currency_symbol.clone(),
            website_title: bs_title.clone().unwrap_or_else(|| username.clone()),
            coupon: coupon_code.clone(),
            coupon_amount,
            language_id: lid,
            site_url: base.clone(),
            mode: "online".to_string(),
        })
        .await?;
        send_invoice(
            &mail::InvoiceMail {
                language_id: lid,
                template_type: "registration_with_free_package",
                first_name: &first_name,
                last_name: &last_name,
                username: &username,
                email: &email,
                phone: &phone,
                package_title: package.title.as_deref().unwrap_or(""),
                package_price: package.price,
                amount: 0.0,
                payment_method: "Free",
                start_date: start_ymd.as_deref(),
                expire_date: expire_ymd.as_deref(),
                currency: &currency,
                currency_position: &be.base_currency_text_position,
                website_title: bs_title.as_deref().unwrap_or(&username),
                order_id: &transaction_id,
            },
        )
        .await;
        session.flash("success", trans(&lang, "successful payment"));
        return Ok(Json(json!({"redirect": format!("{}/success", base)})).into_response());
    }

    let offline_name = payment_method.clone();
    let offline = db::query!(
        "SELECT COUNT(*) FROM offline_gateways WHERE name = {offline_name}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if offline > 0 {
        let mut receipt_name: Option<String> = None;
        if let Some(file) = &input.receipt {
            let ext = file
                .extension()
                .map(|e| e.to_lowercase())
                .filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric()))
                .unwrap_or_else(|| "png".to_string());
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let filename = format!("{}.{}", stamp, ext);
            let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../public/assets/front/img/membership/receipt");
            tokio::fs::create_dir_all(&dir).await?;
            let bytes = file.bytes().await?;
            tokio::fs::write(dir.join(&filename), bytes).await?;
            receipt_name = Some(filename);
        }
        let transaction_id = uniqid_real(8);
        store(StoreArgs {
            first_name: first_name.clone(),
            last_name: last_name.clone(),
            email: email.clone(),
            phone: phone.clone(),
            username: username.clone(),
            password_hash: password_hash.clone(),
            status: 0,
            address: clean(&address),
            city: clean(&city),
            state: clean(&district),
            country: clean(&country),
            zip_code: clean(&post_code),
            payment_method: payment_method.clone(),
            transaction_id: transaction_id.clone(),
            transaction_details: Some("\"offline\"".to_string()),
            amount: price,
            package_price: package.price,
            package_id: package.id,
            package_features: package.features.clone(),
            is_trial: if package_type == "regular" { 0 } else { 1 },
            trial_days: if package_type == "regular" { 0 } else { trial_days },
            receipt: receipt_name.clone(),
            start_date: start_ymd.clone(),
            expire_date: expire_ymd.clone(),
            settings_json: settings_json.clone(),
            currency: currency.clone(),
            currency_symbol: currency_symbol.clone(),
            website_title: bs_title.clone().unwrap_or_else(|| username.clone()),
            coupon: coupon_code.clone(),
            coupon_amount,
            language_id: lid,
            site_url: base.clone(),
            mode: "offline".to_string(),
        })
        .await?;
        return Ok(Json(json!({"redirect": format!("{}/membership/offline/success", base)})).into_response());
    }

    // Online gateways: ZarinPal, Zibal, IDPay, NextPay, Pay.ir, Bank Mellat.
    let online_payload = json!({
        "first_name": first_name,
        "last_name": last_name,
        "username": username,
        "password_hash": password_hash,
        "email": email,
        "phone": phone,
        "address": clean(&address),
        "city": clean(&city),
        "state": clean(&district),
        "country": clean(&country),
        "zip_code": clean(&post_code),
        "payment_method": payment_method,
        "package_id": package.id,
        "package_title": package.title,
        "package_price": package.price,
        "package_features": package.features,
        "price": price,
        "coupon": coupon_code,
        "coupon_amount": coupon_amount,
        "is_trial": if package_type == "regular" { 0 } else { 1 },
        "trial_days": if package_type == "regular" { 0 } else { trial_days },
        "start_date": start_ymd,
        "expire_date": expire_ymd,
        "settings_json": settings_json,
        "currency": currency,
        "currency_symbol": currency_symbol,
        "website_title": bs_title.unwrap_or_else(|| username.clone()),
        "package_type": package_type,
        "mode": "online",
        "status": 1,
        "receipt_name": Value::Null,
        "language_id": lid,
        "site_url": base.clone(),
    });
    if let Some(resp) = crate::http::handlers::gateways::checkout_online(
        &session,
        &site,
        &request,
        &payment_method,
        price,
        &currency,
        &online_payload,
    )
    .await?
    {
        return Ok(resp);
    }
    Ok(Json(json!({
        "errors": {"payment_method": ["Online payment gateways are not available in the Laravel for Rust port yet."]}
    }))
    .into_response()
    .with_status(StatusCode::UNPROCESSABLE_ENTITY))
}

// ---------------------------------------------------------------------------
// Web login (User\Auth\LoginController@login) for the SPA login form.
// ---------------------------------------------------------------------------

#[laravel::input]
pub struct WebLoginInput {
    pub email: Option<String>,
    pub password: Option<String>,
    #[serde(rename = "g-recaptcha-response")]
    pub recaptcha: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct WebLoginUserRow {
    id: i64,
    username: Option<String>,
    password: Option<String>,
    status: i64,
    email_verified: i64,
    login_attempts: i64,
    minutes_since_attempt: Option<i64>,
}

pub async fn login(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let input = request.parse::<WebLoginInput>()?;
    let email = input.email.clone().unwrap_or_default().trim().to_string();
    let password = input.password.clone().unwrap_or_default();

    let mut errors = Map::new();
    if email.is_empty() {
        push_error(&mut errors, "email", "The email field is required.");
    } else if !helpers::is_valid_email(&email) {
        push_error(&mut errors, "email", "The email field must be a valid email address.");
    }
    if password.is_empty() {
        push_error(&mut errors, "password", "The password field is required.");
    }
    if !errors.is_empty() {
        let message = helpers::validation_summary(&errors);
        return Ok(Json(json!({
            "message": message,
            "errors": errors,
        }))
        .into_response()
        .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let lang = current_lang(&session).await?;
    let lid = lang.id;
    let is_recaptcha = db::query!(
        "SELECT is_recaptcha FROM basic_settings WHERE language_id = {lid} LIMIT 1"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if is_recaptcha == 1 {
        let token = input.recaptcha.clone().unwrap_or_default();
        let captcha_error = |message: String| -> Response {
            let mut errors = Map::new();
            push_error(&mut errors, "g-recaptcha-response", message.clone());
            let summary = helpers::validation_summary(&errors);
            Json(json!({
                "message": summary,
                "errors": errors,
            }))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY)
        };
        if token.trim().is_empty() {
            return Ok(captcha_error(format!(
                "{}.",
                trans(&lang, "Please verify that you are not a robot")
            )));
        }
        if !misc::recaptcha_ok(lid, &token).await? {
            return Ok(captcha_error(format!(
                "{}! {}.",
                trans(&lang, "Captcha error"),
                trans(&lang, "try again later or contact site admin")
            )));
        }
    }

    let user = db::query!(
        "SELECT id, username, password, status, email_verified, login_attempts, TIMESTAMPDIFF(MINUTE, login_attempt_time, NOW()) AS minutes_since_attempt FROM users WHERE email = {email} LIMIT 1"
    )
    .select_one_as::<WebLoginUserRow>()
    .await?;
    let invalid = |msg: String| -> Response {
        Json(json!({
            "message": msg,
            "errors": {"email": [msg.clone()]},
        }))
        .into_response()
        .with_status(StatusCode::UNPROCESSABLE_ENTITY)
    };
    let Some(user) = user else {
        return Ok(invalid(format!("{}!", trans(&lang, "Credentials Does not Match"))));
    };
    let uid = user.id;
    let mut status = user.status;
    if let Some(minutes) = user.minutes_since_attempt {
        if minutes >= 15 {
            db::query!("UPDATE users SET status = 1, updated_at = NOW() WHERE id = {uid}")
                .update()
                .await?;
            status = 1;
        }
    }
    let valid = match &user.password {
        Some(hash) => laravel::hash::check(&password, hash).await,
        None => false,
    };
    if valid {
        if user.email_verified == 0 {
            session.flash("error", trans(&lang, "Please verify your account"));
            return Ok(invalid(trans(&lang, "Please verify your account")));
        }
        if status == 0 {
            session.flash("error", format!("{}!", trans(&lang, "Your account has been banned")));
            return Ok(invalid(format!("{}!", trans(&lang, "Your account has been banned"))));
        }
        db::query!(
            "UPDATE users SET login_attempts = 0, login_attempt_time = NULL, updated_at = NOW() WHERE id = {uid}"
        )
        .update()
        .await?;
        // New session ID and CSRF token on login, to prevent session fixation.
        session.regenerate()?;
        session.put("user_id", uid);
        let redirect = session
            .get::<String>("link")
            .unwrap_or_else(|| format!("{}/user/dashboard", site.base_url()));
        session.forget("link");
        return Ok(Json(json!({
            "ok": true,
            "redirect": redirect,
            "user": {"id": uid, "username": user.username},
        }))
        .into_response());
    }

    // Failed password: count the attempt like LoginController does.
    let attempts = user.login_attempts + 1;
    db::query!(
        "UPDATE users SET login_attempts = {attempts}, login_attempt_time = NOW(), updated_at = NOW() WHERE id = {uid}"
    )
    .update()
    .await?;
    let limit = db::query!(
        "SELECT user_login_attempts FROM basic_settings WHERE language_id = {lid} LIMIT 1"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if limit > 0 && attempts >= limit {
        db::query!("UPDATE users SET status = 0, updated_at = NOW() WHERE id = {uid}")
            .update()
            .await?;
        let msg = trans(&lang, "Too many attempt, your account has been banned for 15 minutes");
        session.flash("error", msg.clone());
        return Ok(invalid(msg));
    }
    Ok(invalid(format!("{}!", trans(&lang, "Credentials Does not Match"))))
}
