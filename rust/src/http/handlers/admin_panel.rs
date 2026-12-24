//! Admin Panel Core (SSR, zero Node/React dependency).
//!
//! Protected by `admin_id` session auth against the `admins` table.
//! Covers login/logout, dashboard KPIs, users, packages, payment logs,
//! gateways, coupons, languages, and subscribers.

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::ssr::{admin_nav, esc, html_response, panel_brand, render_panel, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminRow {
    id: i64,
    username: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    password: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminUserRow {
    id: i64,
    username: Option<String>,
    email: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    status: i64,
    email_verified: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminPkgRow {
    id: i64,
    title: Option<String>,
    price: f64,
    term: Option<String>,
    status: Option<String>,
    featured: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminMembRow {
    id: i64,
    username: Option<String>,
    package_title: Option<String>,
    price: f64,
    currency: Option<String>,
    payment_method: Option<String>,
    transaction_id: Option<String>,
    status: i64,
    expire_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminGatewayRow {
    id: i64,
    name: Option<String>,
    keyword: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminCouponRow {
    id: i64,
    name: Option<String>,
    code: Option<String>,
    coupon_type: Option<String>,
    value: f64,
    total_uses: i64,
    maximum_uses_limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminLangRow {
    id: i64,
    name: Option<String>,
    code: Option<String>,
    rtl: i64,
    is_default: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSubRow {
    id: i64,
    email: Option<String>,
}

async fn require_admin(session: &Session, site: &Site) -> Result<AdminRow, Response> {
    let Some(aid) = session.get::<i64>("admin_id") else {
        return Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    };
    let row = db::query!(
        "SELECT id, username, first_name, last_name, password, status FROM admins WHERE id = {aid} LIMIT 1"
    )
    .select_one_as::<AdminRow>()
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

fn admin_display_name(a: &AdminRow) -> String {
    let full = format!(
        "{} {}",
        a.first_name.as_deref().unwrap_or(""),
        a.last_name.as_deref().unwrap_or("")
    )
    .trim()
    .to_string();
    if full.is_empty() {
        a.username.clone().unwrap_or_else(|| "Admin".to_string())
    } else {
        full
    }
}

pub fn validate_admin_login(username: &str, password: &str) -> Result<(), String> {
    if username.trim().is_empty() || password.is_empty() {
        return Err("Username and password are required.".to_string());
    }
    Ok(())
}

/// `GET /admin` and `GET /admin/login`
pub async fn login_form(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    if session.get::<i64>("admin_id").is_some() {
        return Ok(Redirect::to(&format!("{}/admin/dashboard", site.base_url())).into_response());
    }
    let (brand, color, _rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let err = session.get::<String>("error").unwrap_or_default();
    let err_html = if err.is_empty() {
        String::new()
    } else {
        format!("<div style=\"background:#fee2e2;color:#991b1b;padding:10px;border-radius:8px;margin-bottom:14px\">{}</div>", esc(&err))
    };
    let color_css = if color.starts_with('#') { esc(&color) } else { format!("#{}", esc(&color)) };
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Admin Login — {brand}</title>
<style>
body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#0f172a;font-family:system-ui,sans-serif}}
.box{{background:#fff;padding:32px;border-radius:12px;width:min(400px,92vw);box-shadow:0 20px 50px rgba(0,0,0,.35)}}
h1{{margin:0 0 6px;font-size:22px;color:#0f172a}}p{{margin:0 0 20px;color:#64748b;font-size:14px}}
label{{display:block;font-size:13px;font-weight:600;margin-bottom:5px;color:#334155}}
input{{width:100%;padding:10px 12px;border:1px solid #cbd5e1;border-radius:8px;margin-bottom:14px;box-sizing:border-box;font:inherit}}
button{{width:100%;padding:11px;border:0;border-radius:8px;background:{color_css};color:#fff;font-weight:700;cursor:pointer;font-size:15px}}
</style></head><body><div class="box">
<h1>{brand} Admin</h1><p>Sign in to manage the SaaS platform</p>{err_html}
<form method="post" action="/admin/login">
<input type="hidden" name="_token" value="{csrf}">
<label>Username</label><input name="username" required autofocus>
<label>Password</label><input type="password" name="password" required>
<button type="submit">Sign In</button>
</form></div></body></html>"#,
        brand = esc(&brand),
        csrf = esc(&csrf),
    );
    Ok(html_response(html))
}

/// `POST /admin/login`
pub async fn login_submit(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let fields = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let username = fields.get("username").map(|s| s.trim()).unwrap_or("");
    let password = fields.get("password").cloned().unwrap_or_default();
    if let Err(msg) = validate_admin_login(username, &password) {
        session.flash("error", msg);
        return Ok(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    }

    let admin = db::query!(
        "SELECT id, username, first_name, last_name, password, status FROM admins WHERE username = {username} LIMIT 1"
    )
    .select_one_as::<AdminRow>()
    .await?;
    let Some(admin) = admin else {
        session.flash("error", "Invalid username or password.");
        return Ok(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    };
    if admin.status != 1 {
        session.flash("error", "This admin account is disabled.");
        return Ok(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    }
    let valid = match admin.password.as_deref() {
        Some(hash) => laravel::hash::check(&password, hash).await,
        None => false,
    };
    if !valid {
        session.flash("error", "Invalid username or password.");
        return Ok(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    }
    session.regenerate()?;
    session.put("admin_id", admin.id);
    Ok(Redirect::to(&format!("{}/admin/dashboard", site.base_url())).into_response())
}

/// `GET /admin/logout`
pub async fn logout(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    session.forget("admin_id");
    session.regenerate()?;
    Ok(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response())
}

/// `GET /admin/dashboard`
pub async fn dashboard(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let users = db::query!("SELECT COUNT(*) FROM users").scalar::<i64>().await?.unwrap_or(0);
    let pkgs = db::query!("SELECT COUNT(*) FROM packages").scalar::<i64>().await?.unwrap_or(0);
    let active_memb = db::query!("SELECT COUNT(*) FROM memberships WHERE status = 1 AND expire_date >= CURDATE()")
        .scalar::<i64>().await?.unwrap_or(0);
    let blogs = db::query!("SELECT COUNT(*) FROM blogs").scalar::<i64>().await?.unwrap_or(0);
    let faqs = db::query!("SELECT COUNT(*) FROM faqs").scalar::<i64>().await?.unwrap_or(0);
    let pages = db::query!("SELECT COUNT(*) FROM pages").scalar::<i64>().await?.unwrap_or(0);
    let subs = db::query!("SELECT COUNT(*) FROM subscribers").scalar::<i64>().await?.unwrap_or(0);
    let gateways = db::query!("SELECT COUNT(*) FROM payment_gateways").scalar::<i64>().await?.unwrap_or(0);

    let recent = db::query!(
        "SELECT m.id, u.username, p.title AS package_title, CAST(m.price AS DOUBLE) AS price, \
                m.currency, m.payment_method, m.transaction_id, m.status, \
                CAST(m.expire_date AS CHAR) AS expire_date \
         FROM memberships m \
         LEFT JOIN users u ON u.id = m.user_id \
         LEFT JOIN packages p ON p.id = m.package_id \
         ORDER BY m.id DESC LIMIT 10"
    )
    .select_as::<AdminMembRow>()
    .await?;

    let mut rows_html = String::new();
    for m in &recent {
        let badge = match m.status {
            1 => "<span class=\"badge badge-ok\">Success</span>",
            0 => "<span class=\"badge badge-warn\">Pending</span>",
            _ => "<span class=\"badge badge-err\">Rejected</span>",
        };
        rows_html.push_str(&format!(
            "<tr><td>{}</td><td>@{}</td><td>{}</td><td>{:.2} {}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            m.id,
            esc(&m.username.clone().unwrap_or_default()),
            esc(&m.package_title.clone().unwrap_or_default()),
            m.price,
            esc(&m.currency.clone().unwrap_or_default()),
            esc(&m.payment_method.clone().unwrap_or_default()),
            badge,
            esc(&m.expire_date.clone().unwrap_or_default()),
        ));
    }

    let body = format!(
        r#"<div class="grid">
  <div class="card"><div class="stat-label">Registered Users</div><div class="stat-val">{users}</div></div>
  <div class="card"><div class="stat-label">Packages</div><div class="stat-val">{pkgs}</div></div>
  <div class="card"><div class="stat-label">Active Memberships</div><div class="stat-val">{active_memb}</div></div>
  <div class="card"><div class="stat-label">Online Gateways</div><div class="stat-val">{gateways}</div></div>
  <div class="card"><div class="stat-label">Blog Posts</div><div class="stat-val">{blogs}</div></div>
  <div class="card"><div class="stat-label">Pages</div><div class="stat-val">{pages}</div></div>
  <div class="card"><div class="stat-label">FAQs</div><div class="stat-val">{faqs}</div></div>
  <div class="card"><div class="stat-label">Subscribers</div><div class="stat-val">{subs}</div></div>
</div>
<div class="card">
  <h3>Recent Memberships</h3>
  <div class="table-wrap">
  <table>
    <thead><tr><th>#</th><th>User</th><th>Package</th><th>Amount</th><th>Gateway</th><th>Status</th><th>Expires</th></tr></thead>
    <tbody>{rows_html}</tbody>
  </table>
  </div>
</div>"#
    );

    let nav = admin_nav("dashboard", rtl);
    Ok(render_panel(&PanelPage {
        title: "Admin Dashboard",
        brand: &brand,
        user_name: &admin_display_name(&admin),
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `GET /admin/register-user`
pub async fn users_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, username, email, first_name, last_name, status, email_verified FROM users ORDER BY id DESC LIMIT 200"
    )
    .select_as::<AdminUserRow>()
    .await?;

    let mut html = String::new();
    for u in &rows {
        let name = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
        let st_badge = if u.status == 1 {
            "<span class=\"badge badge-ok\">Active</span>"
        } else {
            "<span class=\"badge badge-err\">Banned</span>"
        };
        let vf_badge = if u.email_verified == 1 {
            "<span class=\"badge badge-ok\">Verified</span>"
        } else {
            "<span class=\"badge badge-warn\">Unverified</span>"
        };
        let next_st = if u.status == 1 { 0 } else { 1 };
        let btn_lbl = if u.status == 1 { "Ban" } else { "Activate" };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>@{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/register-user/{}/status\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\">\
             <input type=\"hidden\" name=\"status\" value=\"{}\">\
             <button class=\"btn btn-outline\" type=\"submit\">{}</button></form></td></tr>",
            u.id,
            esc(name.trim()),
            esc(&u.username.clone().unwrap_or_default()),
            esc(&u.email.clone().unwrap_or_default()),
            st_badge,
            vf_badge,
            u.id,
            esc(&csrf),
            next_st,
            btn_lbl,
        ));
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Name</th><th>Username</th><th>Email</th><th>Status</th><th>Email</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = admin_nav("users", rtl);
    Ok(render_panel(&PanelPage {
        title: "Registered Users",
        brand: &brand,
        user_name: &admin_display_name(&admin),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /admin/register-user/{id}/status`
pub async fn user_toggle_status(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(resp) = require_admin(&session, &site).await {
        return Ok(resp);
    }
    let fields = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let st: i64 = if fields.get("status").map(|v| v == "1").unwrap_or(false) { 1 } else { 0 };
    db::query!("UPDATE users SET status = {st}, updated_at = NOW() WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "User status updated.");
    Ok(Redirect::to(&format!("{}/admin/register-user", site.base_url())).into_response())
}

/// `GET /admin/packages`
pub async fn packages_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(status AS CHAR) AS status, CAST(featured AS CHAR) AS featured FROM packages ORDER BY id DESC"
    )
    .select_as::<AdminPkgRow>()
    .await?;
    let mut html = String::new();
    for p in &rows {
        let is_active = p.status.as_deref() == Some("1");
        let is_feat = p.featured.as_deref() == Some("1");
        let st = if is_active { "<span class=\"badge badge-ok\">Active</span>" } else { "<span class=\"badge badge-err\">Inactive</span>" };
        let ft = if is_feat { "Yes" } else { "No" };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{:.2}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/packages/{}/toggle\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Toggle</button></form> \
             <form method=\"post\" action=\"/admin/packages/{}/delete\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            p.id,
            esc(&p.title.clone().unwrap_or_default()),
            p.price,
            esc(&p.term.clone().unwrap_or_default()),
            ft,
            st,
            p.id,
            esc(&csrf),
            p.id,
            esc(&csrf),
        ));
    }
    let body = format!(
        r#"<div class="card"><h3>Add Package</h3>
<form method="post" action="/admin/packages/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Price</label><input type="number" step="0.01" name="price" value="0"></div>
  <div class="field"><label>Term</label><select name="term"><option value="monthly">monthly</option><option value="yearly">yearly</option><option value="lifetime">lifetime</option></select></div>
</div><button class="btn" type="submit">Create Package</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Title</th><th>Price</th><th>Term</th><th>Featured</th><th>Status</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav("packages", rtl);
    Ok(render_panel(&PanelPage {
        title: "Packages",
        brand: &brand,
        user_name: &admin_display_name(&admin),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `GET /admin/payment-log`
pub async fn payment_log(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let rows = db::query!(
        "SELECT m.id, u.username, p.title AS package_title, CAST(m.price AS DOUBLE) AS price, \
                m.currency, m.payment_method, m.transaction_id, m.status, \
                CAST(m.expire_date AS CHAR) AS expire_date \
         FROM memberships m \
         LEFT JOIN users u ON u.id = m.user_id \
         LEFT JOIN packages p ON p.id = m.package_id \
         ORDER BY m.id DESC LIMIT 200"
    )
    .select_as::<AdminMembRow>()
    .await?;
    let mut html = String::new();
    for m in &rows {
        let badge = match m.status {
            1 => "<span class=\"badge badge-ok\">Success</span>",
            0 => "<span class=\"badge badge-warn\">Pending</span>",
            _ => "<span class=\"badge badge-err\">Rejected</span>",
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>@{}</td><td>{}</td><td>{:.2} {}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            m.id,
            esc(&m.transaction_id.clone().unwrap_or_default()),
            esc(&m.username.clone().unwrap_or_default()),
            esc(&m.package_title.clone().unwrap_or_default()),
            m.price,
            esc(&m.currency.clone().unwrap_or_default()),
            esc(&m.payment_method.clone().unwrap_or_default()),
            badge,
            esc(&m.expire_date.clone().unwrap_or_default()),
        ));
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Transaction</th><th>User</th><th>Package</th><th>Amount</th><th>Gateway</th><th>Status</th><th>Expires</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = admin_nav("payments", rtl);
    Ok(render_panel(&PanelPage {
        title: "Payment Log",
        brand: &brand,
        user_name: &admin_display_name(&admin),
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: None,
        flash_error: None,
        nav: &nav,
        body: &body,
    }))
}

/// `GET /admin/gateways`
pub async fn gateways_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let rows = db::query!("SELECT id, name, keyword, status FROM payment_gateways ORDER BY id ASC")
        .select_as::<AdminGatewayRow>()
        .await?;
    let mut html = String::new();
    for g in &rows {
        let st = if g.status == 1 { "<span class=\"badge badge-ok\">Enabled</span>" } else { "<span class=\"badge badge-warn\">Disabled</span>" };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td></tr>",
            g.id,
            esc(&g.name.clone().unwrap_or_default()),
            esc(&g.keyword.clone().unwrap_or_default()),
            st,
        ));
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Name</th><th>Keyword</th><th>Status</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = admin_nav("gateways", rtl);
    Ok(render_panel(&PanelPage {
        title: "Payment Gateways",
        brand: &brand,
        user_name: &admin_display_name(&admin),
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: None,
        flash_error: None,
        nav: &nav,
        body: &body,
    }))
}

/// `GET /admin/coupons`
pub async fn coupons_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let rows = db::query!(
        "SELECT id, name, code, type AS coupon_type, CAST(value AS DOUBLE) AS value, total_uses, maximum_uses_limit FROM coupons ORDER BY id DESC"
    )
    .select_as::<AdminCouponRow>()
    .await?;
    let mut html = String::new();
    for c in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td><td>{:.2}</td><td>{} / {}</td></tr>",
            c.id,
            esc(&c.name.clone().unwrap_or_default()),
            esc(&c.code.clone().unwrap_or_default()),
            esc(&c.coupon_type.clone().unwrap_or_default()),
            c.value,
            c.total_uses,
            c.maximum_uses_limit.map(|v| v.to_string()).unwrap_or_else(|| "∞".to_string()),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"6\">No coupons found.</td></tr>");
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Name</th><th>Code</th><th>Type</th><th>Value</th><th>Uses</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = admin_nav("coupons", rtl);
    Ok(render_panel(&PanelPage {
        title: "Coupons",
        brand: &brand,
        user_name: &admin_display_name(&admin),
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: None,
        flash_error: None,
        nav: &nav,
        body: &body,
    }))
}

/// `GET /admin/languages`
pub async fn languages_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let rows = db::query!("SELECT id, name, code, rtl, is_default FROM languages ORDER BY id ASC")
        .select_as::<AdminLangRow>()
        .await?;
    let mut html = String::new();
    for l in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td></tr>",
            l.id,
            esc(&l.name.clone().unwrap_or_default()),
            esc(&l.code.clone().unwrap_or_default()),
            if l.rtl == 1 { "RTL" } else { "LTR" },
            if l.is_default == 1 { "<span class=\"badge badge-ok\">Default</span>" } else { "-" },
        ));
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Name</th><th>Code</th><th>Direction</th><th>Default</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = admin_nav("languages", rtl);
    Ok(render_panel(&PanelPage {
        title: "Languages",
        brand: &brand,
        user_name: &admin_display_name(&admin),
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: None,
        flash_error: None,
        nav: &nav,
        body: &body,
    }))
}

/// `GET /admin/subscribers`
pub async fn subscribers_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let rows = db::query!("SELECT id, email FROM subscribers ORDER BY id DESC LIMIT 200")
        .select_as::<AdminSubRow>()
        .await?;
    let mut html = String::new();
    for s in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td></tr>",
            s.id,
            esc(&s.email.clone().unwrap_or_default())
        ));
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Email</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = admin_nav("subscribers", rtl);
    Ok(render_panel(&PanelPage {
        title: "Subscribers",
        brand: &brand,
        user_name: &admin_display_name(&admin),
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: None,
        flash_error: None,
        nav: &nav,
        body: &body,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_admin_login_requires_both_fields() {
        assert!(validate_admin_login("", "secret").is_err());
        assert!(validate_admin_login("admin", "").is_err());
        assert!(validate_admin_login("admin", "secret").is_ok());
    }
}
