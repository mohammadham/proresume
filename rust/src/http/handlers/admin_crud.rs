//! Admin Panel CRUD modules (SSR, zero Node/React dependency).
//!
//! Protected by `rbac::require_admin_perm`:
//! - FAQs (`"FAQ Management"`): `GET /admin/faqs`, `POST /admin/faqs/store`, `POST /admin/faqs/{id}/delete`
//! - Pages (`"Pages"`): `GET /admin/pages`, `POST /admin/pages/store`, `POST /admin/pages/{id}/delete`
//! - Gateways (`"Payment Gateways"`): `POST /admin/gateways/{id}/toggle`, `POST /admin/gateways/{id}/update`
//! - Coupons (`"Packages"`): `POST /admin/coupons/store`, `POST /admin/coupons/{id}/delete`
//! - Subscribers (`"Subscribers"`): `POST /admin/subscribers/{id}/delete`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::config::site::Site;
use crate::support::rbac;
use crate::support::ssr::{admin_nav_filtered, esc, panel_brand, render_panel, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    username: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct FaqRow {
    id: i64,
    question: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PageRow {
    id: i64,
    name: Option<String>,
    title: Option<String>,
    slug: Option<String>,
    status: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, db::FromRow)]
struct GatewayInfoRow {
    id: i64,
    information: Option<String>,
}

async fn require_admin_perm(
    session: &Session,
    permission: &str,
) -> Result<(AdminSessionRow, Option<Vec<String>>), Response> {
    let aid = rbac::require_admin_perm(session, permission).await?;
    let row = db::query!("SELECT id, username, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>()
        .await
        .ok()
        .flatten()
        .unwrap_or(AdminSessionRow {
            id: aid,
            username: Some("Admin".to_string()),
            status: 1,
        });
    let perms = rbac::admin_permissions_set(aid).await;
    Ok((row, perms))
}

async fn default_lang_id() -> i64 {
    db::query!("SELECT id FROM languages WHERE is_default = 1 LIMIT 1")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
}

fn delete_btn(action: &str, csrf: &str) -> String {
    format!(
        "<form method=\"post\" action=\"{}\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form>",
        esc(action),
        esc(csrf),
    )
}

fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn validate_coupon_input(code: &str, value: f64) -> Result<(), String> {
    if code.trim().is_empty() {
        return Err("Coupon code is required.".to_string());
    }
    if !value.is_finite() || value <= 0.0 {
        return Err("Coupon value must be positive.".to_string());
    }
    Ok(())
}

pub fn is_secret_gateway_key(key: &str) -> bool {
    let k = key.trim().to_ascii_lowercase();
    k.contains("secret")
        || k.contains("password")
        || k.contains("token")
        || k.contains("salt")
        || k == "key"
        || k.ends_with("_key")
}

pub fn mask_secret_preview(val: &str) -> String {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        "••••".to_string()
    } else {
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("••••{}", tail)
    }
}

/// Merge submitted gateway credential fields into existing `information` JSON.
/// Blank submissions preserve existing secret/stored values unless explicitly
/// toggled (`sandbox_status`, `sandbox_check`, `iyzico_mode`, `midtrans_mode`).
pub fn merge_gateway_info_json(existing_json: Option<&str>, updates: &HashMap<String, String>) -> String {
    let mut map: Map<String, Value> = existing_json
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();

    for (k, v) in updates {
        let trimmed = v.trim();
        let is_mode_flag = matches!(
            k.as_str(),
            "sandbox_status" | "sandbox_check" | "iyzico_mode" | "midtrans_mode"
        );
        if trimmed.is_empty() {
            if is_mode_flag {
                map.insert(k.clone(), Value::String("0".to_string()));
            } else if is_secret_gateway_key(k) {
                // Keep prior secret untouched when submitted blank.
                continue;
            } else if let Some(prev) = map.get(k).and_then(Value::as_str) {
                if !prev.is_empty() && k != "text" && k != "description" {
                    continue;
                }
                map.insert(k.clone(), Value::String(String::new()));
            }
        } else {
            map.insert(k.clone(), Value::String(trimmed.to_string()));
        }
    }

    Value::Object(map).to_string()
}

// ---------- FAQs ----------

pub async fn faqs_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "FAQ Management").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, question, serial_number FROM faqs ORDER BY serial_number ASC, id DESC LIMIT 200")
        .select_as::<FaqRow>()
        .await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            r.id,
            esc(&r.question.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/admin/faqs/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No FAQs found.</td></tr>");
    }
    let body = format!(
        r#"<div class="card"><h3>Add FAQ</h3>
<form method="post" action="/admin/faqs/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Question *</label><input name="question" required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Answer *</label><textarea name="answer" rows="3" required></textarea></div>
<button class="btn" type="submit">Add FAQ</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Question</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("faqs", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "FAQs",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn faqs_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "FAQ Management").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let q = f.get("question").map(|s| s.trim()).unwrap_or("");
    let a = f.get("answer").map(|s| s.trim()).unwrap_or("");
    if q.is_empty() || a.is_empty() {
        session.flash("error", "Question and answer are required.");
        return Ok(Redirect::to("/admin/faqs").into_response());
    }
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO faqs (language_id, question, answer, serial_number, created_at, updated_at) VALUES ({lid}, {q}, {a}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "FAQ added.");
    Ok(Redirect::to("/admin/faqs").into_response())
}

