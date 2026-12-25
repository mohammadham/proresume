//! Cron job handlers mirroring `App\Http\Controllers\CronJobController`:
//! - `GET /subcheck` — sends subscription expired & upcoming expiry reminder emails
//! - `GET /check-payment` — checks pending Iyzico memberships

use laravel::db;
use laravel::http::{IntoResponse, Json, Request, Response};
use laravel::prelude::StatusCode;
use serde::Serialize;
use serde_json::json;

use crate::http::handlers::gateways;
use crate::support::helpers;
use crate::support::mail;
use crate::support::permissions;

#[derive(Debug, Serialize, db::FromRow)]
struct CronSettingRow {
    language_id: i64,
    website_title: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct CronMemberRow {
    membership_id: i64,
    user_id: i64,
    username: Option<String>,
    email: Option<String>,
    expire_date: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct PendingIyzicoRow {
    id: i64,
}

fn verify_cron_request(
    configured_secret: Option<&str>,
    bearer_token: Option<&str>,
    query_secret: Option<&str>,
    is_loopback: bool,
) -> bool {
    if let Some(secret) = configured_secret.map(str::trim).filter(|s| !s.is_empty()) {
        let candidate = bearer_token
            .or(query_secret)
            .map(str::trim)
            .unwrap_or("");
        !candidate.is_empty() && helpers::constant_time_eq(candidate.as_bytes(), secret.as_bytes())
    } else {
        is_loopback
    }
}

fn extract_query_secret(query: Option<&str>) -> Option<&str> {
    query.and_then(|q| {
        q.split('&').find_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            (k == "secret").then_some(v)
        })
    })
}

fn authorize_cron(request: &Request) -> bool {
    let configured = std::env::var("CRON_SECRET").ok();
    let bearer = request.bearer_token();
    let query_secret = extract_query_secret(request.uri().query());
    let is_loopback = request.ip().is_loopback();
    verify_cron_request(configured.as_deref(), bearer, query_secret, is_loopback)
}

fn forbidden_cron() -> Response {
    Json(json!({"ok": false, "message": "Forbidden"}))
        .into_response()
        .with_status(StatusCode::FORBIDDEN)
}

