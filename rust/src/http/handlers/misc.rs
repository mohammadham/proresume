//! Public utility endpoints that exist in the PHP routes/web.php but are not
//! part of the SPA JSON API: web push subscriptions, email verification links
//! and the Enamad trust-seal endpoints.

use laravel::config::Section;
use laravel::db;
use laravel::prelude::*;
use laravel::http::client;
use laravel::time::ToSpan;
use serde_json::{json, Map, Value};

use crate::config::site::Site;
use crate::http::handlers::front_api;
use crate::support::captcha;
use crate::support::helpers;
use crate::support::rbac;

fn push_error(errors: &mut Map<String, Value>, field: &str, message: impl Into<String>) {
    let entry = errors
        .entry(field.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Value::Array(list) = entry {
        list.push(Value::String(message.into()));
    }
}

// ---------------------------------------------------------------------------
// Web push subscription (Front\PushController@store)
// ---------------------------------------------------------------------------

#[laravel::input]
pub struct PushInput {
    pub endpoint: Option<String>,
    pub keys: Option<Value>,
}

pub async fn push_store(request: Request) -> laravel::Result<Response> {
    let input = request.parse::<PushInput>()?;
    let endpoint = input.endpoint.clone().unwrap_or_default().trim().to_string();
    let key_field = |name: &str| -> String {
        input
            .keys
            .as_ref()
            .and_then(|k| k.get(name))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let auth = key_field("auth");
    let p256dh = key_field("p256dh");

    let mut errors = Map::new();
    if endpoint.is_empty() {
        push_error(&mut errors, "endpoint", "The endpoint field is required.");
    }
    if auth.is_empty() {
        push_error(&mut errors, "keys.auth", "The keys.auth field is required.");
    }
    if p256dh.is_empty() {
        push_error(&mut errors, "keys.p256dh", "The keys.p256dh field is required.");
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

    let guest_id: Option<i64> = db::query!("SELECT id FROM guests WHERE endpoint = {endpoint} LIMIT 1")
        .scalar::<i64>()
        .await?;
    let guest_id = match guest_id {
        Some(id) => id,
        None => {
            db::query!("INSERT INTO guests (endpoint, created_at, updated_at) VALUES ({endpoint}, NOW(), NOW())")
                .insert_returning_id()
                .await?
                .or_abort(500)?
        }
    };

    let morph = "App\\Models\\Guest";
    let existing: Option<i64> = db::query!(
        "SELECT id FROM push_subscriptions WHERE subscribable_type = {morph} AND subscribable_id = {guest_id} AND endpoint = {endpoint} LIMIT 1"
    )
    .scalar::<i64>()
    .await?;
    match existing {
        Some(pid) => {
            db::query!(
                "UPDATE push_subscriptions SET public_key = {p256dh}, auth_token = {auth}, updated_at = NOW() WHERE id = {pid}"
            )
            .update()
            .await?;
        }
        None => {
            db::query!(
                "INSERT INTO push_subscriptions (subscribable_type, subscribable_id, endpoint, public_key, auth_token, created_at, updated_at) VALUES ({morph}, {guest_id}, {endpoint}, {p256dh}, {auth}, NOW(), NOW())"
            )
            .insert()
            .await?;
        }
    }
    Ok(Json(json!({ "success": true })).into_response())
}

// ---------------------------------------------------------------------------
// Legacy Blade contact form (FrontendController@adminContactMessage)
// ---------------------------------------------------------------------------

/// The SPA calls `/api/front/contact-message` (JSON). The legacy web route
/// answers with a redirect back and a flash message, like PHP.
pub async fn contact_web(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let referer = request
        .header("referer")
        .map(|s| s.to_string())
        .filter(|r| r.starts_with(&format!("{}/", site.base_url().trim_end_matches('/'))));
    let response = front_api::contact_message(session, request).await?;
    if response.status() == StatusCode::OK {
        let target = referer.unwrap_or_else(|| format!("{}/", site.base_url()));
        return Ok(Redirect::to(target).into_response());
    }
    Ok(response)
}

// ---------------------------------------------------------------------------
// Email verification link (User\Auth\RegisterController@token)
// ---------------------------------------------------------------------------

fn is_valid_verification_token(token: &str) -> bool {
    let t = token.trim();
    !t.is_empty() && t.len() <= 255 && !t.chars().any(|c| c.is_whitespace() || c.is_ascii_control())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum VerifyOutcome {
    VerifiedRedirectLogin,
    InvalidOrExpiredRedirectLogin,
}

fn evaluate_verification_update(token: &str, affected_rows: u64) -> VerifyOutcome {
    if is_valid_verification_token(token) && affected_rows == 1 {
        VerifyOutcome::VerifiedRedirectLogin
    } else {
        VerifyOutcome::InvalidOrExpiredRedirectLogin
    }
}

async fn verify_with_mode(_mode: &str, token: &str, session: Session, site: &Site) -> laravel::Result<Response> {
    let tok = token.trim().to_string();
    let affected = if is_valid_verification_token(&tok) {
        db::query!(
            "UPDATE users \
             SET email_verified = 1, verification_link = NULL, verification_expires_at = NULL, updated_at = NOW() \
             WHERE verification_link = {tok} \
               AND email_verified = 0 \
               AND (verification_expires_at IS NULL OR verification_expires_at > NOW())"
        )
        .update()
        .await?
    } else {
        0
    };

    match evaluate_verification_update(&tok, affected) {
        VerifyOutcome::VerifiedRedirectLogin => {
            session.flash("success", "Email Verified Successfully");
        }
        VerifyOutcome::InvalidOrExpiredRedirectLogin => {
            session.flash("error", "Invalid or expired verification link.");
        }
    }
    Ok(Redirect::to(format!("{}/login", site.base_url())).into_response())
}

pub async fn verify_email(
    Params((mode, token)): Params<(String, String)>,
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    verify_with_mode(&mode, &token, session, &site).await
}

pub async fn verify_email_legacy(
    Params(token): Params<String>,
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    verify_with_mode("login", &token, session, &site).await
}

// ---------------------------------------------------------------------------
// Enamad trust seal (EnamadController)
// ---------------------------------------------------------------------------

#[derive(Debug, db::FromRow)]
struct EnamadRow {
    id: i64,
    enamad_status: Option<i64>,
    enamad_code: Option<String>,
    enamad_site_id: Option<String>,
    enamad_secret_key: Option<String>,
    enamad_expire_date: Option<String>,
    enamad_logo_type: Option<String>,
    not_expired: Option<i64>,
}

async fn enamad_row() -> laravel::Result<Option<EnamadRow>> {
    db::query!(
        "SELECT id, enamad_status, CAST(enamad_code AS CHAR) AS enamad_code, CAST(enamad_site_id AS CHAR) AS enamad_site_id, CAST(enamad_secret_key AS CHAR) AS enamad_secret_key, CAST(enamad_expire_date AS CHAR) AS enamad_expire_date, CAST(enamad_logo_type AS CHAR) AS enamad_logo_type, CASE WHEN enamad_expire_date IS NULL OR enamad_expire_date > CURDATE() THEN 1 ELSE 0 END AS not_expired FROM basic_settings ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<EnamadRow>()
    .await
}

fn non_empty(value: Option<&String>) -> Option<&str> {
    value.map(|s| s.trim()).filter(|s| !s.is_empty())
}

pub async fn enamad_status() -> laravel::Result<Response> {
    let row = enamad_row().await?;
    let status = row.as_ref().and_then(|r| r.enamad_status).unwrap_or(0);
    let site_id = row
        .as_ref()
        .and_then(|r| r.enamad_site_id.clone())
        .unwrap_or_default();
    let code = row
        .as_ref()
        .and_then(|r| r.enamad_code.clone())
        .unwrap_or_default();
    let expire = row.as_ref().and_then(|r| r.enamad_expire_date.clone());
    let logo_type = row
        .as_ref()
        .and_then(|r| r.enamad_logo_type.clone())
        .unwrap_or_else(|| "auto".to_string());
    let not_expired = row.as_ref().and_then(|r| r.not_expired).unwrap_or(0) == 1;
    let is_valid = status != 0 && !site_id.trim().is_empty() && not_expired;
    Ok(Json(json!({
        "enamad_status": status,
        "enamad_code": code,
        "enamad_site_id": site_id,
        "enamad_expire_date": expire,
        "enamad_logo_type": logo_type,
        "is_valid": is_valid,
    }))
    .into_response())
}

pub async fn enamad_logo() -> laravel::Result<Response> {
    let row = enamad_row().await?;
    let Some(site_id) = row.as_ref().and_then(|r| non_empty(r.enamad_site_id.as_ref())) else {
        return Ok(Json(json!({"error": "Site ID not configured"}))
            .into_response()
            .with_status(StatusCode::BAD_REQUEST));
    };
    let logo_type = row
        .as_ref()
        .and_then(|r| non_empty(r.enamad_logo_type.as_ref()))
        .unwrap_or("auto");
    let logo_url = format!(
        "https://trustseal.enamad.ir/logo.aspx?id={}&type={}",
        site_id, logo_type
    );
    Ok(Json(json!({
        "logo_url": logo_url,
        "site_id": site_id,
        "type": logo_type,
    }))
    .into_response())
}

async fn require_active_admin_id(session: &Session) -> Option<i64> {
    let aid = session.get::<i64>("admin_id")?;
    let status = db::query!("SELECT status FROM admins WHERE id = {aid} LIMIT 1")
        .scalar::<i64>()
        .await
        .ok()
        .flatten();
    if status == Some(1) {
        Some(aid)
    } else {
        session.forget("admin_id");
        None
    }
}

pub async fn enamad_verify(
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let fail = |status: StatusCode, message: String| -> Response {
        Json(json!({"success": false, "message": message}))
            .into_response()
            .with_status(status)
    };
    let Some(aid) = require_active_admin_id(&session).await else {
        return Ok(fail(StatusCode::FORBIDDEN, "Unauthorized".to_string()));
    };
    if !rbac::admin_has_permission(aid, "Settings").await {
        return Ok(fail(
            StatusCode::FORBIDDEN,
            "Forbidden: missing Settings permission".to_string(),
        ));
    }
    let row = enamad_row().await?;
    let Some(bs) = row else {
        return Ok(fail(
            StatusCode::BAD_REQUEST,
            "اطلاعات ایناماد تنظیم نشده است.".to_string(),
        ));
    };
    let (Some(site_id), Some(secret)) = (
        non_empty(bs.enamad_site_id.as_ref()).map(|s| s.to_string()),
        non_empty(bs.enamad_secret_key.as_ref()).map(|s| s.to_string()),
    ) else {
        return Ok(fail(
            StatusCode::BAD_REQUEST,
            "اطلاعات ایناماد تنظیم نشده است.".to_string(),
        ));
    };
    let domain = site.safe_host();

    let base = std::env::var("ENAMAD_API_URL").unwrap_or_else(|_| "https://api.enamad.ir/v1".to_string());
    let verify_url = format!("{}/verify", base.trim_end_matches('/'));
    let response = client::post(&verify_url)
        .accept_json()
        .timeout(30.seconds())
        .json(json!({
            "site_id": site_id,
            "secret_key": secret,
            "domain": domain,
        }))
        .await;
    let response = match response {
        Ok(r) => r,
        Err(e) => {
            return Ok(fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("خطا در ارتباط با سرور ایناماد: {}", e),
            ));
        }
    };

    if response.successful() {
        let payload: Value = response.json().unwrap_or(Value::Null);
        if !payload.is_object() || payload.get("status").is_none() {
            return Ok(fail(
                StatusCode::BAD_GATEWAY,
                "پاسخ سرور ایناماد نامعتبر بود و وضعیت ذخیره‌شده تغییر نکرد.".to_string(),
            ));
        }
        let status = payload
            .get("status")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let expire = payload
            .get("expire_date")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string());
        let is_valid = status == "active" || status == "verified";
        let bs_id = bs.id;
        let db_status: i64 = if is_valid { 1 } else { 0 };
        match &expire {
            Some(exp) => {
                db::query!(
                    "UPDATE basic_settings SET enamad_status = {db_status}, enamad_expire_date = {exp} WHERE id = {bs_id}"
                )
                .update()
                .await?;
            }
            None => {
                db::query!(
                    "UPDATE basic_settings SET enamad_status = {db_status} WHERE id = {bs_id}"
                )
                .update()
                .await?;
            }
        }
        return Ok(Json(json!({
            "success": true,
            "message": "تایید اعتبار ایناماد با موفقیت انجام شد.",
            "data": {
                "status": status,
                "expire_date": expire,
                "is_valid": is_valid,
            }
        }))
        .into_response());
    }

    let payload: Value = response.json().unwrap_or(Value::Null);
    let message = payload
        .get("message")
        .and_then(|m| m.as_str())
        .unwrap_or("خطا در ارتباط با سرور ایناماد")
        .to_string();
    Ok(fail(StatusCode::BAD_REQUEST, message))
}

// ---------------------------------------------------------------------------
// reCAPTCHA helper shared with the login and contact handlers
// ---------------------------------------------------------------------------

pub async fn recaptcha_secret(language_id: i64) -> laravel::Result<String> {
    let secret: Option<String> = db::query!(
        "SELECT CAST(google_recaptcha_secret_key AS CHAR) AS secret FROM basic_settings WHERE language_id = {language_id} LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    Ok(secret.unwrap_or_default())
}

pub async fn recaptcha_ok(language_id: i64, token: &str) -> laravel::Result<bool> {
    let secret = recaptcha_secret(language_id).await?;
    Ok(captcha::verify(&secret, token).await)
}

/// `GET /sw.js` — lightweight Service Worker stub so `enable-push.js` registers cleanly without 404s.
pub async fn service_worker_js() -> Response {
    (
        [
            (laravel::axum::http::header::CONTENT_TYPE, "application/javascript; charset=utf-8"),
            (laravel::axum::http::header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        "self.addEventListener('fetch', function(){});",
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_with_mode_single_use_and_token_validation() {
        // First use updates 1 row -> verified, redirects to /login
        assert_eq!(
            evaluate_verification_update("abc123tokenxyz", 1),
            VerifyOutcome::VerifiedRedirectLogin
        );
        // Second use of same token finds verification_link = NULL (0 rows updated) -> rejected
        assert_eq!(
            evaluate_verification_update("abc123tokenxyz", 0),
            VerifyOutcome::InvalidOrExpiredRedirectLogin
        );
        // Empty or whitespace-containing token -> rejected even before query
        assert_eq!(
            evaluate_verification_update("", 1),
            VerifyOutcome::InvalidOrExpiredRedirectLogin
        );
        assert_eq!(
            evaluate_verification_update("bad token", 1),
            VerifyOutcome::InvalidOrExpiredRedirectLogin
        );
    }

    #[test]
    fn enamad_domain_uses_site_safe_host_not_untrusted_headers() {
        let s = Site {
            url: "https://proresume.ir:8443/app".to_string(),
            website_host: "proresume.ir:8010".to_string(),
            vapid_public_key: String::new(),
        };
        assert_eq!(s.safe_host(), "proresume.ir");

        let fallback = Site {
            url: "https://panel.example.ir/".to_string(),
            website_host: "   ".to_string(),
            vapid_public_key: String::new(),
        };
        assert_eq!(fallback.safe_host(), "panel.example.ir");
    }
}