pub async fn faqs_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "FAQ Management").await {
        return Ok(r);
    }
    db::query!("DELETE FROM faqs WHERE id = {id}").delete().await?;
    session.flash("success", "FAQ deleted.");
    Ok(Redirect::to("/admin/faqs").into_response())
}

// ---------- Pages ----------

pub async fn pages_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Pages").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, title, slug, status FROM pages ORDER BY id DESC LIMIT 100")
        .select_as::<PageRow>()
        .await?;
    let mut html = String::new();
    for r in &rows {
        let slug = r.slug.clone().unwrap_or_default();
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td><a href=\"/p/{}\">/p/{}</a></td><td>{}</td><td>{}</td></tr>",
            r.id,
            esc(&r.name.clone().unwrap_or_default()),
            esc(&r.title.clone().unwrap_or_default()),
            esc(&slug),
            esc(&slug),
            if r.status == 1 { "<span class=\"badge badge-ok\">Active</span>" } else { "<span class=\"badge badge-warn\">Hidden</span>" },
            delete_btn(&format!("/admin/pages/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"6\">No pages found.</td></tr>");
    }
    let body = format!(
        r#"<div class="card"><h3>Add Page</h3>
<form method="post" action="/admin/pages/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Title *</label><input name="title" required></div>
</div>
<div class="field"><label>Body *</label><textarea name="body" rows="4" required></textarea></div>
<button class="btn" type="submit">Add Page</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Name</th><th>Title</th><th>URL</th><th>Status</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("pages", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Pages",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn pages_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Pages").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    let body = f.get("body").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() || title.is_empty() || body.is_empty() {
        session.flash("error", "Name, title and body are required.");
        return Ok(Redirect::to("/admin/pages").into_response());
    }
    let slug = slugify(name);
    db::query!(
        "INSERT INTO pages (language_id, name, title, slug, body, status, created_at, updated_at) VALUES ({lid}, {name}, {title}, {slug}, {body}, 1, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Page created.");
    Ok(Redirect::to("/admin/pages").into_response())
}

pub async fn pages_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Pages").await {
        return Ok(r);
    }
    db::query!("DELETE FROM pages WHERE id = {id}").delete().await?;
    session.flash("success", "Page deleted.");
    Ok(Redirect::to("/admin/pages").into_response())
}

// ---------- Gateways / Coupons / Subscribers mutations ----------

pub async fn gateway_toggle(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Payment Gateways").await {
        return Ok(r);
    }
    db::query!("UPDATE payment_gateways SET status = IF(status = 1, 0, 1) WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "Gateway status toggled.");
    Ok(Redirect::to("/admin/gateways").into_response())
}

