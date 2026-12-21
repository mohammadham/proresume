//! Online payment gateways of the PHP reference:
//! ZarinPal, Zibal, IDPay, NextPay, Pay.ir and Bank Mellat (membership checkout).
//!
//! Callbacks are public routes without CSRF. Each callback:
//! 1. locks the transaction row (`SELECT ... FOR UPDATE`) and only accepts status
//!    `pending` (any other status is a duplicate/already-processed callback),
//! 2. marks it `processing` inside that transaction,
//! 3. verifies the payment with the provider and checks the amount,
//! 4. marks it `success`, stores the checkout payload in `transactions.payload`
//!    at initiation (never trusts the client again), and grants the membership.
//! On a network error during verification the row goes back to `pending` so the
//! provider can retry the callback.

use laravel::config::Section;
use laravel::db;
use laravel::http::{client, IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::{json, Value};

use crate::config::site::Site;
use crate::http::handlers::checkout;
use crate::support::mail;

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

#[derive(Debug, db::FromRow)]
struct GatewayRow {
    id: i64,
    information: Option<String>,
}

#[derive(Debug, Clone, db::FromRow)]
struct TxRow {
    id: i64,
    amount: f64,
    currency: Option<String>,
    transaction_id: Option<String>,
    order_id: Option<String>,
    sale_order_id: Option<i64>,
    sale_reference_id: Option<i64>,

    status: Option<String>,
    payload: Option<String>,
}

enum TxLock {
    NotFound,
    Already,
    Ready(TxRow),
}

struct InitOutcome {
    redirect: Option<String>,
    error: Option<String>,
    txn_id: Option<String>,
}

impl InitOutcome {
    fn go(url: String, txn_id: String) -> Self {
        Self { redirect: Some(url), error: None, txn_id: Some(txn_id) }
    }
    fn fail(message: impl Into<String>) -> Self {
        Self { redirect: None, error: Some(message.into()), txn_id: None }
    }
}

fn info_value(gw: &GatewayRow) -> Value {
    gw.information
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or_else(|| json!({}))
}

fn info_str(info: &Value, key: &str) -> String {
    match info.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => {
            if *b {
                "1".to_string()
            } else {
                "0".to_string()
            }
        }
        _ => String::new(),
    }
}

fn sandbox_on(info: &Value) -> bool {
    match info.get("sandbox_status") {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => {
            let t = s.trim().to_ascii_lowercase();
            t == "1" || t == "true" || t == "on"
        }
        _ => false,
    }
}

fn api_base(env_key: &str, default: &str) -> String {
    std::env::var(env_key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
        .trim_end_matches('/')
        .to_string()
}

/// Callback URL for this Rust app. The admin-configured `callback_url` is used
/// only when it points at this app's own base URL; a stale URL from another
/// deployment (for example the PHP install on localhost/proresume) is ignored.
fn callback_url(site: &Site, info: &Value, path: &str) -> String {
    let configured = info_str(info, "callback_url");
    let base = site.base_url();
    if !configured.is_empty() && configured.starts_with(&base) {
        configured
    } else {
        format!("{}{}", base, path)
    }
}

fn order_id(prefix: &str) -> String {
    format!("{}_{}", prefix, laravel::str::random(32).to_lowercase())
}

fn random_digits(len: usize) -> String {
    let mut out = String::new();
    while out.len() < len {
        for c in laravel::str::random(64).chars() {
            if c.is_ascii_digit() {
                if out.is_empty() && c == '0' {
                    continue;
                }
                out.push(c);
                if out.len() == len {
                    break;
                }
            }
        }
    }
    out
}

fn val_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn val_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "1".to_string() } else { "0".to_string() }),
        _ => None,
    }
}

fn field_i64(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(val_i64)
}

fn field_str(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(val_str)
}

fn field_text(v: &Value, key: &str) -> String {
    field_str(v, key).unwrap_or_default()
}

async fn gateway_by_keyword(keyword: &str) -> laravel::Result<Option<GatewayRow>> {
    db::query!(
        "SELECT id, CAST(information AS CHAR) AS information FROM payment_gateways WHERE keyword = {keyword} LIMIT 1"
    )
    .select_one_as::<GatewayRow>()
    .await
}

/// PHP method names accepted by CheckoutController (plus the DB display names).
fn method_keyword(method: &str) -> Option<&'static str> {
    match method.trim().to_ascii_lowercase().as_str() {
        "zarinpal" => Some("zarinpal"),
        "zibal" => Some("zibal"),
        "idpay" => Some("idpay"),
        "nextpay" => Some("nextpay"),
        "pay.ir" | "payir" => Some("payir"),
        "bank mellat" | "mellat" => Some("mellat"),
        _ => None,
    }
}

fn request_ip(request: &Request) -> String {
    request
        .header("x-forwarded-for")
        .and_then(|v| v.split(',').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| request.ip().to_string())
}

struct NewTransaction<'a> {
    gateway_id: i64,
    user_id: Option<i64>,
    amount: f64,
    currency: &'a str,
    transaction_id: &'a str,
    order_id: &'a str,
    ip: &'a str,
    payment_url: Option<&'a str>,
    payload_json: &'a str,
}

async fn insert_transaction(t: NewTransaction<'_>) -> laravel::Result<()> {
    let NewTransaction {
        gateway_id,
        user_id,
        amount,
        currency,
        transaction_id,
        order_id,
        ip,
        payment_url,
        payload_json,
    } = t;
    db::query!(
        "INSERT INTO transactions (user_id, gateway_id, amount, currency, transaction_id, order_id, status, ip, payment_url, payload, created_at, updated_at) VALUES ({user_id}, {gateway_id}, {amount}, {currency}, {transaction_id}, {order_id}, 'pending', {ip}, {payment_url}, {payload_json}, NOW(), NOW())"
    )
    .insert()
    .await?;
    Ok(())
}