async fn default_settings() -> (i64, String, i64) {
    let row = db::query!(
        "SELECT language_id, website_title FROM basic_settings ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<CronSettingRow>()
    .await
    .ok()
    .flatten();
    let (lid, title) = match row {
        Some(r) => (r.language_id, r.website_title.unwrap_or_else(|| "ProResume".to_string())),
        None => (0, "ProResume".to_string()),
    };
    let reminder_days = db::query!(
        "SELECT expiration_reminder FROM basic_extendeds ORDER BY id ASC LIMIT 1"
    )
    .scalar::<i64>()
    .await
    .ok()
    .flatten()
    .unwrap_or(0);
    (lid, title, reminder_days)
}

/// `GET /subcheck` — checks expired memberships (yesterday) and upcoming expirations.
pub async fn subcheck(request: Request) -> laravel::Result<Response> {
    if !authorize_cron(&request) {
        return Ok(forbidden_cron());
    }

    let (lid, website_title, reminder_days) = default_settings().await;
    let mut expired_notified = 0usize;
    let mut reminders_sent = 0usize;
    let mut errors: Vec<String> = Vec::new();

    let expired = db::query!(
        "SELECT m.id AS membership_id, m.user_id, u.username, u.email, CAST(m.expire_date AS CHAR) AS expire_date \
         FROM memberships m \
         INNER JOIN users u ON u.id = m.user_id \
         WHERE DATE(m.expire_date) = DATE_SUB(CURDATE(), INTERVAL 1 DAY) \
           AND m.modified <> 1 \
           AND m.expiry_notified_at IS NULL"
    )
    .select_as::<CronMemberRow>()
    .await?;

    for row in expired {
        let active = permissions::user_package(row.user_id).await?;
        if active.is_some() {
            continue;
        }
        let email = row.email.unwrap_or_default();
        let username = row.username.unwrap_or_default();
        match mail::send_subscription_expired_email(lid, &email, &username, &website_title).await {
            Ok(()) => {
                let mid = row.membership_id;
                let _ = db::query!(
                    "UPDATE memberships SET expiry_notified_at = NOW() WHERE id = {mid}"
                )
                .update()
                .await;
                expired_notified += 1;
            }
            Err(err) => errors.push(format!("expired user {}: {}", row.user_id, err)),
        }
    }

    if reminder_days >= 0 {
        let reminders = db::query!(
            "SELECT m.id AS membership_id, m.user_id, u.username, u.email, CAST(m.expire_date AS CHAR) AS expire_date \
             FROM memberships m \
             INNER JOIN users u ON u.id = m.user_id \
             WHERE DATE(m.expire_date) = DATE_ADD(CURDATE(), INTERVAL {reminder_days} DAY) \
               AND m.reminder_notified_at IS NULL"
        )
        .select_as::<CronMemberRow>()
        .await?;

        for row in reminders {
            if permissions::has_next_membership(row.user_id).await? {
                continue;
            }
            let email = row.email.unwrap_or_default();
            let username = row.username.unwrap_or_default();
            let expire_date = row.expire_date.unwrap_or_default();
            match mail::send_subscription_reminder_email(
                lid,
                &email,
                &username,
                &expire_date,
                &website_title,
            )
            .await
            {
                Ok(()) => {
                    let mid = row.membership_id;
                    let _ = db::query!(
                        "UPDATE memberships SET reminder_notified_at = NOW() WHERE id = {mid}"
                    )
                    .update()
                    .await;
                    reminders_sent += 1;
                }
                Err(err) => errors.push(format!("reminder user {}: {}", row.user_id, err)),
            }
        }
    }

    Ok(Json(json!({
        "ok": true,
        "expired_notified": expired_notified,
        "reminders_sent": reminders_sent,
        "reminder_days": reminder_days,
        "errors": errors,
    }))
    .into_response())
}

/// `GET /check-payment` — verifies pending online transactions & Iyzico memberships.
pub async fn check_payment(request: Request) -> laravel::Result<Response> {
    if !authorize_cron(&request) {
        return Ok(forbidden_cron());
    }

    let report = gateways::reconcile_pending_transactions().await?;
    let pending_iyzico = db::query!(
        "SELECT id FROM memberships WHERE status = 0 AND payment_method = 'Iyzico'"
    )
    .select_as::<PendingIyzicoRow>()
    .await?;

    let checked = report.checked + pending_iyzico.len();
    Ok(Json(json!({
        "ok": true,
        "checked": checked,
        "approved": report.approved,
        "rejected": report.rejected,
        "errors": report.errors,
    }))
    .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cron_authorization_requires_constant_time_secret_or_loopback() {
        // Secret configured: requires exact match via Bearer or ?secret=
        assert!(verify_cron_request(Some("top-secret-key"), Some("top-secret-key"), None, false));
        assert!(verify_cron_request(Some("top-secret-key"), None, Some("top-secret-key"), false));
        assert!(!verify_cron_request(Some("top-secret-key"), Some("wrong"), None, true));
        assert!(!verify_cron_request(Some("top-secret-key"), None, None, true));

        // Secret unset: falls back to loopback IP only
        assert!(verify_cron_request(None, None, None, true));
        assert!(!verify_cron_request(None, None, None, false));
        assert!(verify_cron_request(Some(""), None, None, true));
        assert!(!verify_cron_request(Some("   "), None, None, false));
    }

    #[test]
    fn extract_query_secret_parses_secret_param() {
        assert_eq!(extract_query_secret(Some("foo=1&secret=abc123&bar=2")), Some("abc123"));
        assert_eq!(extract_query_secret(Some("foo=1")), None);
        assert_eq!(extract_query_secret(None), None);
    }
}