/// `POST /admin/gateways/{id}/update`
pub async fn gateway_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Payment Gateways").await {
        return Ok(r);
    }
    let row = db::query!("SELECT id, CAST(information AS CHAR) AS information FROM payment_gateways WHERE id = {id} LIMIT 1")
        .select_one_as::<GatewayInfoRow>()
        .await?;
    let Some(gw) = row else {
        session.flash("error", "Payment gateway not found.");
        return Ok(Redirect::to("/admin/gateways").into_response());
    };
    let parsed = request.parse::<Value>().unwrap_or(Value::Null);
    let mut updates: HashMap<String, String> = HashMap::new();
    let mut new_status: Option<i64> = None;

    if let Value::Object(map) = &parsed {
        if let Some(st) = map.get("status").and_then(Value::as_str) {
            new_status = Some(if st.trim() == "1" { 1 } else { 0 });
        }
        if let Some(Value::Object(info_obj)) = map.get("info") {
            for (k, v) in info_obj {
                let s = match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => if *b { "1".to_string() } else { "0".to_string() },
                    _ => String::new(),
                };
                updates.insert(k.clone(), s);
            }
        }
        for (k, v) in map {
            if let Some(key) = k.strip_prefix("info_") {
                let s = match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => if *b { "1".to_string() } else { "0".to_string() },
                    _ => String::new(),
                };
                updates.insert(key.to_string(), s);
            }
        }
    }

    let merged_json = merge_gateway_info_json(gw.information.as_deref(), &updates);
    if let Some(st) = new_status {
        db::query!("UPDATE payment_gateways SET status = {st}, information = {merged_json} WHERE id = {id}")
            .update()
            .await?;
    } else {
        db::query!("UPDATE payment_gateways SET information = {merged_json} WHERE id = {id}")
            .update()
            .await?;
    }
    session.flash("success", "Gateway credentials updated.");
    Ok(Redirect::to("/admin/gateways").into_response())
}

pub async fn coupon_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Packages").await {
        return Ok(r);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let code = f.get("code").map(|s| s.trim()).unwrap_or("");
    let ctype = if f.get("type").map(|s| s == "percentage").unwrap_or(false) {
        "percentage"
    } else {
        "fixed"
    };
    let value: f64 = f.get("value").and_then(|s| s.parse().ok()).unwrap_or(0.0);
    if let Err(msg) = validate_coupon_input(code, value) {
        session.flash("error", msg);
        return Ok(Redirect::to("/admin/coupons").into_response());
    }
    if ctype == "percentage" && value > 100.0 {
        session.flash("error", "Percentage coupon value cannot exceed 100%.");
        return Ok(Redirect::to("/admin/coupons").into_response());
    }
    let start_date = f
        .get("start_date")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("2026-01-01");
    let end_date = f
        .get("end_date")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("2027-12-31");
    let max_limit: Option<String> = f
        .get("maximum_uses_limit")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|&n| n > 0)
        .map(|n| n.to_string());
    let coupon_name = if name.is_empty() { code } else { name };
    db::query!(
        "INSERT INTO coupons (name, code, type, value, start_date, end_date, maximum_uses_limit, total_uses, created_at, updated_at) \
         VALUES ({coupon_name}, {code}, {ctype}, {value}, {start_date}, {end_date}, {max_limit}, '0', NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Coupon created.");
    Ok(Redirect::to("/admin/coupons").into_response())
}

pub async fn coupon_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Packages").await {
        return Ok(r);
    }
    db::query!("DELETE FROM coupons WHERE id = {id}").delete().await?;
    session.flash("success", "Coupon deleted.");
    Ok(Redirect::to("/admin/coupons").into_response())
}

pub async fn subscriber_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Subscribers").await {
        return Ok(r);
    }
    db::query!("DELETE FROM subscribers WHERE id = {id}").delete().await?;
    session.flash("success", "Subscriber deleted.");
    Ok(Redirect::to("/admin/subscribers").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_coupon_rejects_empty_code_or_non_positive_value() {
        assert!(validate_coupon_input("", 10.0).is_err());
        assert!(validate_coupon_input("SAVE10", 0.0).is_err());
        assert!(validate_coupon_input("SAVE10", -5.0).is_err());
        assert!(validate_coupon_input("SAVE10", 15.0).is_ok());
    }

    #[test]
    fn gateway_info_merge_preserves_blank_secrets_and_masks_previews() {
        assert_eq!(mask_secret_preview("sk_test_123456"), "••••3456");
        assert_eq!(mask_secret_preview("abc"), "••••");
        assert!(is_secret_gateway_key("secret_key"));
        assert!(is_secret_gateway_key("api_key"));
        assert!(!is_secret_gateway_key("merchant_id"));

        let existing = r#"{"key":"pk_123","secret":"sk_live_secret","sandbox_check":"1"}"#;
        let mut updates = HashMap::new();
        updates.insert("key".to_string(), "pk_new".to_string());
        updates.insert("secret".to_string(), "".to_string());
        updates.insert("sandbox_check".to_string(), "".to_string());
        let merged = merge_gateway_info_json(Some(existing), &updates);
        let parsed: Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(parsed["key"], "pk_new");
        assert_eq!(parsed["secret"], "sk_live_secret");
        assert_eq!(parsed["sandbox_check"], "0");
    }
}