async fn lock_transaction(ident: &str, gateway_id: i64) -> laravel::Result<TxLock> {
    db::transaction(async |tx| -> laravel::Result<TxLock> {
        let row = db::query!(
            tx,
            "SELECT id, CAST(amount AS DOUBLE) AS amount, CAST(currency AS CHAR) AS currency, CAST(transaction_id AS CHAR) AS transaction_id, CAST(order_id AS CHAR) AS order_id, sale_order_id, sale_reference_id, CAST(status AS CHAR) AS status, CAST(payload AS CHAR) AS payload FROM transactions WHERE transaction_id = {ident} AND gateway_id = {gateway_id} ORDER BY id ASC LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<TxRow>()
        .await?;
        match row {
            None => Ok(TxLock::NotFound),
            Some(row) => {
                if row.status.as_deref() != Some("pending") {
                    return Ok(TxLock::Already);
                }
                let id = row.id;
                db::query!(tx, "UPDATE transactions SET status = 'processing', updated_at = NOW() WHERE id = {id}")
                    .update()
                    .await?;
                Ok(TxLock::Ready(row))
            }
        }
    })
    .await
}

async fn mark_failed(id: i64) -> laravel::Result<()> {
    db::query!(
        "UPDATE transactions SET status = 'failed', payload = NULL, updated_at = NOW() WHERE id = {id} AND status = 'processing'"
    )
    .update()
    .await?;
    Ok(())
}

/// Verification could not reach the provider: put the row back to `pending`
/// so a later callback (or provider retry) can verify it again.
async fn mark_pending(id: i64) -> laravel::Result<()> {
    db::query!(
        "UPDATE transactions SET status = 'pending', updated_at = NOW() WHERE id = {id} AND status = 'processing'"
    )
    .update()
    .await?;
    Ok(())
}

async fn mark_success(id: i64, tracking_code: Option<&str>) -> laravel::Result<()> {
    db::query!(
        "UPDATE transactions SET status = 'success', tracking_code = {tracking_code}, updated_at = NOW() WHERE id = {id} AND status = 'processing'"
    )
    .update()
    .await?;
    Ok(())
}

fn retry_url(session: &Session, site: &Site) -> String {
    if let Some(v) = session.get::<Value>("checkout_return") {
        let pid = v
            .get("package_id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let ptype = v
            .get("package_type")
            .and_then(|x| x.as_str())
            .unwrap_or("regular")
            .to_string();
        if !pid.is_empty() {
            return format!(
                "{}/registration/step-1/{}/{}",
                site.base_url(),
                ptype,
                pid
            );
        }
    }
    format!("{}/pricing", site.base_url())
}

fn failure_redirect(session: &Session, site: &Site, message: &str) -> Response {
    session.flash("error", message.to_string());
    Redirect::to(retry_url(session, site)).into_response()
}

fn already_processed_redirect(session: &Session, site: &Site) -> Response {
    session.flash("warning", "این تراکنش قبلاً پردازش شده است.".to_string());
    Redirect::to(retry_url(session, site)).into_response()
}

async fn grant_purchase(
    session: &Session,
    site: &Site,
    tx: &TxRow,
    details_json: String,
) -> laravel::Result<Response> {
    let pricing = format!("{}/pricing", site.base_url());
    let payload: Value = tx
        .payload
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or(Value::Null);
    let new_transaction_id = laravel::str::random(8);
    // Values for the invoice email (built before `args` moves into store()).
    let p_str = |key: &str| -> String {
        payload
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    let inv_first = p_str("first_name");
    let inv_last = p_str("last_name");
    let inv_username = p_str("username");
    let inv_email = p_str("email");
    let inv_phone = p_str("phone");
    let inv_package_title = p_str("package_title");
    let inv_payment_method = p_str("payment_method");
    let inv_currency = p_str("currency");
    let inv_website_title = p_str("website_title");
    let inv_start = payload.get("start_date").and_then(|v| v.as_str()).map(|s| s.to_string());
    let inv_expire = payload.get("expire_date").and_then(|v| v.as_str()).map(|s| s.to_string());
    let inv_amount = payload.get("price").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let inv_package_price = payload.get("package_price").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let inv_language_id = payload.get("language_id").and_then(|v| v.as_i64()).unwrap_or(0);
    let inv_currency_position = p_str("settings_json")
        .parse::<Value>()
        .ok()
        .and_then(|v| {
            v.get("base_currency_text_position")
                .and_then(|p| p.as_str())
                .map(|p| p.to_string())
        })
        .unwrap_or_else(|| "right".to_string());
    let Some(args) = checkout::store_args_from_payload(&payload, &new_transaction_id, details_json)
    else {
        session.flash(
            "error",
            "پرداخت تأیید شد اما اطلاعات خرید در سشن موجود نبود. با پشتیبانی تماس بگیرید.".to_string(),
        );
        return Ok(Redirect::to(pricing).into_response());
    };
    checkout::store(args).await?;
    // The purchase payload holds personal data and the password hash; it is no
    // longer needed once the account and membership exist.
    let tx_id = tx.id;
    db::query!("UPDATE transactions SET payload = NULL, updated_at = NOW() WHERE id = {tx_id}")
        .update()
        .await?;
    // Membership confirmation email with the invoice PDF.
    let invoice = mail::InvoiceMail {
        language_id: inv_language_id,
        template_type: "registration_with_premium_package",
        first_name: &inv_first,
        last_name: &inv_last,
        username: &inv_username,
        email: &inv_email,
        phone: &inv_phone,
        package_title: &inv_package_title,
        package_price: inv_package_price,
        amount: inv_amount,
        payment_method: &inv_payment_method,
        start_date: inv_start.as_deref(),
        expire_date: inv_expire.as_deref(),
        currency: &inv_currency,
        currency_position: &inv_currency_position,
        website_title: &inv_website_title,
        order_id: &new_transaction_id,
    };
    if let Err(e) = mail::send_invoice_email(&invoice).await {
        tracing::warn!("invoice email failed: {}", e);
    }
    let lang = checkout::current_lang(session).await?;
    session.flash("success", checkout::trans(&lang, "successful payment"));
    for key in [
        "request",
        "amount",
        "paymentFor",
        "coupon",
        "coupon_amount",
        "checkout_return",
        "payment_txn_id",
        "payment_gateway",
    ] {
        session.forget(key);
    }
    Ok(Redirect::to(format!("{}/success", site.base_url())).into_response())
}

fn amount_ok(returned: Option<i64>, expected: f64) -> bool {
    match returned {
        Some(a) => a == expected.round() as i64,
        None => true,
    }
}

// ---------------------------------------------------------------------------
// Checkout entry point (called from membership_checkout)
// ---------------------------------------------------------------------------

pub async fn checkout_online(
    session: &Session,
    site: &Site,
    request: &Request,
    payment_method: &str,
    price: f64,
    currency: &str,
    payload: &Value,
) -> laravel::Result<Option<Response>> {
    let Some(keyword) = method_keyword(payment_method) else {
        return Ok(None);
    };
    let Some(gw) = gateway_by_keyword(keyword).await? else {
        return Ok(Some(gateway_error("درگاه پرداخت انتخاب شده فعال نیست.")));
    };
    let info = info_value(&gw);
    let payload_json = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string());
    let ip = request_ip(request);
    let user_id: Option<i64> = session.get::<i64>("user_id");

    let outcome = match keyword {
        "zarinpal" => initiate_zarinpal(site, &gw, &info, user_id, &ip, price, currency, payload, &payload_json).await?,
        "zibal" => initiate_zibal(site, &gw, &info, user_id, &ip, price, currency, payload, &payload_json).await?,
        "idpay" => initiate_idpay(site, &gw, &info, user_id, &ip, price, currency, payload, &payload_json).await?,
        "nextpay" => initiate_nextpay(site, &gw, &info, user_id, &ip, price, currency, payload, &payload_json).await?,
        "payir" => initiate_payir(site, &gw, &info, user_id, &ip, price, currency, payload, &payload_json).await?,
        "mellat" => initiate_mellat(site, &gw, &info, user_id, &ip, price, currency, payload, &payload_json).await?,
        _ => InitOutcome::fail("درگاه پرداخت انتخاب شده فعال نیست."),
    };

    match (outcome.redirect, outcome.error, outcome.txn_id) {
        (Some(url), _, txn_id) => {
            if let Some(txn_id) = txn_id {
                session_txn(session, &txn_id, keyword);
            }
            session.put(
                "checkout_return",
                json!({
                    "package_type": payload.get("package_type").and_then(|v| v.as_str()).unwrap_or("regular"),
                    "package_id": payload.get("package_id").map(|v| v.to_string()).unwrap_or_else(|| "10".to_string()),
                }),
            );
            Ok(Some(
                Json(json!({"redirect": url})).into_response(),
            ))
        }
        (_, Some(message), _) => Ok(Some(gateway_error(&message))),
        _ => Ok(Some(gateway_error("خطا در اتصال به درگاه پرداخت."))),
    }
}

fn gateway_error(message: &str) -> Response {
    Json(json!({"errors": {"payment_method": [message]}}))
        .into_response()
        .with_status(StatusCode::UNPROCESSABLE_ENTITY)
}

fn session_txn(session: &Session, txn_id: &str, keyword: &str) {
    session.put("payment_txn_id", txn_id.to_string());
    session.put("payment_gateway", keyword.to_string());
}

fn check_currency(currency: &str) -> Result<String, String> {
    let cur = currency.trim().to_ascii_uppercase();
    if cur == "IRR" || cur == "IRT" {
        Ok(cur)
    } else {
        Err("ارز پایه سایت با درگاه ایرانی سازگار نیست.".to_string())
    }
}

// ---------------------------------------------------------------------------
// ZarinPal (v4)
// ---------------------------------------------------------------------------

fn zarinpal_error_message(code: i64) -> String {
    let msg = match code {
        -9 => "خطای اعتبارسنجی",
        -10 => "مرچنت کد یافت نشد یا آی‌پی صحیح نیست",
        -11 => "مرچنت غیرفعال است",
        -12 => "تلاش بیش از حد در یک بازه زمانی کوتاه",
        -15 => "ترمینال به حالت تعلیق در آمده",
        -16 => "سطح تایید پذیرنده کافی نیست",
        -30 => "اجازه تسویه اشتراکی شناور ندارید",
        -31 => "حساب بانکی تسویه اضافه کنید",
        -32 => "مبلغ تسهیم نامعتبر",
        -33 => "درصدهای تسهیم اشتراکی اشتباه است",
        -34 => "مجموع تسهیمات بیش از کل است",
        -35 => "تعداد دریافت‌کنندگان بیش از حد",
        -40 => "پارامترهای اضافی نامعتبر",
        -41 => "مرچنت تایید نشده",
        -42 => "تراکنش در انتظار تایید",
        -50 => "مبلغ پرداخت شده با مقدار در وریفای متفاوت است",
        -51 => "پرداخت ناموفق",
        -52 => "خطای غیرمنتظره",
        -53 => "اتوریتی برای این مرچنت کد نیست",
        -54 => "اتوریتی نامعتبر",
        _ => "",
    };
    msg.to_string()
}

fn zarinpal_bases(info: &Value) -> (String, String) {
    let sb = sandbox_on(info);
    let api = api_base(
        "ZARINPAL_API_BASE",
        if sb {
            "https://sandbox.zarinpal.com"
        } else {
            "https://api.zarinpal.com"
        },
    );
    let start = api_base(
        "ZARINPAL_STARTPAY_BASE",
        if sb {
            "https://sandbox.zarinpal.com"
        } else {
            "https://www.zarinpal.com"
        },
    );
    (api, start)
}

#[allow(clippy::too_many_arguments)]
async fn initiate_zarinpal(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount_rial = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount_rial < 1000 {
        return Ok(InitOutcome::fail("مبلغ کمتر از حداقل مجاز درگاه است."));
    }
    let merchant = info_str(info, "merchant_id");
    let description = {
        let d = info_str(info, "description");
        if d.is_empty() { "پرداخت اشتراک".to_string() } else { d }
    };
    let callback = callback_url(site, info, "/zarinpal/success");
    let (api, start) = zarinpal_bases(info);
    let url = format!("{}/pg/v4/payment/request.json", api);
    let body = json!({
        "merchant_id": merchant,
        "amount": amount_rial,
        "callback_url": callback,
        "description": description,
        "metadata": {
            "mobile": field_text(payload, "phone"),
            "email": field_text(payload, "email"),
        }
    });
    let response = match client::post(&url).accept_json().timeout(30.seconds()).json(&body).await {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let data = result.get("data").cloned().unwrap_or(Value::Null);
    let code = field_i64(&data, "code");
    if code == Some(100) {
        let Some(authority) = field_str(&data, "authority") else {
            return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت."));
        };
        let oid = order_id("ZARINPAL");
        insert_transaction(NewTransaction {
            gateway_id: gw.id,
            user_id,
            amount: amount_rial as f64,
            currency: "IRR",
            transaction_id: &authority,
            order_id: &oid,
            ip,
            payment_url: None,
            payload_json,
        })
        .await?;
        return Ok(InitOutcome::go(
            format!("{}/pg/StartPay/{}", start, authority),
            authority,
        ));
    }
    let msg = code
        .map(zarinpal_error_message)
        .filter(|m| !m.is_empty())
        .or_else(|| result.get("errors").and_then(|e| field_str(e, "message")))
        .unwrap_or_else(|| "خطا در اتصال به درگاه پرداخت.".to_string());
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// Zibal
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn initiate_zibal(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount_rial = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount_rial < 1000 {
        return Ok(InitOutcome::fail("حداقل مبلغ قابل پرداخت ۱،۰۰۰ ریال است."));
    }
    let sb = sandbox_on(info);
    let merchant = if sb { "zibal".to_string() } else { info_str(info, "merchant_id") };
    let description = {
        let d = info_str(info, "description");
        if d.is_empty() { "پرداخت اشتراک".to_string() } else { d }
    };
    let callback = callback_url(site, info, "/zibal/success");
    let base = api_base("ZIBAL_API_BASE", "https://gateway.zibal.ir");
    let oid = order_id("ZIBAL");
    let body = json!({
        "merchant": merchant,
        "amount": amount_rial,
        "callbackUrl": callback,
        "description": description,
        "mobile": field_text(payload, "phone"),
        "orderId": oid,
    });
    let response = match client::post(format!("{}/v1/request", base))
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if field_i64(&result, "result") == Some(100) {
        let Some(track_id) = field_str(&result, "trackId") else {
            return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت."));
        };
        insert_transaction(NewTransaction {
            gateway_id: gw.id,
            user_id,
            amount: amount_rial as f64,
            currency: "IRR",
            transaction_id: &track_id,
            order_id: &oid,
            ip,
            payment_url: None,
            payload_json,
        })
        .await?;
        return Ok(InitOutcome::go(
            format!("{}/start/{}", base, track_id),
            track_id,
        ));
    }
    let msg = field_str(&result, "message").unwrap_or_else(|| "خطا در اتصال به درگاه پرداخت.".to_string());
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// IDPay (v1.1)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn initiate_idpay(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount < 10000 {
        return Ok(InitOutcome::fail("حداقل مبلغ قابل پرداخت ۱۰،۰۰۰ ریال است."));
    }
    let api_key = info_str(info, "api_key");
    if api_key.is_empty() {
        return Ok(InitOutcome::fail("درگاه IDPay تنظیم نشده است."));
    }
    let sb = sandbox_on(info);
    let callback = callback_url(site, info, "/idpay/success");
    let oid = order_id("IDPAY");
    let name = {
        let full = format!(
            "{} {}",
            field_text(payload, "first_name"),
            field_text(payload, "last_name")
        )
        .trim()
        .to_string();
        if full.is_empty() { "کاربر".to_string() } else { full }
    };
    let body = json!({
        "order_id": oid,
        "amount": amount,
        "name": name,
        "phone": field_text(payload, "phone"),
        "mail": field_text(payload, "email"),
        "desc": "پرداخت از طریق IDPay",
        "callback": callback,
    });
    let base = api_base("IDPAY_API_BASE", "https://api.idpay.ir");
    let response = match client::post(format!("{}/v1.1/payment", base))
        .accept_json()
        .header("X-API-KEY", api_key.as_str())
        .header("X-SANDBOX", if sb { "1" } else { "0" })
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در پرداخت. لطفاً مجدداً تلاش کنید.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() {
        if let (Some(id), Some(link)) = (field_str(&result, "id"), field_str(&result, "link")) {
            insert_transaction(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: amount as f64,
                currency: "IRR",
                transaction_id: &id,
                order_id: &oid,
                ip,
                payment_url: Some(&link),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go(link, id));
        }
    }
    let msg = field_str(&result, "error_message")
        .or_else(|| field_str(&result, "error_code"))
        .unwrap_or_else(|| "خطا در ارتباط با درگاه".to_string());
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// NextPay
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn initiate_nextpay(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount = price.round() as i64;
    let min = if cur == "IRT" { 100 } else { 1000 };
    if amount < min {
        return Ok(InitOutcome::fail("مبلغ کمتر از حداقل مجاز درگاه است."));
    }
    let api_key = info_str(info, "api_key");
    if api_key.is_empty() {
        return Ok(InitOutcome::fail("درگاه NextPay تنظیم نشده است."));
    }
    let callback = callback_url(site, info, "/nextpay/success");
    let oid = order_id("NEXTPAY");
    let payer_name = {
        let full = format!(
            "{} {}",
            field_text(payload, "first_name"),
            field_text(payload, "last_name")
        )
        .trim()
        .to_string();
        if full.is_empty() { "کاربر".to_string() } else { full }
    };
    let body = json!({
        "api_key": api_key,
        "amount": amount,
        "order_id": oid,
        "callback_url": callback,
        "payer_name": payer_name,
        "payer_mobile": field_text(payload, "phone"),
        "payer_email": field_text(payload, "email"),
        "description": "پرداخت از طریق NextPay",
        "currency": cur,
    });
    let base = api_base("NEXTPAY_API_BASE", "https://nextpay.org");
    let response = match client::post(format!("{}/nx/gateway/token", base))
        .accept_json()
        .timeout(30.seconds())
        .form(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در پرداخت. لطفاً مجدداً تلاش کنید.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() && field_i64(&result, "code") == Some(-1) {
        if let Some(trans_id) = field_str(&result, "trans_id") {
            let link = format!("{}/nx/gateway/payment/{}", base, trans_id);
            insert_transaction(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: amount as f64,
                currency: &cur,
                transaction_id: &trans_id,
                order_id: &oid,
                ip,
                payment_url: Some(&link),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go(link, trans_id));
        }
    }
    let msg = field_str(&result, "message")
        .or_else(|| field_str(&result, "code"))
        .unwrap_or_else(|| "خطا در ارتباط با درگاه".to_string());
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// Pay.ir (v2)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn initiate_payir(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount < 10000 {
        return Ok(InitOutcome::fail("حداقل مبلغ قابل پرداخت ۱۰،۰۰۰ ریال است."));
    }
    let api_key = info_str(info, "api_key");
    if api_key.is_empty() {
        return Ok(InitOutcome::fail("درگاه Pay.ir تنظیم نشده است."));
    }
    let sb = sandbox_on(info);
    let callback = callback_url(site, info, "/payir/success");
    let oid = order_id("PAYIR");
    let body = json!({
        "api": api_key,
        "amount": amount,
        "redirect": callback,
        "mobile": field_text(payload, "phone"),
        "factorNumber": oid,
        "description": "پرداخت از طریق Pay.ir",
    });
    let base = api_base("PAYIR_API_BASE", "https://pay.ir");
    let send_path = if sb { "/pg/sandbox/send" } else { "/pg/send" };
    let response = match client::post(format!("{}{}", base, send_path))
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در پرداخت. لطفاً بعداً تلاش کنید.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() && field_i64(&result, "status") == Some(1) {
        if let Some(token) = field_str(&result, "token").filter(|t| !t.is_empty()) {
            let link = if sb {
                format!("{}/pg/sandbox/{}", base, token)
            } else {
                format!("{}/pg/{}", base, token)
            };
            insert_transaction(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: amount as f64,
                currency: "IRR",
                transaction_id: &token,
                order_id: &oid,
                ip,
                payment_url: Some(&link),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go(link, token));
        }
    }
    if response.successful() {
        if let Some(err) = field_str(&result, "errorMessage").or_else(|| field_str(&result, "errorCode")) {
            // PHP logs the provider error and shows the generic message.
            let _ = err;
        }
    }
    Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت."))
}

// ---------------------------------------------------------------------------
// Bank Mellat (Saman / Behpardakht SOAP)
// ---------------------------------------------------------------------------

#[derive(Debug, db::FromRow)]
struct LocalTimeRow {
    local_date: String,
    local_time: String,
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Text of the first element with the given local name (namespace prefix ignored).
fn xml_tag_value(body: &str, local: &str) -> Option<String> {
    let mut i = 0;
    while let Some(rel) = body[i..].find('<') {
        let start = i + rel;
        let gt_rel = body[start..].find('>')?;
        let gt = start + gt_rel;
        let tag = &body[start + 1..gt];
        if !tag.starts_with('/') && !tag.starts_with('?') && !tag.starts_with('!') {
            let name = tag
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            let local_name = name.rsplit(':').next().unwrap_or(name);
            if local_name == local {
                let content_start = gt + 1;
                if let Some(end_rel) = body[content_start..].find("</") {
                    let end = content_start + end_rel;
                    return Some(body[content_start..end].trim().to_string());
                }
            }
        }
        i = gt + 1;
    }
    None
}

fn mellat_error_message(code: i64) -> String {
    let msg = match code {
        11 => "ترمینال نامعتبر",
        12 => "نام کاربری یا رمز عبور نامعتبر",
        13 => "شماره سفارش نامعتبر",
        14 => "مبلغ نامعتبر",
        15 => "تاریخ یا زمان نامعتبر",
        16 => "تراکنش یافت نشد",
        17 => "قبلاً تایید شده",
        18 => "منقضی شده",
        19 => "بازگرداندن مجاز نیست",
        20 => "موجودی کافی نیست",
        99 => "خطای عمومی",
        _ => "",
    };
    msg.to_string()
}

fn mellat_bases() -> (String, String) {
    let api = api_base("MELLAT_API_BASE", "https://bpm.shaparak.ir");
    let start = api_base("MELLAT_STARTPAY_BASE", "https://bpm.shaparak.ir");
    (api, start)
}

async fn mellat_soap(api: &str, action: &str, body: &str) -> Result<String, ()> {
    let url = format!("{}/pgwchannel/services/pgw", api);
    let response = client::post(&url)
        .header("SOAPAction", format!("\"{}\"", action))
        .timeout(30.seconds())
        .body(body.as_bytes().to_vec(), "text/xml; charset=utf-8")
        .await
        .map_err(|_| ())?;
    let text = response.text().to_string();
    if text.trim().is_empty() {
        return Err(());
    }
    Ok(text)
}

#[allow(clippy::too_many_arguments)]
async fn initiate_mellat(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    _payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount < 10000 {
        return Ok(InitOutcome::fail("مبلغ کمتر از حداقل مجاز درگاه است."));
    }
    let terminal_id = info_str(info, "terminal_id");
    let username = info_str(info, "username");
    let password = info_str(info, "password");
    let callback = callback_url(site, info, "/mellat/success");
    let order_id_num = random_digits(10);
    let lt = db::query!(
        "SELECT DATE_FORMAT(NOW(), '%Y%m%d') AS local_date, DATE_FORMAT(NOW(), '%H%i%s') AS local_time"
    )
    .select_one_as::<LocalTimeRow>()
    .await?
    .unwrap_or(LocalTimeRow {
        local_date: "20260101".to_string(),
        local_time: "000000".to_string(),
    });
    let inner = format!(
        "<inter:bpPayRequest><terminalId>{}</terminalId><userName>{}</userName><userPassword>{}</userPassword><orderId>{}</orderId><amount>{}</amount><localDate>{}</localDate><localTime>{}</localTime><additionalData></additionalData><callBackUrl>{}</callBackUrl></inter:bpPayRequest>",
        xml_escape(&terminal_id),
        xml_escape(&username),
        xml_escape(&password),
        xml_escape(&order_id_num),
        amount,
        xml_escape(&lt.local_date),
        xml_escape(&lt.local_time),
        xml_escape(&callback),
    );
    let envelope = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:inter=\"http://interfaces.core.sw.bps.com/\"><soapenv:Header/><soapenv:Body>{}</soapenv:Body></soapenv:Envelope>",
        inner
    );
    let (api, start) = mellat_bases();
    let text = match mellat_soap(&api, "bpPayRequest", &envelope).await {
        Ok(t) => t,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت.")),
    };
    let Some(result_text) = xml_tag_value(&text, "bpPayRequestResult") else {
        return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت."));
    };
    // The bank answers "code,refId" (older WSDL returned a single value).
    let trimmed = result_text.trim();
    let (code, ref_id) = if let Some((c, r)) = trimmed.split_once(',') {
        (c.trim().to_string(), r.trim().to_string())
    } else if let Ok(n) = trimmed.parse::<i64>() {
        if n > 0 {
            ("0".to_string(), trimmed.to_string())
        } else {
            (trimmed.to_string(), String::new())
        }
    } else if !trimmed.is_empty() {
        ("0".to_string(), trimmed.to_string())
    } else {
        ("-1".to_string(), String::new())
    };
    if code == "0" && !ref_id.is_empty() {
        insert_transaction(NewTransaction {
            gateway_id: gw.id,
            user_id,
            amount: amount as f64,
            currency: "IRR",
            transaction_id: &ref_id,
            order_id: &order_id_num,
            ip,
            payment_url: None,
            payload_json,
        })
        .await?;
        return Ok(InitOutcome::go(
            format!("{}/pgwchannel/startpay.mellat?refId={}", start, ref_id),
            ref_id,
        ));
    }
    let n: i64 = code.parse().unwrap_or(0);
    let mapped = mellat_error_message(n);
    let msg = if mapped.is_empty() {
        format!("خطا در درگاه پرداخت: کد {}", code)
    } else {
        mapped
    };
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// Callback input (query + form body; all fields optional strings)
// ---------------------------------------------------------------------------

#[laravel::input]
struct CallbackBody {
    authority: Option<String>,
    #[serde(rename = "Authority")]
    authority_cap: Option<String>,
    status: Option<String>,
    #[serde(rename = "Status")]
    status_cap: Option<String>,
    #[serde(rename = "trackId", alias = "trackid")]
    track_id: Option<String>,
    #[serde(rename = "trans_id")]
    trans_id: Option<String>,
    id: Option<String>,
    token: Option<String>,
    #[serde(rename = "RefId", alias = "refId", alias = "refid")]
    ref_id: Option<String>,
    #[serde(rename = "ResCode", alias = "resCode", alias = "rescode")]
    res_code: Option<String>,
    #[serde(rename = "SaleOrderId", alias = "saleOrderId", alias = "saleorderid")]
    sale_order_id: Option<String>,
    #[serde(rename = "SaleReferenceId", alias = "saleReferenceId", alias = "salereferenceid")]
    sale_reference_id: Option<String>,
}

#[laravel::query]
#[derive(Default)]
struct CallbackQuery {
    authority: Option<String>,
    #[serde(rename = "Authority")]
    authority_cap: Option<String>,
    status: Option<String>,
    #[serde(rename = "Status")]
    status_cap: Option<String>,
    #[serde(rename = "trackId", alias = "trackid")]
    track_id: Option<String>,
    #[serde(rename = "trans_id")]
    trans_id: Option<String>,
    id: Option<String>,
    token: Option<String>,
    #[serde(rename = "RefId", alias = "refId", alias = "refid")]
    ref_id: Option<String>,
    #[serde(rename = "ResCode", alias = "resCode", alias = "rescode")]
    res_code: Option<String>,
    #[serde(rename = "SaleOrderId", alias = "saleOrderId", alias = "saleorderid")]
    sale_order_id: Option<String>,
    #[serde(rename = "SaleReferenceId", alias = "saleReferenceId", alias = "salereferenceid")]
    sale_reference_id: Option<String>,
}

#[derive(Default)]
struct Cb {
    authority: String,
    status: String,
    track_id: String,
    trans_id: String,
    id: String,
    token: String,
    ref_id: String,
    res_code: String,
    sale_order_id: String,
    sale_reference_id: String,
}

fn pick(parts: &[Option<String>]) -> String {
    parts
        .iter()
        .filter_map(|p| p.as_deref())
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string()
}

async fn read_cb(request: &Request) -> laravel::Result<Cb> {
    let body = request.parse::<CallbackBody>().unwrap_or(CallbackBody {
        authority: None,
        authority_cap: None,
        status: None,
        status_cap: None,
        track_id: None,
        trans_id: None,
        id: None,
        token: None,
        ref_id: None,
        res_code: None,
        sale_order_id: None,
        sale_reference_id: None,
    });
    let query = request.query::<CallbackQuery>().await.unwrap_or_default();
    Ok(Cb {
        authority: pick(&[body.authority_cap, body.authority, query.authority_cap.clone(), query.authority.clone()]),
        status: pick(&[body.status_cap, body.status, query.status_cap.clone(), query.status.clone()]),
        track_id: pick(&[body.track_id, query.track_id.clone()]),
        trans_id: pick(&[body.trans_id, query.trans_id.clone()]),
        id: pick(&[body.id, query.id.clone()]),
        token: pick(&[body.token, query.token.clone()]),
        ref_id: pick(&[body.ref_id, query.ref_id.clone()]),
        res_code: pick(&[body.res_code, query.res_code.clone()]),
        sale_order_id: pick(&[body.sale_order_id, query.sale_order_id.clone()]),
        sale_reference_id: pick(&[body.sale_reference_id, query.sale_reference_id.clone()]),
    })
}

async fn require_locked(
    session: &Session,
    site: &Site,
    ident: &str,
    gw: &GatewayRow,
) -> laravel::Result<Result<TxRow, Response>> {
    if ident.is_empty() {
        return Ok(Err(failure_redirect(session, site, "تراکنش یافت نشد.")));
    }
    match lock_transaction(ident, gw.id).await? {
        TxLock::NotFound => Ok(Err(failure_redirect(session, site, "تراکنش یافت نشد."))),
        TxLock::Already => Ok(Err(already_processed_redirect(session, site))),
        TxLock::Ready(tx) => Ok(Ok(tx)),
    }
}

// ---------------------------------------------------------------------------
// Callbacks
// ---------------------------------------------------------------------------

pub async fn zarinpal_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("zarinpal").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.authority, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.status == "OK" && !cb.authority.is_empty() {
        let info = info_value(&gw);
        let merchant = info_str(&info, "merchant_id");
        let (api, _) = zarinpal_bases(&info);
        let body = json!({
            "merchant_id": merchant,
            "authority": cb.authority,
            "amount": tx.amount.round() as i64,
        });
        let response = match client::post(format!("{}/pg/v4/payment/verify.json", api))
            .accept_json()
            .timeout(30.seconds())
            .json(&body)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت."));
            }
        };
        let result = response.json::<Value>().unwrap_or(Value::Null);
        let data = result.get("data").cloned().unwrap_or(Value::Null);
        let code = field_i64(&data, "code");
        if code == Some(100) || code == Some(101) {
            let ref_id = field_str(&data, "ref_id").unwrap_or_default();
            mark_success(tx.id, Some(ref_id.as_str())).await?;
            let details = json!({
                "authority": cb.authority,
                "ref_id": ref_id,
                "code": code,
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        let error_code = code.unwrap_or(0);
        let mapped = zarinpal_error_message(error_code);
        let msg = if !mapped.is_empty() {
            mapped
        } else {
            result
                .get("errors")
                .and_then(|e| field_str(e, "message"))
                .unwrap_or_else(|| "خطا در تایید پرداخت".to_string())
        };
        return Ok(failure_redirect(&session, site, &msg));
    }
    mark_failed(tx.id).await?;
    let msg = if cb.status == "NOK" {
        "پرداخت توسط کاربر لغو شد یا ناموفق بود."
    } else {
        "پرداخت ناموفق بود."
    };
    Ok(failure_redirect(&session, site, msg))
}

pub async fn zibal_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("zibal").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.track_id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.status != "1" {
        mark_failed(tx.id).await?;
        return Ok(failure_redirect(
            &session,
            site,
            "پرداخت توسط کاربر لغو شد یا ناموفق بود",
        ));
    }
    let info = info_value(&gw);
    let merchant = if sandbox_on(&info) {
        "zibal".to_string()
    } else {
        info_str(&info, "merchant_id")
    };
    let base = api_base("ZIBAL_API_BASE", "https://gateway.zibal.ir");
    let body = json!({ "merchant": merchant, "trackId": cb.track_id });
    let response = match client::post(format!("{}/v1/verify", base))
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => {
            mark_pending(tx.id).await?;
            return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت."));
        }
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let code = field_i64(&result, "result");
    let returned_amount = field_i64(&result, "amount");
    let ok_amount = amount_ok(returned_amount, tx.amount);
    if (code == Some(100) || code == Some(201)) && ok_amount {
        let ref_id = field_str(&result, "refNumber").unwrap_or_default();
        mark_success(tx.id, Some(ref_id.as_str())).await?;
        let details = json!({
            "trackId": cb.track_id,
            "ref_id": ref_id,
            "code": code,
        })
        .to_string();
        return grant_purchase(&session, site, &tx, details).await;
    }
    mark_failed(tx.id).await?;
    let msg = if !ok_amount {
        "مبلغ تایید شده با سفارش هم‌خوانی ندارد.".to_string()
    } else {
        field_str(&result, "message").unwrap_or_else(|| "خطا در تایید پرداخت".to_string())
    };
    Ok(failure_redirect(&session, site, &msg))
}

pub async fn idpay_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("idpay").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.status == "10" {
        let info = info_value(&gw);
        let api_key = info_str(&info, "api_key");
        let base = api_base("IDPAY_API_BASE", "https://api.idpay.ir");
        let body = json!({ "id": cb.id, "order_id": tx.order_id });
        let response = match client::post(format!("{}/v1.1/payment/verify", base))
            .accept_json()
            .header("X-API-KEY", api_key.as_str())
            .header("X-SANDBOX", if sandbox_on(&info) { "1" } else { "0" })
            .timeout(30.seconds())
            .json(&body)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(
                    &session,
                    site,
                    "خطا در تایید پرداخت. لطفاً مجدداً تلاش کنید.",
                ));
            }
        };
        let result = response.json::<Value>().unwrap_or(Value::Null);
        let status_ok = field_i64(&result, "status") == Some(100);
        let returned_amount = field_i64(&result, "amount");
        let ok_amount = amount_ok(returned_amount, tx.amount);
        if response.successful() && status_ok && returned_amount.is_some() && ok_amount {
            let track_id = field_str(&result, "track_id").unwrap_or_default();
            mark_success(tx.id, Some(track_id.as_str())).await?;
            let details = json!({
                "transaction_id": tx.transaction_id.clone().unwrap_or_default(),
                "tracking_code": track_id,
                "gateway": "IDPay",
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        let mismatch = returned_amount.is_some() && !ok_amount;
        let msg = if mismatch {
            "مبلغ تایید شده با سفارش هم‌خوانی ندارد.".to_string()
        } else {
            field_str(&result, "error_message").unwrap_or_else(|| "پرداخت تایید نشد.".to_string())
        };
        return Ok(failure_redirect(&session, site, &msg));
    }
    mark_failed(tx.id).await?;
    let msg = match cb.status.as_str() {
        "-1" => "ارسال اطلاعات ناموفق بود.".to_string(),
        "-2" => "خطای داخلی سیستم.".to_string(),
        "-3" => "اطلاعات ارسال شده نامعتبر است.".to_string(),
        "-4" => "مبلغ کمتر از حداقل مجاز است.".to_string(),
        "-5" => "مبلغ بیشتر از حداکثر مجاز است.".to_string(),
        "-6" => "تراکنش تکراری است.".to_string(),
        "-7" => "IP Address شما مسدود شده است.".to_string(),
        "-8" => "حداقل مبلغ برای این درگاه 10,000 ریال است.".to_string(),
        other => format!("پرداخت ناموفق بود. کد وضعیت: {}", other),
    };
    Ok(failure_redirect(&session, site, &msg))
}

pub async fn nextpay_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("nextpay").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.trans_id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if !cb.trans_id.is_empty() && cb.status.eq_ignore_ascii_case("OK") {
        let info = info_value(&gw);
        let api_key = info_str(&info, "api_key");
        let base = api_base("NEXTPAY_API_BASE", "https://nextpay.org");
        let currency = tx.currency.clone().unwrap_or_else(|| "IRT".to_string());
        let body = json!({
            "api_key": api_key,
            "trans_id": cb.trans_id,
            "order_id": tx.order_id,
            "amount": tx.amount.round() as i64,
            "currency": currency,
        });
        let response = match client::post(format!("{}/nx/gateway/verify", base))
            .accept_json()
            .timeout(30.seconds())
            .form(&body)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(
                    &session,
                    site,
                    "خطا در تایید پرداخت. لطفاً مجدداً تلاش کنید.",
                ));
            }
        };
        let result = response.json::<Value>().unwrap_or(Value::Null);
        let code = field_i64(&result, "code");
        let returned_amount = field_i64(&result, "amount");
        let ok_amount = amount_ok(returned_amount, tx.amount);
        if response.successful() && code == Some(0) && ok_amount {
            mark_success(tx.id, Some(cb.trans_id.as_str())).await?;
            let details = json!({
                "transaction_id": tx.transaction_id.clone().unwrap_or_default(),
                "tracking_code": cb.trans_id,
                "gateway": "NextPay",
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        let msg = if !ok_amount {
            "مبلغ تایید شده با سفارش هم‌خوانی ندارد.".to_string()
        } else {
            field_str(&result, "message").unwrap_or_else(|| "پرداخت تایید نشد.".to_string())
        };
        return Ok(failure_redirect(&session, site, &msg));
    }
    mark_failed(tx.id).await?;
    let msg = match cb.status.as_str() {
        "1" => "مبلغ کمتر از حداقل مجاز است.".to_string(),
        "2" => "مبلغ بیشتر از حداکثر مجاز است.".to_string(),
        "3" => "IP مسدود شده است.".to_string(),
        "4" => "تراکنش تکراری است.".to_string(),
        "5" => "اطلاعات ارسال شده نامعتبر است.".to_string(),
        "6" => "درگاه غیر فعال است.".to_string(),
        "7" => "پرداخت لغو شده توسط کاربر.".to_string(),
        "8" => "خطای داخلی سیستم.".to_string(),
        other => format!("پرداخت ناموفق بود. کد وضعیت: {}", other),
    };
    Ok(failure_redirect(&session, site, &msg))
}

pub async fn payir_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    if cb.token.is_empty() {
        return Ok(failure_redirect(&session, site, "اطلاعات پرداخت ناقص است."));
    }
    let Some(gw) = gateway_by_keyword("payir").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.token, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.status == "1" {
        let info = info_value(&gw);
        let api_key = info_str(&info, "api_key");
        let sb = sandbox_on(&info);
        let base = api_base("PAYIR_API_BASE", "https://pay.ir");
        let path = if sb { "/pg/sandbox/verify" } else { "/pg/verify" };
        let body = json!({ "api": api_key, "token": cb.token });
        let response = match client::post(format!("{}{}", base, path))
            .accept_json()
            .timeout(30.seconds())
            .json(&body)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(
                    &session,
                    site,
                    "خطا در تایید پرداخت. لطفاً با پشتیبانی تماس بگیرید.",
                ));
            }
        };
        let result = response.json::<Value>().unwrap_or(Value::Null);
        if response.successful() && field_i64(&result, "status") == Some(1) {
            let verified_amount = field_i64(&result, "amount");
            if verified_amount.is_some() && !amount_ok(verified_amount, tx.amount) {
                mark_failed(tx.id).await?;
                return Ok(failure_redirect(
                    &session,
                    site,
                    "مبلغ تایید شده با سفارش هم‌خوانی ندارد.",
                ));
            }
            let tracking = field_str(&result, "transId").unwrap_or_else(|| cb.token.clone());
            mark_success(tx.id, Some(tracking.as_str())).await?;
            let details = json!({
                "transaction_id": tx.transaction_id.clone().unwrap_or_default(),
                "tracking_code": tracking,
                "gateway": "Pay.ir",
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        return Ok(failure_redirect(&session, site, "پرداخت تایید نشد."));
    }
    mark_failed(tx.id).await?;
    let msg = match cb.status.as_str() {
        "0" => "پرداخت ناموفق بود.".to_string(),
        "-1" => "مبلغ کمتر از حداقل مجاز است.".to_string(),
        "-2" => "مبلغ بیشتر از حداکثر مجاز است.".to_string(),
        "-3" => "IP مسدود شده است.".to_string(),
        "-4" => "تراکنش تکراری است.".to_string(),
        "-5" => "اطلاعات ارسال شده نامعتبر است.".to_string(),
        "-6" => "درگاه غیر فعال است.".to_string(),
        "-7" => "پرداخت لغو شده توسط کاربر.".to_string(),
        "-8" => "خطای داخلی سیستم.".to_string(),
        other => format!("پرداخت ناموفق بود. کد وضعیت: {}", other),
    };
    Ok(failure_redirect(&session, site, &msg))
}

pub async fn mellat_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("mellat").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    // Persist the bank's sale ids on the transaction before locking, like PHP.
    if !cb.ref_id.is_empty() && (!cb.sale_order_id.is_empty() || !cb.sale_reference_id.is_empty()) {
        let so: i64 = cb.sale_order_id.parse().unwrap_or(0);
        let sr: i64 = cb.sale_reference_id.parse().unwrap_or(0);
        let ref_id = cb.ref_id.clone();
        let gid = gw.id;
        db::query!(
            "UPDATE transactions SET sale_order_id = {so}, sale_reference_id = {sr}, updated_at = NOW() WHERE transaction_id = {ref_id} AND gateway_id = {gid}"
        )
        .update()
        .await?;
    }
    let tx = match require_locked(&session, site, &cb.ref_id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.res_code == "0" && !cb.ref_id.is_empty() {
        let info = info_value(&gw);
        let terminal_id = info_str(&info, "terminal_id");
        let username = info_str(&info, "username");
        let password = info_str(&info, "password");
        let sale_order_id = tx.sale_order_id.unwrap_or(0);
        let sale_reference_id = tx.sale_reference_id.unwrap_or(0);
        let inner = format!(
            "<inter:bpVerifyRequest><terminalId>{}</terminalId><userName>{}</userName><userPassword>{}</userPassword><orderId>{}</orderId><saleOrderId>{}</saleOrderId><saleReferenceId>{}</saleReferenceId></inter:bpVerifyRequest>",
            xml_escape(&terminal_id),
            xml_escape(&username),
            xml_escape(&password),
            xml_escape(tx.order_id.as_deref().unwrap_or("")),
            sale_order_id,
            sale_reference_id,
        );
        let envelope = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:inter=\"http://interfaces.core.sw.bps.com/\"><soapenv:Header/><soapenv:Body>{}</soapenv:Body></soapenv:Envelope>",
            inner
        );
        let (api, _) = mellat_bases();
        let text = match mellat_soap(&api, "bpVerifyRequest", &envelope).await {
            Ok(t) => t,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت."));
            }
        };
        let verify_value = xml_tag_value(&text, "bpVerifyRequestResult")
            .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
            .unwrap_or_default();
        if verify_value == "0" {
            mark_success(tx.id, Some(cb.ref_id.as_str())).await?;
            let details = json!({
                "refId": cb.ref_id,
                "orderId": tx.order_id.clone().unwrap_or_default(),
                "verifyResult": 0,
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        let n: i64 = verify_value.parse().unwrap_or(0);
        let mapped = mellat_error_message(n);
        let msg = if mapped.is_empty() {
            format!("خطا در تایید پرداخت: کد {}", verify_value)
        } else {
            mapped
        };
        return Ok(failure_redirect(&session, site, &msg));
    }
    mark_failed(tx.id).await?;
    let msg = if cb.res_code != "0" {
        format!("خطا در درگاه پرداخت: کد {}", cb.res_code)
    } else {
        "پرداخت توسط کاربر لغو شد یا ناموفق بود.".to_string()
    };
    Ok(failure_redirect(&session, site, &msg))
}

// ---------------------------------------------------------------------------
// Cancel routes (GET /<gateway>/cancel/membership)
// ---------------------------------------------------------------------------

async fn cancel_common(session: Session, site: Section<Site>, keyword: &str) -> laravel::Result<Response> {
    let site = &*site;
    let lang = checkout::current_lang(&session).await?;
    session.flash("warning", checkout::trans(&lang, "cancel_payment"));
    let txn_id: Option<String> = session.get("payment_txn_id");
    let gw_keyword: Option<String> = session.get("payment_gateway");
    if let (Some(txn_id), Some(gw_keyword)) = (txn_id, gw_keyword) {
        if gw_keyword == keyword {
            let ident = txn_id.clone();
            if let Some(gw) = gateway_by_keyword(keyword).await? {
                let gid = gw.id;
                db::query!(
                    "UPDATE transactions SET status = 'cancelled', payload = NULL, updated_at = NOW() WHERE transaction_id = {ident} AND gateway_id = {gid} AND status = 'pending'"
                )
                .update()
                .await?;
            }
        }
    }
    session.forget("payment_txn_id");
    session.forget("payment_gateway");
    Ok(Redirect::to(retry_url(&session, site)).into_response())
}

pub async fn zarinpal_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "zarinpal").await
}
pub async fn zibal_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "zibal").await
}
pub async fn idpay_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "idpay").await
}
pub async fn nextpay_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "nextpay").await
}
pub async fn payir_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "payir").await
}
pub async fn mellat_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "mellat").await
}
