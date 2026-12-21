//! Admin Panel CRUD modules (SSR, zero Node/React dependency).
//!
//! Protected by `admin_id` session auth:
//! - FAQs: `GET /admin/faqs`, `POST /admin/faqs/store`, `POST /admin/faqs/{id}/delete`
//! - Pages: `GET /admin/pages`, `POST /admin/pages/store`, `POST /admin/pages/{id}/delete`
//! - Gateways toggle: `POST /admin/gateways/{id}/toggle`
//! - Coupons store/delete: `POST /admin/coupons/store`, `POST /admin/coupons/{id}/delete`
//! - Subscribers delete: `POST /admin/subscribers/{id}/delete`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::ssr::{esc, render_panel, NavItem, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    username: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BrandRow {
    website_title: Option<String>,
    base_color: Option<String>,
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

async fn require_admin(session: &Session, site: &Site) -> Result<AdminSessionRow, Response> {
    let Some(aid) = session.get::<i64>("admin_id") else {
        return Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, username, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>()
        .await
        .ok()
        .flatten();
    match row {
        Some(a) if a.status == 1 => Ok(a),
        _ => {
            session.forget("admin_id");
            Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response())
        }
    }
}

async fn default_lang_id() -> i64 {
    db::query!("SELECT id FROM languages WHERE is_default = 1 LIMIT 1")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0)
}

async fn brand_info() -> (String, String) {
    let b = db::query!("SELECT website_title, base_color FROM basic_settings ORDER BY id ASC LIMIT 1")
        .select_one_as::<BrandRow>().await.ok().flatten();
    match b {
        Some(r) => (
            r.website_title.unwrap_or_else(|| "ProResume".to_string()),
            r.base_color.unwrap_or_else(|| "007bff".to_string()),
        ),
        None => ("ProResume".to_string(), "007bff".to_string()),
    }
}

fn nav_for(active: &str) -> Vec<NavItem<'static>> {
    vec![
        NavItem { label: "Dashboard", href: "/admin/dashboard", active: active == "dashboard" },
        NavItem { label: "Users", href: "/admin/register-user", active: active == "users" },
        NavItem { label: "Packages", href: "/admin/packages", active: active == "packages" },
        NavItem { label: "Payment Log", href: "/admin/payment-log", active: active == "payments" },
        NavItem { label: "Gateways", href: "/admin/gateways", active: active == "gateways" },
        NavItem { label: "Coupons", href: "/admin/coupons", active: active == "coupons" },
        NavItem { label: "Pages", href: "/admin/pages", active: active == "pages" },
        NavItem { label: "FAQs", href: "/admin/faqs", active: active == "faqs" },
        NavItem { label: "Languages", href: "/admin/languages", active: active == "languages" },
        NavItem { label: "Subscribers", href: "/admin/subscribers", active: active == "subscribers" },
        NavItem { label: "Logout", href: "/admin/logout", active: false },
    ]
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

// ---------- FAQs ----------

pub async fn faqs_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, question, serial_number FROM faqs ORDER BY serial_number ASC, id DESC LIMIT 200")
        .select_as::<FaqRow>().await?;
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
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No FAQs found.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add FAQ</h3>
<form method="post" action="/admin/faqs/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Question *</label><input name="question" required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Answer *</label><textarea name="answer" rows="3" required></textarea></div>
<button class="btn" type="submit">Add FAQ</button></form></div>
<div class="card"><table><thead><tr><th>#</th><th>Question</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("faqs");
    Ok(render_panel(&PanelPage {
        title: "FAQs", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn faqs_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let q = f.get("question").map(|s| s.trim()).unwrap_or("");
    let a = f.get("answer").map(|s| s.trim()).unwrap_or("");
    if q.is_empty() || a.is_empty() {
        session.flash("error", "Question and answer are required.");
        return Ok(Redirect::to("/admin/faqs").into_response());
    }
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!("INSERT INTO faqs (language_id, question, answer, serial_number, created_at, updated_at) VALUES ({lid}, {q}, {a}, {serial}, NOW(), NOW())")
        .insert().await?;
    session.flash("success", "FAQ added.");
    Ok(Redirect::to("/admin/faqs").into_response())
}

pub async fn faqs_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM faqs WHERE id = {id}").delete().await?;
    session.flash("success", "FAQ deleted.");
    Ok(Redirect::to("/admin/faqs").into_response())
}

// ---------- Pages ----------

pub async fn pages_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, title, slug, status FROM pages ORDER BY id DESC LIMIT 100")
        .select_as::<PageRow>().await?;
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
    if html.is_empty() { html.push_str("<tr><td colspan=\"6\">No pages found.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Page</h3>
<form method="post" action="/admin/pages/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Title *</label><input name="title" required></div>
</div>
<div class="field"><label>Body *</label><textarea name="body" rows="4" required></textarea></div>
<button class="btn" type="submit">Add Page</button></form></div>
<div class="card"><table><thead><tr><th>#</th><th>Name</th><th>Title</th><th>URL</th><th>Status</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("pages");
    Ok(render_panel(&PanelPage {
        title: "Pages", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn pages_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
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
    db::query!("INSERT INTO pages (language_id, name, title, slug, body, status, created_at, updated_at) VALUES ({lid}, {name}, {title}, {slug}, {body}, 1, NOW(), NOW())")
        .insert().await?;
    session.flash("success", "Page created.");
    Ok(Redirect::to("/admin/pages").into_response())
}

pub async fn pages_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM pages WHERE id = {id}").delete().await?;
    session.flash("success", "Page deleted.");
    Ok(Redirect::to("/admin/pages").into_response())
}

// ---------- Gateways / Coupons / Subscribers mutations ----------

pub async fn gateway_toggle(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("UPDATE payment_gateways SET status = IF(status = 1, 0, 1) WHERE id = {id}")
        .update().await?;
    session.flash("success", "Gateway status toggled.");
    Ok(Redirect::to("/admin/gateways").into_response())
}

pub async fn coupon_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let code = f.get("code").map(|s| s.trim()).unwrap_or("");
    let ctype = if f.get("type").map(|s| s == "percentage").unwrap_or(false) { "percentage" } else { "fixed" };
    let value: f64 = f.get("value").and_then(|s| s.parse().ok()).unwrap_or(0.0);
    if let Err(msg) = validate_coupon_input(code, value) {
        session.flash("error", msg);
        return Ok(Redirect::to("/admin/coupons").into_response());
    }
    let start_date = f.get("start_date").map(|s| s.trim()).unwrap_or("2026-01-01");
    let end_date = f.get("end_date").map(|s| s.trim()).unwrap_or("2027-12-31");
    db::query!(
        "INSERT INTO coupons (name, code, type, value, start_date, end_date, total_uses, created_at, updated_at) \
         VALUES ({name}, {code}, {ctype}, {value}, {start_date}, {end_date}, 0, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Coupon created.");
    Ok(Redirect::to("/admin/coupons").into_response())
}

pub async fn coupon_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM coupons WHERE id = {id}").delete().await?;
    session.flash("success", "Coupon deleted.");
    Ok(Redirect::to("/admin/coupons").into_response())
}

pub async fn subscriber_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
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
}
