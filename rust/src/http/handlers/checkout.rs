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
use crate::support::jalali;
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
    term: Option<String>,
    status: Option<String>,
    is_trial: Option<String>,
    trial_days: Option<i64>,
    features: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct IdRow {
    id: i64,
}

#[derive(Debug, Serialize, db::FromRow)]
struct PrevMembershipRow {
    id: i64,
    is_trial: i64,
    term: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct DateTextRow {
    d: String,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CouponError {
    MissingOrExpired,
    MaxLimitReached,
    NotValidForPackage,
}

pub(crate) fn compute_coupon_discount(
    coupon_type: Option<&str>,
    value: f64,
    package_price: f64,
    in_packages: bool,
    in_date_range: bool,
    under_limit: bool,
) -> Result<f64, CouponError> {
    if !under_limit {
        return Err(CouponError::MaxLimitReached);
    }
    if !in_packages {
        return Err(CouponError::NotValidForPackage);
    }
    if !in_date_range {
        return Err(CouponError::MissingOrExpired);
    }
    let raw = if coupon_type == Some("percentage") {
        (package_price * value) / 100.0
    } else {
        value
    };
    let clamped = raw.max(0.0).min(package_price.max(0.0));
    Ok((clamped * 100.0).round() / 100.0)
}

pub(crate) fn is_valid_username(username: &str) -> bool {
    !username.is_empty()
        && username.len() <= 64
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn days_in_month(y: i32, m: u32) -> u32 {
    jalali::gregorian_month_days(y, m)
}

fn add_days_ymd(mut y: i32, mut m: u32, mut d: u32, mut days: i64) -> Option<String> {
    if days < 0 {
        return None;
    }
    while days > 0 {
        let dim = days_in_month(y, m) as i64;
        let rem = dim - d as i64;
        if days <= rem {
            d += days as u32;
            days = 0;
        } else {
            days -= rem + 1;
            d = 1;
            m += 1;
            if m > 12 {
                m = 1;
                y += 1;
            }
        }
    }
    Some(format!("{:04}-{:02}-{:02}", y, m, d))
}

fn add_months_ymd(y: i32, m: u32, d: u32, months: i32) -> String {
    let total_m = (y * 12) + (m as i32 - 1) + months;
    let ny = total_m.div_euclid(12);
    let nm = (total_m.rem_euclid(12) + 1) as u32;
    let nd = d.min(days_in_month(ny, nm));
    format!("{:04}-{:02}-{:02}", ny, nm, nd)
}

/// Compute membership `start_date`, `expire_date`, `is_trial`, and `trial_days`
/// strictly from server-side `today_ymd` and the DB `packages` row.
pub(crate) fn compute_membership_dates(
    today_ymd: &str,
    package_type: &str,
    term: Option<&str>,
    package_trial_days: Option<i64>,
) -> Result<(String, String, i64, i64), &'static str> {
    let (y, m, d) = jalali::parse_iso_date(today_ymd).ok_or("Invalid server date.")?;
    let start_ymd = format!("{:04}-{:02}-{:02}", y, m, d);
    match package_type {
        "trial" => {
            let tdays = package_trial_days.unwrap_or(0).max(0);
            let expire_ymd = add_days_ymd(y, m, d, tdays).ok_or("Invalid trial duration.")?;
            Ok((start_ymd, expire_ymd, 1, tdays))
        }
        "regular" => {
            let norm_term = term.unwrap_or("yearly").trim().to_ascii_lowercase();
            let expire_ymd = match norm_term.as_str() {
                "daily" => add_days_ymd(y, m, d, 1).ok_or("Date overflow.")?,
                "weekly" => add_days_ymd(y, m, d, 7).ok_or("Date overflow.")?,
                "monthly" => add_months_ymd(y, m, d, 1),
                "lifetime" => "9999-12-31".to_string(),
                _ => add_months_ymd(y, m, d, 12),
            };
            Ok((start_ymd, expire_ymd, 0, 0))
        }
        _ => Err("Invalid package type."),
    }
}

pub(crate) fn validate_package_eligibility(
    package_status: Option<&str>,
    package_is_trial: Option<&str>,
    package_type: &str,
) -> Result<(), (&'static str, &'static str)> {
    if package_status != Some("1") {
        return Err(("package_id", "The selected package is not active."));
    }
    if package_type != "regular" && package_type != "trial" {
        return Err(("package_type", "Invalid package type."));
    }
    if package_type == "trial" && package_is_trial != Some("1") {
        return Err(("package_type", "The selected package does not support free trial."));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolvedPassword {
    Plain(String),
    Hashed(String),
}

pub(crate) fn resolve_checkout_password(
    form_password: &str,
    session_data: Option<&Value>,
) -> Result<ResolvedPassword, (&'static str, &'static str)> {
    if !form_password.is_empty() {
        if form_password.chars().count() < 8 {
            return Err(("password", "The password field must be at least 8 characters."));
        }
        return Ok(ResolvedPassword::Plain(form_password.to_string()));
    }
    let Some(data) = session_data.filter(|v| v.is_object()) else {
        return Err((
            "password",
            "Your checkout session has expired. Please restart registration.",
        ));
    };
    if let Some(hash) = data
        .get("password_hash")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(ResolvedPassword::Hashed(hash.to_string()));
    }
    if let Some(plain) = data
        .get("password")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        if plain.chars().count() < 8 {
            return Err(("password", "The password field must be at least 8 characters."));
        }
        return Ok(ResolvedPassword::Plain(plain.to_string()));
    }
    Err(("password", "The password field is required."))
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
    #[serde(rename = "g-recaptcha-response")]
    pub recaptcha: Option<String>,
}

/// Everything CheckoutController@store (and UserCheckoutController@store) needs.
pub(crate) struct StoreArgs {
    pub user_id: Option<i64>,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub username: String,
    pub password_hash: String,
    pub status: i64,
    pub address: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub country: Option<String>,
    pub zip_code: Option<String>,
    pub payment_method: String,
    pub transaction_id: String,
    pub transaction_details: Option<String>,
    pub amount: f64,
    pub package_price: f64,
    pub package_id: i64,
    pub package_features: Option<String>,
    pub is_trial: i64,
    pub trial_days: i64,
    pub receipt: Option<String>,
    pub start_date: Option<String>,
    pub expire_date: Option<String>,
    pub settings_json: String,
    pub currency: String,
    pub currency_symbol: String,
    pub website_title: String,
    pub coupon: Option<String>,
    pub coupon_amount: f64,
    pub language_id: i64,
    pub site_url: String,
    pub mode: String,
}

/// Rebuild StoreArgs from the checkout payload saved on the transaction.
pub(crate) fn store_args_from_payload(
    p: &Value,
    transaction_id: &str,
    transaction_details: String,
) -> Option<StoreArgs> {
    let s = |key: &str| p.get(key).and_then(|v| v.as_str()).map(|v| v.to_string());
    let opt = |key: &str| s(key).filter(|v| !v.is_empty());
    let existing_uid = p.get("user_id").and_then(|v| v.as_i64()).filter(|&id| id > 0);
    Some(StoreArgs {
        user_id: existing_uid,
        first_name: s("first_name").unwrap_or_default(),
        last_name: s("last_name").unwrap_or_default(),
        email: s("email").unwrap_or_default(),
        phone: s("phone").unwrap_or_default(),
        username: s("username").unwrap_or_default(),
        password_hash: s("password_hash").unwrap_or_default(),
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

/// Mirror of CheckoutController@store (and UserCheckoutController@store when
/// `args.user_id` is `Some`): executes all SQL writes atomically inside
/// `db::transaction`, failing cleanly on duplicate username/email without
/// skipping membership insertion, and dispatches verification mail strictly
/// after commit.
pub(crate) async fn store(args: StoreArgs) -> laravel::Result<i64> {
    let mut features = helpers::json_array(args.package_features.as_deref());
    for required in ["Contact", "Footer Mail", "Profile Listing"] {
        if !features.iter().any(|f| f == required) {
            features.push(required.to_string());
        }
    }
    let permissions = serde_json::to_string(&features).unwrap_or_else(|_| "[]".to_string());

    let (user_id, verify_token): (i64, Option<String>) = db::transaction(async |tx| {
        if let Some(uid) = args.user_id {
            // Existing authenticated user renewal/extension.
            let prev = db::query!(
                tx,
                "SELECT m.id, m.is_trial, p.term \
                 FROM memberships m LEFT JOIN packages p ON p.id = m.package_id \
                 WHERE m.user_id = {uid} AND m.status = 1 \
                   AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE() \
                 ORDER BY m.created_at DESC LIMIT 1"
            )
            .select_one_as::<PrevMembershipRow>()
            .await?;
            if let Some(pm) = prev {
                let is_lifetime = pm.term.as_deref() == Some("lifetime");
                if (is_lifetime || pm.is_trial == 1) && args.mode != "offline" {
                    let prev_id = pm.id;
                    let sdate = args.start_date.clone();
                    db::query!(
                        tx,
                        "UPDATE memberships SET expire_date = DATE_SUB({sdate}, INTERVAL 1 DAY), updated_at = NOW() WHERE id = {prev_id}"
                    )
                    .update()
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
            let start_date = args.start_date.clone();
            let expire_date = args.expire_date.clone();
            db::query!(
                tx,
                "INSERT INTO memberships (package_price, discount, coupon_code, price, currency, currency_symbol, payment_method, transaction_id, status, is_trial, trial_days, receipt, transaction_details, settings, package_id, user_id, start_date, expire_date, created_at, updated_at) VALUES ({package_price}, {discount}, {coupon}, {amount}, {currency}, {currency_symbol}, {payment_method}, {transaction_id}, {status}, {is_trial}, {trial_days}, {receipt}, {transaction_details}, {settings}, {package_id}, {uid}, {start_date}, {expire_date}, NOW(), NOW())"
            )
            .insert()
            .await?;

            if args.status == 1 {
                let perm_id = db::query!(
                    tx,
                    "SELECT id FROM user_permissions WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
                )
                .scalar::<i64>()
                .await?;
                let perms = permissions.clone();
                if let Some(pid_row) = perm_id {
                    db::query!(
                        tx,
                        "UPDATE user_permissions SET package_id = {package_id}, permissions = {perms}, updated_at = NOW() WHERE id = {pid_row}"
                    )
                    .update()
                    .await?;
                } else {
                    db::query!(
                        tx,
                        "INSERT INTO user_permissions (package_id, user_id, permissions, created_at, updated_at) VALUES ({package_id}, {uid}, {perms}, NOW(), NOW())"
                    )
                    .insert()
                    .await?;
                }
            }

            if let Some(code) = args.coupon.clone() {
                db::query!(
                    tx,
                    "UPDATE coupons SET total_uses = CAST(total_uses AS UNSIGNED) + 1, updated_at = NOW() WHERE code = {code}"
                )
                .update()
                .await?;
            }

            return Ok((uid, None));
        }

        // New user registration: never silently skip on username/email collision.
        let uname = args.username.clone();
        let uemail = args.email.clone();
        let collision = db::query!(
            tx,
            "SELECT id FROM users WHERE username = {uname} OR email = {uemail} LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<IdRow>()
        .await?;
        if collision.is_some() {
            return Err(laravel::abort_with(
                StatusCode::CONFLICT,
                "Username or email is already registered.",
            ));
        }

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
        let token = laravel::str::random(32);
        let new_id = db::query!(
            tx,
            "INSERT INTO users (first_name, last_name, email, phone, username, password, status, address, city, state, country, zip_code, verification_link, verification_expires_at, created_at, updated_at) VALUES ({first_name}, {last_name}, {email}, {phone}, {username}, {password_hash}, {status}, {address}, {city}, {state}, {country}, {zip_code}, {token}, DATE_ADD(NOW(), INTERVAL 24 HOUR), NOW(), NOW())"
        )
        .insert_returning_id()
        .await?
        .or_abort(500)?;

        let lang_count = db::query!(
            tx,
            "SELECT COUNT(*) FROM user_languages WHERE user_id = {new_id} AND is_default = 1"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        if lang_count == 0 {
            let admin_langs = db::query!(
                tx,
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
                    tx,
                    "INSERT INTO user_languages (name, code, is_default, rtl, user_id, type, keywords, created_at, updated_at) VALUES ({name}, {code}, {is_default}, {rtl}, {new_id}, 'admin', {keywords}, NOW(), NOW())"
                )
                .insert_returning_id()
                .await?
                .or_abort(500)?;
                db::query!(
                    tx,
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
        let is_trial = args.is_trial;
        let trial_days = args.trial_days;
        let receipt = args.receipt.clone();
        let transaction_details = args.transaction_details.clone();
        let settings = args.settings_json.clone();
        let package_id = args.package_id;
        let start_date = args.start_date.clone();
        let expire_date = args.expire_date.clone();
        db::query!(
            tx,
            "INSERT INTO memberships (package_price, discount, coupon_code, price, currency, currency_symbol, payment_method, transaction_id, status, is_trial, trial_days, receipt, transaction_details, settings, package_id, user_id, start_date, expire_date, created_at, updated_at) VALUES ({package_price}, {discount}, {coupon}, {amount}, {currency}, {currency_symbol}, {payment_method}, {transaction_id}, {status}, {is_trial}, {trial_days}, {receipt}, {transaction_details}, {settings}, {package_id}, {new_id}, {start_date}, {expire_date}, NOW(), NOW())"
        )
        .insert()
        .await?;

        let perms = permissions.clone();
        db::query!(
            tx,
            "INSERT INTO user_permissions (package_id, user_id, permissions, created_at, updated_at) VALUES ({package_id}, {new_id}, {perms}, NOW(), NOW())"
        )
        .insert()
        .await?;

        let bs_email = args.email.clone();
        let bs_title = args.website_title.clone();
        let from_name = args.username.clone();
        db::query!(
            tx,
            "INSERT INTO user_basic_settings (user_id, email, website_title, from_name, created_at, updated_at) VALUES ({new_id}, {bs_email}, {bs_title}, {from_name}, NOW(), NOW())"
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
            db::query!(
                tx,
                "INSERT INTO user_days (user_id, day, `index`, created_at, updated_at) VALUES ({new_id}, {day}, {index}, NOW(), NOW())"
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
            db::query!(
                tx,
                "INSERT INTO user_payment_gateways (title, user_id, details, keyword, subtitle, name, type, information, created_at, updated_at) VALUES (NULL, {new_id}, NULL, {keyword}, NULL, {name}, 'automatic', NULL, NOW(), NOW())"
            )
            .insert()
            .await?;
        }

        for template in ["email_verification", "appointment_booking_notification", "reset_password"] {
            let subject = template.replace('_', " ");
            db::query!(
                tx,
                "INSERT INTO user_email_templates (user_id, email_type, email_subject, email_body, created_at, updated_at) VALUES ({new_id}, {template}, {subject}, '<p></p>', NOW(), NOW())"
            )
            .insert()
            .await?;
        }

        if let Some(code) = args.coupon.clone() {
            db::query!(
                tx,
                "UPDATE coupons SET total_uses = CAST(total_uses AS UNSIGNED) + 1, updated_at = NOW() WHERE code = {code}"
            )
            .update()
            .await?;
        }

        Ok((new_id, Some(token)))
    })
    .await?;

    // Strictly outside `db::transaction` after commit (never hold MariaDB locks across SMTP I/O).
    if let Some(token) = verify_token {
        if let Err(e) = mail::send_verification_email(
            args.language_id,
            &args.site_url,
            &args.mode,
            &args.email,
            &args.first_name,
            &token,
            &args.website_title,
        )
        .await
        {
            tracing::warn!("verification email failed: {}", e);
        }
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
    let sess_data = session.get::<Value>("data");
    let sess_str = |key: &str| -> String {
        sess_data
            .as_ref()
            .and_then(|d| d.get(key))
            .and_then(|v| match v {
                Value::String(s) => Some(s.trim().to_string()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .unwrap_or_default()
    };

    let first_name = input.first_name.clone().unwrap_or_default().trim().to_string();
    let last_name = input.last_name.clone().unwrap_or_default().trim().to_string();
    let form_username = input.username.clone().unwrap_or_default().trim().to_string();
    let username = if form_username.is_empty() {
        sess_str("username")
    } else {
        form_username
    };
    let form_password = input.password.clone().unwrap_or_default();
    let form_email = input.email.clone().unwrap_or_default().trim().to_string();
    let email = if form_email.is_empty() {
        sess_str("email")
    } else {
        form_email
    };
    let phone = input.phone.clone().unwrap_or_default().trim().to_string();
    let city = input.city.clone().unwrap_or_default().trim().to_string();
    let country = input.country.clone().unwrap_or_default().trim().to_string();
    let district = input.district.clone().unwrap_or_default().trim().to_string();
    let address = input.address.clone().unwrap_or_default().trim().to_string();
    let post_code = input.post_code.clone().unwrap_or_default().trim().to_string();
    let form_pid = input.package_id.clone().unwrap_or_default().trim().to_string();
    let package_id_raw = if form_pid.is_empty() {
        sess_str("id")
    } else {
        form_pid
    };
    let package_type = input
        .package_type
        .clone()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let s = sess_str("status");
            (!s.is_empty()).then_some(s)
        })
        .unwrap_or_else(|| "regular".to_string());
    let payment_method = input.payment_method.clone().unwrap_or_default().trim().to_string();
    let is_receipt_flag = input.is_receipt.as_deref().map(|s| s.trim() == "1").unwrap_or(false);

    let mut errors = Map::new();
    if first_name.is_empty() {
        push_error(&mut errors, "first_name", "The first name field is required.");
    }
    if last_name.is_empty() {
        push_error(&mut errors, "last_name", "The last name field is required.");
    }
    if username.is_empty() {
        push_error(&mut errors, "username", "The username field is required.");
    } else if !is_valid_username(&username) {
        push_error(
            &mut errors,
            "username",
            "The username field may only contain letters, numbers, dashes and underscores.",
        );
    } else if helpers::is_reserved_slug(&username) {
        push_error(
            &mut errors,
            "username",
            "The username is reserved and cannot be used.",
        );
    }
    let resolved_password = match resolve_checkout_password(&form_password, sess_data.as_ref()) {
        Ok(p) => Some(p),
        Err((field, msg)) => {
            push_error(&mut errors, field, msg);
            None
        }
    };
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
    if package_id_raw.is_empty() {
        push_error(&mut errors, "package_id", "The package field is required.");
    }

    let mut verified_receipt: Option<(Vec<u8>, &'static str)> = None;
    if is_receipt_flag {
        match &input.receipt {
            None => push_error(
                &mut errors,
                "receipt",
                "The receipt field image is required when instruction required receipt image",
            ),
            Some(file) => {
                let bytes = file.bytes().await?;
                match helpers::inspect_image_magic_bytes(&bytes, false) {
                    Some("image/jpeg") => verified_receipt = Some((bytes, "jpg")),
                    Some("image/png") => verified_receipt = Some((bytes, "png")),
                    _ => push_error(
                        &mut errors,
                        "receipt",
                        "The receipt field must be a file of type: jpeg, jpg, png.",
                    ),
                }
            }
        }
    } else if let Some(file) = &input.receipt {
        let bytes = file.bytes().await?;
        if !bytes.is_empty() {
            match helpers::inspect_image_magic_bytes(&bytes, false) {
                Some("image/jpeg") => verified_receipt = Some((bytes, "jpg")),
                Some("image/png") => verified_receipt = Some((bytes, "png")),
                _ => push_error(
                    &mut errors,
                    "receipt",
                    "The receipt field must be a file of type: jpeg, jpg, png.",
                ),
            }
        }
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
        if token.trim().is_empty() {
            push_error(
                &mut errors,
                "g-recaptcha-response",
                format!("{}.", trans(&lang, "Please verify that you are not a robot")),
            );
        } else if !misc::recaptcha_ok(lid, &token).await? {
            push_error(
                &mut errors,
                "g-recaptcha-response",
                format!(
                    "{}! {}.",
                    trans(&lang, "Captcha error"),
                    trans(&lang, "try again later or contact site admin")
                ),
            );
        }
    }

    if errors.get("username").is_none() {
        let taken = db::query!("SELECT COUNT(*) FROM users WHERE username = {username}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if taken > 0 {
            push_error(&mut errors, "username", "The username has already been taken.");
        }
    }
    if errors.get("email").is_none() {
        let taken = db::query!("SELECT COUNT(*) FROM users WHERE email = {email}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if taken > 0 {
            push_error(&mut errors, "email", "The email has already been taken.");
        }
    }

    if !errors.is_empty() {
        let message = helpers::validation_summary(&errors);
        return Ok(Json(json!({"message": message, "errors": errors}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }

    let coupon_code: Option<String> = session.get::<String>("coupon");

    let pid: i64 = package_id_raw.parse().unwrap_or(-1);
    let package = db::query!(
        "SELECT id, title, price, term, CAST(status AS CHAR) AS status, CAST(is_trial AS CHAR) AS is_trial, trial_days, CAST(features AS CHAR) AS features FROM packages WHERE id = {pid} LIMIT 1"
    )
    .select_one_as::<PackageCheckoutRow>()
    .await?;
    let Some(package) = package else {
        return Ok(Json(json!({"message": format!("No query results for model [App\\Models\\Package] {}", package_id_raw)}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    };

    if let Err((field, msg)) = validate_package_eligibility(
        package.status.as_deref(),
        package.is_trial.as_deref(),
        &package_type,
    ) {
        let mut errors = Map::new();
        push_error(&mut errors, field, msg);
        let message = helpers::validation_summary(&errors);
        return Ok(Json(json!({"message": message, "errors": errors}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }

    let today_ymd = db::query!("SELECT DATE_FORMAT(CURDATE(), '%Y-%m-%d') AS d")
        .select_one_as::<DateTextRow>()
        .await?
        .map(|r| r.d)
        .unwrap_or_else(|| "2026-01-01".to_string());

    // Re-validate coupon against the selected package & recompute discount strictly server-side.
    let coupon_amount: f64 = if let Some(code) = coupon_code.clone() {
        let row = db::query!(
            "SELECT id, code, type AS coupon_type, CAST(value AS DOUBLE) AS value, \
                    CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, \
                    CAST(packages AS CHAR) AS packages, \
                    CAST(maximum_uses_limit AS CHAR) AS maximum_uses_limit, \
                    CAST(total_uses AS CHAR) AS total_uses \
             FROM coupons WHERE code = {code} LIMIT 1"
        )
        .select_one_as::<crate::support::rows::CouponRow>()
        .await?;
        let coupon_fail = |msg: String| -> Response {
            session.forget("coupon");
            session.forget("coupon_amount");
            session.flash("warning", msg.clone());
            let mut errors = Map::new();
            push_error(&mut errors, "coupon", msg.clone());
            Json(json!({"message": msg, "errors": errors}))
                .into_response()
                .with_status(StatusCode::UNPROCESSABLE_ENTITY)
        };
        let Some(c) = row else {
            return Ok(coupon_fail(trans(&lang, "This coupon does not exist")));
        };
        let total: i64 = c.total_uses.as_deref().unwrap_or("0").trim().parse().unwrap_or(0);
        let max: i64 = c.maximum_uses_limit.as_deref().unwrap_or("0").trim().parse().unwrap_or(0);
        let under_limit = max == 999999 || total < max;
        let packages = helpers::json_array(c.packages.as_deref());
        let in_packages = packages
            .iter()
            .any(|p| p.trim().parse::<i64>().ok() == Some(package.id));
        let today = helpers::parse_date_ymd(&today_ymd);
        let start = c.start_date.as_deref().and_then(helpers::parse_date_ymd);
        let end = c.end_date.as_deref().and_then(helpers::parse_date_ymd);
        let in_date_range = matches!((today, start, end), (Some(t), Some(s), Some(e)) if t >= s && t <= e);

        match compute_coupon_discount(
            c.coupon_type.as_deref(),
            c.value.unwrap_or(0.0),
            package.price,
            in_packages,
            in_date_range,
            under_limit,
        ) {
            Ok(amt) => {
                session.put("coupon_amount", amt);
                amt
            }
            Err(CouponError::MaxLimitReached) => {
                return Ok(coupon_fail(trans(&lang, "This coupon reached maximum limit")));
            }
            Err(CouponError::NotValidForPackage) => {
                return Ok(coupon_fail(trans(&lang, "This coupon is not valid for this package")));
            }
            Err(CouponError::MissingOrExpired) => {
                return Ok(coupon_fail(trans(&lang, "This coupon does not exist")));
            }
        }
    } else {
        0.0
    };

    let (start_ymd, expire_ymd, is_trial_flag, effective_trial_days) =
        match compute_membership_dates(
            &today_ymd,
            &package_type,
            package.term.as_deref(),
            package.trial_days,
        ) {
            Ok(v) => v,
            Err(msg) => {
                let mut errors = Map::new();
                push_error(&mut errors, "package_type", msg);
                let message = helpers::validation_summary(&errors);
                return Ok(Json(json!({"message": message, "errors": errors}))
                    .into_response()
                    .with_status(StatusCode::UNPROCESSABLE_ENTITY));
            }
        };

    let be = extended_for(lang.id).await?;
    // Compute the payable price on the server: a client can not make a paid
    // package free by posting price=0 or faking package_type=trial.
    let price = if package_type == "trial" {
        0.0
    } else {
        (((package.price - coupon_amount).max(0.0)) * 100.0).round() / 100.0
    };
    if price > 0.0 && payment_method.is_empty() {
        let mut errors = Map::new();
        push_error(&mut errors, "payment_method", "The payment method field is required when price is not 0.");
        let message = helpers::validation_summary(&errors);
        return Ok(Json(json!({"message": message, "errors": errors}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let bs_title: Option<String> = db::query!(
        "SELECT website_title FROM basic_settings WHERE language_id = {lid} LIMIT 1"
    )
    .select_one_as::<TitleRow>()
    .await?
    .and_then(|r| r.website_title);
    let website_title = bs_title.unwrap_or_else(|| username.clone());
    let settings_json = serde_json::to_string(&be).unwrap_or_else(|_| "{}".to_string());
    let currency = be.base_currency_text.clone().unwrap_or_else(|| "USD".to_string());
    let currency_symbol = be
        .base_currency_symbol
        .clone()
        .unwrap_or_else(|| currency.clone());

    let clean = |s: &str| -> Option<String> {
        if s.is_empty() { None } else { Some(s.to_string()) }
    };
    // Hash once (or reuse session's pre-hashed password); online gateway payloads
    // never store plaintext passwords.
    let password_hash = match resolved_password {
        Some(ResolvedPassword::Hashed(h)) => h,
        Some(ResolvedPassword::Plain(p)) => laravel::hash::make(&p).await?.as_str().to_string(),
        None => unreachable!("validated above"),
    };

    if package_type == "trial" {
        let transaction_id = laravel::str::random(8);
        store(StoreArgs {
            user_id: None,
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
            is_trial: is_trial_flag,
            trial_days: effective_trial_days,
            receipt: None,
            start_date: Some(start_ymd.clone()),
            expire_date: Some(expire_ymd.clone()),
            settings_json: settings_json.clone(),
            currency: currency.clone(),
            currency_symbol: currency_symbol.clone(),
            website_title: website_title.clone(),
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
                start_date: Some(&start_ymd),
                expire_date: Some(&expire_ymd),
                currency: &currency,
                currency_position: &be.base_currency_text_position,
                website_title: &website_title,
                order_id: &transaction_id,
            },
        )
        .await;
        session.forget("data");
        session.forget("coupon");
        session.forget("coupon_amount");
        session.flash("success", trans(&lang, "successful payment"));
        return Ok(Json(json!({"redirect": format!("{}/membership/trial/success", base)})).into_response());
    }

    if price == 0.0 {
        let transaction_id = laravel::str::random(8);
        store(StoreArgs {
            user_id: None,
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
            start_date: Some(start_ymd.clone()),
            expire_date: Some(expire_ymd.clone()),
            settings_json: settings_json.clone(),
            currency: currency.clone(),
            currency_symbol: currency_symbol.clone(),
            website_title: website_title.clone(),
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
                start_date: Some(&start_ymd),
                expire_date: Some(&expire_ymd),
                currency: &currency,
                currency_position: &be.base_currency_text_position,
                website_title: &website_title,
                order_id: &transaction_id,
            },
        )
        .await;
        session.forget("data");
        session.forget("coupon");
        session.forget("coupon_amount");
        session.flash("success", trans(&lang, "successful payment"));
        return Ok(Json(json!({"redirect": format!("{}/success", base)})).into_response());
    }

    let offline = db::query!(
        "SELECT COUNT(*) FROM offline_gateways WHERE name = {payment_method} AND status = 1"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if offline > 0 {
        let mut receipt_name: Option<String> = None;
        if let Some((bytes, ext)) = verified_receipt {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let filename = format!("{}_{}.{}", stamp, laravel::str::random(6), ext);
            let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../public/assets/front/img/membership/receipt");
            tokio::fs::create_dir_all(&dir).await?;
            tokio::fs::write(dir.join(&filename), bytes).await?;
            receipt_name = Some(filename);
        }
        let transaction_id = laravel::str::random(8);
        store(StoreArgs {
            user_id: None,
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
            is_trial: 0,
            trial_days: 0,
            receipt: receipt_name.clone(),
            start_date: Some(start_ymd.clone()),
            expire_date: Some(expire_ymd.clone()),
            settings_json: settings_json.clone(),
            currency: currency.clone(),
            currency_symbol: currency_symbol.clone(),
            website_title: website_title.clone(),
            coupon: coupon_code.clone(),
            coupon_amount,
            language_id: lid,
            site_url: base.clone(),
            mode: "offline".to_string(),
        })
        .await?;
        session.forget("data");
        session.forget("coupon");
        session.forget("coupon_amount");
        return Ok(Json(json!({"redirect": format!("{}/membership/offline/success", base)})).into_response());
    }

    // Online gateways: Iranian banks, BalePay, Card-to-Card, Crypto, Stripe, PayPal, Iyzico.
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
        "is_trial": 0,
        "trial_days": 0,
        "start_date": start_ymd,
        "expire_date": expire_ymd,
        "settings_json": settings_json,
        "currency": currency,
        "currency_symbol": currency_symbol,
        "website_title": website_title,
        "package_type": package_type,
        "mode": "online",
        "status": 1,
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
    is_locked: i64,
    lock_expired: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LoginPrecheck {
    Banned,
    Locked,
    Proceed {
        clear_expired_lock: bool,
        reset_attempts: bool,
    },
}

pub(crate) fn evaluate_login_precheck(
    status: i64,
    is_locked: bool,
    lock_expired: bool,
    minutes_since_attempt: Option<i64>,
) -> LoginPrecheck {
    if status == 0 {
        return LoginPrecheck::Banned;
    }
    if is_locked {
        return LoginPrecheck::Locked;
    }
    if lock_expired {
        return LoginPrecheck::Proceed {
            clear_expired_lock: true,
            reset_attempts: true,
        };
    }
    if minutes_since_attempt.map(|m| m >= 15).unwrap_or(false) {
        return LoginPrecheck::Proceed {
            clear_expired_lock: false,
            reset_attempts: true,
        };
    }
    LoginPrecheck::Proceed {
        clear_expired_lock: false,
        reset_attempts: false,
    }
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
        "SELECT id, username, password, status, email_verified, login_attempts, \
                TIMESTAMPDIFF(MINUTE, login_attempt_time, NOW()) AS minutes_since_attempt, \
                CASE WHEN locked_until IS NOT NULL AND locked_until > NOW() THEN 1 ELSE 0 END AS is_locked, \
                CASE WHEN locked_until IS NOT NULL AND locked_until <= NOW() THEN 1 ELSE 0 END AS lock_expired \
         FROM users WHERE email = {email} LIMIT 1"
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

    let mut attempts_base = user.login_attempts;
    match evaluate_login_precheck(
        user.status,
        user.is_locked == 1,
        user.lock_expired == 1,
        user.minutes_since_attempt,
    ) {
        LoginPrecheck::Banned => {
            let msg = format!("{}!", trans(&lang, "Your account has been banned"));
            session.flash("error", msg.clone());
            return Ok(invalid(msg));
        }
        LoginPrecheck::Locked => {
            let msg = trans(&lang, "Too many attempt, your account has been banned for 15 minutes");
            session.flash("error", msg.clone());
            return Ok(invalid(msg));
        }
        LoginPrecheck::Proceed {
            clear_expired_lock,
            reset_attempts,
        } => {
            if clear_expired_lock || reset_attempts {
                db::query!(
                    "UPDATE users SET locked_until = NULL, login_attempts = 0, login_attempt_time = NULL, updated_at = NOW() WHERE id = {uid}"
                )
                .update()
                .await?;
                attempts_base = 0;
            }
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
        db::query!(
            "UPDATE users SET locked_until = NULL, login_attempts = 0, login_attempt_time = NULL, updated_at = NOW() WHERE id = {uid}"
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

    // Failed password: count the attempt and set `locked_until` (never mutate `status`).
    let attempts = attempts_base + 1;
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
        db::query!(
            "UPDATE users SET locked_until = DATE_ADD(NOW(), INTERVAL 15 MINUTE), updated_at = NOW() WHERE id = {uid}"
        )
        .update()
        .await?;
        let msg = trans(&lang, "Too many attempt, your account has been banned for 15 minutes");
        session.flash("error", msg.clone());
        return Ok(invalid(msg));
    }
    Ok(invalid(format!("{}!", trans(&lang, "Credentials Does not Match"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_bypass_and_inactive_package_are_rejected() {
        assert_eq!(
            validate_package_eligibility(Some("0"), Some("1"), "regular"),
            Err(("package_id", "The selected package is not active."))
        );
        assert_eq!(
            validate_package_eligibility(Some("1"), Some("0"), "trial"),
            Err(("package_type", "The selected package does not support free trial."))
        );
        assert_eq!(
            validate_package_eligibility(Some("1"), Some("1"), "lifetime_hack"),
            Err(("package_type", "Invalid package type."))
        );
        assert!(validate_package_eligibility(Some("1"), Some("1"), "trial").is_ok());
        assert!(validate_package_eligibility(Some("1"), Some("0"), "regular").is_ok());
    }

    #[test]
    fn membership_dates_are_computed_server_side_from_term_and_trial() {
        let (s, e, is_trial, tdays) =
            compute_membership_dates("2026-01-31", "regular", Some("monthly"), Some(14)).unwrap();
        assert_eq!((s.as_str(), e.as_str(), is_trial, tdays), ("2026-01-31", "2026-02-28", 0, 0));

        let (_, e_yr, _, _) =
            compute_membership_dates("2024-02-29", "regular", Some("yearly"), None).unwrap();
        assert_eq!(e_yr, "2025-02-28");

        let (_, e_life, _, _) =
            compute_membership_dates("2026-05-10", "regular", Some("lifetime"), None).unwrap();
        assert_eq!(e_life, "9999-12-31");

        let (s_tr, e_tr, is_tr, td) =
            compute_membership_dates("2026-02-20", "trial", Some("yearly"), Some(14)).unwrap();
        assert_eq!((s_tr.as_str(), e_tr.as_str(), is_tr, td), ("2026-02-20", "2026-03-06", 1, 14));
    }

    #[test]
    fn checkout_password_resolves_from_session_hash_without_form_password() {
        let sess = json!({
            "username": "alikarimi",
            "email": "ali@example.com",
            "password_hash": "$2y$12$abcdefghijklmnopqrstuv",
            "status": "regular",
            "id": "10",
        });
        assert_eq!(
            resolve_checkout_password("", Some(&sess)),
            Ok(ResolvedPassword::Hashed("$2y$12$abcdefghijklmnopqrstuv".to_string()))
        );
        assert!(resolve_checkout_password("", None).is_err());
        assert!(resolve_checkout_password("short", Some(&sess)).is_err());
        assert_eq!(
            resolve_checkout_password("strongpass123", None),
            Ok(ResolvedPassword::Plain("strongpass123".to_string()))
        );
    }

    #[test]
    fn login_precheck_separates_admin_ban_from_locked_until() {
        assert_eq!(evaluate_login_precheck(0, false, true, Some(30)), LoginPrecheck::Banned);
        assert_eq!(evaluate_login_precheck(1, true, false, Some(2)), LoginPrecheck::Locked);
        assert_eq!(
            evaluate_login_precheck(1, false, true, Some(16)),
            LoginPrecheck::Proceed {
                clear_expired_lock: true,
                reset_attempts: true,
            }
        );
        assert_eq!(
            evaluate_login_precheck(1, false, false, Some(1)),
            LoginPrecheck::Proceed {
                clear_expired_lock: false,
                reset_attempts: false,
            }
        );
    }

    #[test]
    fn coupon_discount_recalculates_per_package_and_blocks_cross_package_bypass() {
        // Coupon valid for package 10 (50% off -> 150 on a 300 package), NOT valid for package 20
        assert_eq!(
            compute_coupon_discount(Some("percentage"), 50.0, 300.0, true, true, true),
            Ok(150.0)
        );
        // Switching to another package (in_packages = false) must fail cleanly
        assert_eq!(
            compute_coupon_discount(Some("percentage"), 50.0, 50.0, false, true, true),
            Err(CouponError::NotValidForPackage)
        );
        // Recalculated for a cheaper eligible package (20.0 * 50% = 10.0, never stale 150.0)
        assert_eq!(
            compute_coupon_discount(Some("percentage"), 50.0, 20.0, true, true, true),
            Ok(10.0)
        );
        // Fixed coupon clamped to package price, and expired/limit checks enforced
        assert_eq!(
            compute_coupon_discount(Some("fixed"), 500.0, 120.0, true, true, true),
            Ok(120.0)
        );
        assert_eq!(
            compute_coupon_discount(Some("fixed"), 10.0, 120.0, true, false, true),
            Err(CouponError::MissingOrExpired)
        );
        assert_eq!(
            compute_coupon_discount(Some("fixed"), 10.0, 120.0, true, true, false),
            Err(CouponError::MaxLimitReached)
        );
    }
}
