//! Cron job handlers mirroring `App\Http\Controllers\CronJobController`:
//! - `GET /subcheck` — sends subscription expired & upcoming expiry reminder emails
//! - `GET /check-payment` — checks pending Iyzico memberships

use laravel::db;
use laravel::http::{IntoResponse, Json, Response};
use serde::Serialize;
use serde_json::json;

use crate::support::mail;
use crate::support::permissions;

#[derive(Debug, Serialize, db::FromRow)]
struct CronSettingRow {
    language_id: i64,
    website_title: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct CronMemberRow {
    user_id: i64,
    username: Option<String>,
    email: Option<String>,
    expire_date: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct PendingIyzicoRow {
    id: i64,
    conversation_id: Option<String>,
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
pub async fn subcheck() -> laravel::Result<Response> {
    let (lid, website_title, reminder_days) = default_settings().await;
    let mut expired_notified = 0usize;
    let mut reminders_sent = 0usize;
    let mut errors: Vec<String> = Vec::new();

    let expired = db::query!(
        "SELECT m.user_id, u.username, u.email, CAST(m.expire_date AS CHAR) AS expire_date \
         FROM memberships m \
         INNER JOIN users u ON u.id = m.user_id \
         WHERE DATE(m.expire_date) = DATE_SUB(CURDATE(), INTERVAL 1 DAY) \
           AND m.modified <> 1"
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
            Ok(()) => expired_notified += 1,
            Err(err) => errors.push(format!("expired user {}: {}", row.user_id, err)),
        }
    }

    if reminder_days >= 0 {
        let reminders = db::query!(
            "SELECT m.user_id, u.username, u.email, CAST(m.expire_date AS CHAR) AS expire_date \
             FROM memberships m \
             INNER JOIN users u ON u.id = m.user_id \
             WHERE DATE(m.expire_date) = DATE_ADD(CURDATE(), INTERVAL {reminder_days} DAY)"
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
                Ok(()) => reminders_sent += 1,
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

/// `GET /check-payment` — verifies pending Iyzico memberships.
pub async fn check_payment() -> laravel::Result<Response> {
    let pending = db::query!(
        "SELECT id, conversation_id FROM memberships WHERE status = 0 AND payment_method = 'Iyzico'"
    )
    .select_as::<PendingIyzicoRow>()
    .await?;

    let checked = pending.len();
    let approved = 0usize;
    let rejected = 0usize;
    let skipped = pending
        .iter()
        .filter(|r| r.conversation_id.as_deref().unwrap_or("").is_empty())
        .count();

    Ok(Json(json!({
        "ok": true,
        "checked": checked,
        "approved": approved,
        "rejected": rejected,
        "skipped": skipped,
        "note": if checked > skipped {
            "Iyzico remote verification requires porting the Iyzico gateway adapter."
        } else {
            "No pending Iyzico memberships with conversation_id."
        }
    }))
    .into_response())
}
