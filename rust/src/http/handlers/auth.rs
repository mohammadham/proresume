//! Web authentication handlers complementary to `checkout::login`:
//! user logout (`GET /user/logout`) and password reset (`POST /password/email`,
//! `POST /password/reset`) compatible with Laravel's `password_resets` table.

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Json, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::config::site::Site;
use crate::support::helpers;
use crate::support::i18n::trans;
use crate::support::mail;

const RESET_TOKEN_TTL_MINUTES: i64 = 60;

#[derive(Debug, Serialize, db::FromRow)]
struct LangRow {
    id: i64,
    code: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct ResetUserRow {
    id: i64,
    email: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct ResetTokenRow {
    token: String,
    age_minutes: Option<i64>,
}

async fn current_lang(session: &Session) -> (i64, String) {
    let row = if let Some(code) = session.get::<String>("lang") {
        db::query!("SELECT id, code FROM languages WHERE code = {code} LIMIT 1")
            .select_one_as::<LangRow>()
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    let row = match row {
        Some(r) => Some(r),
        None => db::query!("SELECT id, code FROM languages WHERE is_default = 1 LIMIT 1")
            .select_one_as::<LangRow>()
            .await
            .ok()
            .flatten(),
    };
    match row {
        Some(r) => (r.id, r.code.unwrap_or_else(|| "en".to_string())),
        None => (0, "en".to_string()),
    }
}

async fn website_title(lid: i64) -> String {
    db::query!("SELECT website_title FROM basic_settings WHERE language_id = {lid} LIMIT 1")
        .scalar::<String>()
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "ProResume".to_string())
}

fn form_value(fields: &HashMap<String, String>, key: &str) -> String {
    fields.get(key).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn validation_422(errors: Map<String, Value>) -> Response {
    let message = helpers::validation_summary(&errors);
    Json(json!({ "message": message, "errors": errors }))
        .into_response()
        .with_status(StatusCode::UNPROCESSABLE_ENTITY)
}

pub fn validate_reset_email(email: &str) -> Result<(), Map<String, Value>> {
    let mut errors = Map::new();
    if email.is_empty() {
        errors.insert("email".into(), json!(["The email field is required."]));
    } else if !helpers::is_valid_email(email) {
        errors.insert(
            "email".into(),
            json!(["The email must be a valid email address."]),
        );
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn validate_reset_password_input(
    token: &str,
    email: &str,
    password: &str,
    confirmation: &str,
) -> Result<(), Map<String, Value>> {
    let mut errors = Map::new();
    if token.is_empty() {
        errors.insert("token".into(), json!(["The token field is required."]));
    }
    if email.is_empty() {
        errors.insert("email".into(), json!(["The email field is required."]));
    } else if !helpers::is_valid_email(email) {
        errors.insert(
            "email".into(),
            json!(["The email must be a valid email address."]),
        );
    }
    if password.is_empty() {
        errors.insert("password".into(), json!(["The password field is required."]));
    } else {
        if password.len() < 6 {
            errors.insert(
                "password".into(),
                json!(["The password must be at least 6 characters."]),
            );
        } else if password != confirmation {
            errors.insert(
                "password".into(),
                json!(["The password confirmation does not match."]),
            );
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// `GET /user/logout` — mirror of `User\Auth\LoginController@logout`.
pub async fn logout(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    session.forget("user_id");
    session.forget("link");
    session.regenerate()?;
    let target = format!("{}/login", site.base_url());
    Ok(Redirect::to(&target).into_response())
}

/// `POST /password/email` — mirror of `User\Auth\ForgotPasswordController@sendResetLinkEmail`.
pub async fn send_reset_link(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let fields = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let email = form_value(&fields, "email");
    if let Err(errors) = validate_reset_email(&email) {
        return Ok(validation_422(errors));
    }

    let (lid, lang) = current_lang(&session).await;
    let user = db::query!("SELECT id, email FROM users WHERE email = {email} LIMIT 1")
        .select_one_as::<ResetUserRow>()
        .await?;
    let Some(_user) = user else {
        let mut errors = Map::new();
        errors.insert(
            "email".into(),
            json!([trans(&lang, "We can't find a user with that email address.")]),
        );
        return Ok(validation_422(errors));
    };

    let plain_token = laravel::str::random(60);
    let token_hash = laravel::hash::make(&plain_token).await?;
    db::query!("DELETE FROM password_resets WHERE email = {email}")
        .delete()
        .await?;
    db::query!(
        "INSERT INTO password_resets (email, token, created_at) VALUES ({email}, {token_hash}, NOW())"
    )
    .insert()
    .await?;

    let encoded_email = helpers::urlencode(&email);
    let reset_url = format!(
        "{}/password/reset/{}/email/{}",
        site.base_url(),
        plain_token,
        encoded_email
    );
    let title = website_title(lid).await;
    if let Err(err) = mail::send_password_reset_email(lid, &email, &reset_url, &title).await {
        tracing::warn!(error = %err, email = %email, "password reset email failed");
        let mut errors = Map::new();
        errors.insert(
            "email".into(),
            json!(["Could not send password reset email. Please try again later."]),
        );
        return Ok(validation_422(errors));
    }

    let msg = trans(&lang, "We have emailed your password reset link!");
    session.flash("success", msg.clone());
    Ok(Json(json!({ "ok": true, "message": msg })).into_response())
}

/// `POST /password/reset` — mirror of `User\Auth\ResetPasswordController@reset`.
pub async fn reset_password(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let fields = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let token = form_value(&fields, "token");
    let email = form_value(&fields, "email");
    let password = fields.get("password").cloned().unwrap_or_default();
    let confirmation = fields
        .get("password_confirmation")
        .cloned()
        .unwrap_or_default();
    if let Err(errors) = validate_reset_password_input(&token, &email, &password, &confirmation) {
        return Ok(validation_422(errors));
    }

    let (_lid, lang) = current_lang(&session).await;
    let row = db::query!(
        "SELECT token, TIMESTAMPDIFF(MINUTE, created_at, NOW()) AS age_minutes FROM password_resets WHERE email = {email} LIMIT 1"
    )
    .select_one_as::<ResetTokenRow>()
    .await?;
    let Some(row) = row else {
        let mut errors = Map::new();
        errors.insert(
            "email".into(),
            json!([trans(&lang, "This password reset token is invalid.")]),
        );
        return Ok(validation_422(errors));
    };

    if row.age_minutes.unwrap_or(i64::MAX) > RESET_TOKEN_TTL_MINUTES {
        db::query!("DELETE FROM password_resets WHERE email = {email}")
            .delete()
            .await?;
        let mut errors = Map::new();
        errors.insert(
            "token".into(),
            json!([trans(&lang, "This password reset token has expired.")]),
        );
        return Ok(validation_422(errors));
    }

    if !laravel::hash::check(&token, &row.token).await {
        let mut errors = Map::new();
        errors.insert(
            "token".into(),
            json!([trans(&lang, "This password reset token is invalid.")]),
        );
        return Ok(validation_422(errors));
    }

    let new_hash = laravel::hash::make(&password).await?;
    db::query!(
        "UPDATE users SET password = {new_hash}, login_attempts = 0, login_attempt_time = NULL, status = 1, updated_at = NOW() WHERE email = {email}"
    )
    .update()
    .await?;
    db::query!("DELETE FROM password_resets WHERE email = {email}")
        .delete()
        .await?;

    let msg = trans(&lang, "Your password has been reset!");
    session.flash("success", msg.clone());
    Ok(Json(json!({
        "ok": true,
        "message": msg,
        "redirect": format!("{}/login", site.base_url()),
    }))
    .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_reset_email_rejects_empty_and_invalid() {
        assert!(validate_reset_email("").is_err());
        assert!(validate_reset_email("not-an-email").is_err());
        assert!(validate_reset_email("user@example.com").is_ok());
    }

    #[test]
    fn validate_reset_password_checks_all_rules() {
        assert!(validate_reset_password_input("", "a@b.com", "secret1", "secret1").is_err());
        assert!(validate_reset_password_input("tok", "bad", "secret1", "secret1").is_err());
        assert!(validate_reset_password_input("tok", "a@b.com", "12345", "12345").is_err());
        assert!(validate_reset_password_input("tok", "a@b.com", "secret1", "secret2").is_err());
        assert!(validate_reset_password_input("tok", "a@b.com", "secret1", "secret1").is_ok());
    }
}
