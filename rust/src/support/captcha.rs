//! Real Google reCAPTCHA v2 verification (the PHP `captcha` validation rule).

use laravel::time::ToSpan;

/// Check a `g-recaptcha-response` token with Google.
/// Returns `false` when the token is missing, the secret is empty, or the
/// verification request fails.
pub async fn verify(secret: &str, token: &str) -> bool {
    if secret.trim().is_empty() || token.trim().is_empty() {
        return false;
    }
    let response = laravel::http::client::post("https://www.google.com/recaptcha/api/siteverify")
        .accept_json()
        .timeout(15.seconds())
        .form(serde_json::json!({ "secret": secret, "response": token }))
        .await;
    match response {
        Ok(resp) if resp.successful() => resp
            .json::<serde_json::Value>()
            .ok()
            .and_then(|v| v.get("success").and_then(|s| s.as_bool()))
            .unwrap_or(false),
        _ => false,
    }
}
