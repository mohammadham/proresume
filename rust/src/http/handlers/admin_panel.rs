//! Admin Panel Core (SSR, zero Node/React dependency).
//!
//! Protected by `rbac::require_admin_perm` against the `admins` + `roles` tables.
//! Covers login/logout, dashboard KPIs, users (search/pagination/create/detail/
//! assign-package/verify-email/impersonate/delete), packages, payment logs (+ decision),
//! gateways (+ credential editing), coupons, languages, subscribers (+ CSV export),
//! and admin profile/avatar/password.

use std::collections::HashMap;

use laravel::axum::http::header;
use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::config::site::Site;
use crate::http::handlers::admin_crud::{is_secret_gateway_key, mask_secret_preview};
use crate::http::handlers::admin_crud_more::PACKAGE_FEATURES;
use crate::http::handlers::checkout;
use crate::support::ssr::{admin_nav_filtered, esc, html_response, panel_brand, render_panel, PanelPage};
use crate::support::{helpers, mail, rbac};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminRow {
    id: i64,
    username: Option<String>,
    email: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    image: Option<String>,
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
    phone: Option<String>,
    status: i64,
    email_verified: i64,
    online_status: i64,
    created_at: Option<String>,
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
struct PackageFullRow {
    id: i64,
    title: Option<String>,
    price: f64,
    term: Option<String>,
    status: Option<String>,
    is_trial: Option<String>,
    trial_days: Option<i64>,
    features: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminMembRow {
    id: i64,
    user_id: i64,
    package_id: i64,
    username: Option<String>,
    package_title: Option<String>,
    price: f64,
    currency: Option<String>,
    payment_method: Option<String>,
    transaction_id: Option<String>,
    receipt: Option<String>,
    status: i64,
    start_date: Option<String>,
    expire_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminGatewayRow {
    id: i64,
    name: Option<String>,
    keyword: Option<String>,
    status: i64,
    information: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminCouponRow {
    id: i64,
    name: Option<String>,
    code: Option<String>,
    coupon_type: Option<String>,
    value: f64,
    start_date: Option<String>,
    end_date: Option<String>,
    total_uses: Option<String>,
    maximum_uses_limit: Option<String>,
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
    created_at: Option<String>,
}

#[derive(Debug, Clone, db::FromRow)]
struct DateStrRow {
    d: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, db::FromRow)]
struct MembershipTxRow {
    id: i64,
    user_id: i64,
    package_id: i64,
    price: f64,
    currency: String,
    payment_method: Option<String>,
    status: i64,
    start_date: Option<String>,
    expire_date: Option<String>,
}

#[derive(Debug, Clone, db::FromRow)]
struct UserMailRow {
    username: Option<String>,
    email: Option<String>,
    first_name: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, db::FromRow)]
struct LangSeedRow {
    name: String,
    code: String,
    is_default: i64,
    rtl: i64,
    keywords: Option<String>,
}

#[laravel::query]
#[derive(Default)]
pub struct UsersFilterQuery {
    pub q: Option<String>,
    pub page: Option<i64>,
}

#[laravel::input]
#[validate(anyone)]
pub struct AdminProfileInput {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub username: Option<String>,
    pub email: Option<String>,
    pub current_password: Option<String>,
    pub new_password: Option<String>,
    pub password_confirmation: Option<String>,
    pub image: Option<UploadedFile>,
}

async fn require_admin_perm(
    session: &Session,
    permission: &str,
) -> Result<(AdminRow, Option<Vec<String>>), Response> {
    let aid = rbac::require_admin_perm(session, permission).await?;
    let row = db::query!(
        "SELECT id, username, email, first_name, last_name, image, password, status FROM admins WHERE id = {aid} LIMIT 1"
    )
    .select_one_as::<AdminRow>()
    .await
    .ok()
    .flatten()
    .unwrap_or(AdminRow {
        id: aid,
        username: Some("Admin".to_string()),
        email: None,
        first_name: None,
        last_name: None,
        image: None,
        password: None,
        status: 1,
    });
    let perms = rbac::admin_permissions_set(aid).await;
    Ok((row, perms))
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

/// Neutralize CSV formula injection (`=`, `+`, `-`, `@`, `\t`, `\r`, `\n`) and quote cells.
pub fn csv_safe_cell(raw: &str) -> String {
    let trimmed_start = raw.trim_start();
    let neutralized = if raw.starts_with(['\t', '\r', '\n'])
        || trimmed_start.starts_with(['=', '+', '-', '@', '\t', '\r', '\n'])
    {
        format!("'{raw}")
    } else {
        raw.to_string()
    };
    let escaped = neutralized.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

pub fn safe_receipt_filename(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.is_empty() || s.contains('/') || s.contains('\\') || s.contains("..") || s.contains('\0') {
        return None;
    }
    Some(s.to_string())
}

fn build_user_permissions_json(raw_features: Option<&str>) -> String {
    let mut feats: Vec<String> = raw_features
        .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
        .unwrap_or_default();
    for extra in ["Contact", "Footer Mail", "Profile Listing"] {
        if !feats.iter().any(|f| f == extra) {
            feats.push(extra.to_string());
        }
    }
    serde_json::to_string(&feats).unwrap_or_else(|_| "[]".to_string())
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
        format!(
            "<div style=\"background:#fee2e2;color:#991b1b;padding:10px;border-radius:8px;margin-bottom:14px\">{}</div>",
            esc(&err)
        )
    };
    let color_css = if color.starts_with('#') {
        esc(&color)
    } else {
        format!("#{}", esc(&color))
    };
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
        "SELECT id, username, email, first_name, last_name, image, password, status FROM admins WHERE username = {username} LIMIT 1"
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
pub async fn dashboard(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Dashboard").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let users = db::query!("SELECT COUNT(*) FROM users")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let pkgs = db::query!("SELECT COUNT(*) FROM packages")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let active_memb = db::query!(
        "SELECT COUNT(*) FROM memberships WHERE status = 1 AND expire_date >= CURDATE()"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    let blogs = db::query!("SELECT COUNT(*) FROM blogs")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let faqs = db::query!("SELECT COUNT(*) FROM faqs")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let pages = db::query!("SELECT COUNT(*) FROM pages")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let subs = db::query!("SELECT COUNT(*) FROM subscribers")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let gateways = db::query!("SELECT COUNT(*) FROM payment_gateways")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

    let recent = db::query!(
        "SELECT m.id, m.user_id, m.package_id, u.username, p.title AS package_title, \
                CAST(m.price AS DOUBLE) AS price, m.currency, m.payment_method, m.transaction_id, \
                m.receipt, m.status, CAST(m.start_date AS CHAR) AS start_date, \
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

    let nav = admin_nav_filtered("dashboard", rtl, perms.as_deref());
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
pub async fn users_list(
    session: Session,
    _site: Section<Site>,
    Query(query): Query<UsersFilterQuery>,
) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Registered Users").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let q = query.q.as_deref().unwrap_or("").trim().to_string();
    let page = query.page.unwrap_or(1).max(1);
    let per_page = 20i64;
    let offset = (page - 1) * per_page;
    let q_like = format!("%{}%", q);
    let q_like2 = q_like.clone();
    let q_like3 = q_like.clone();
    let q_like4 = q_like.clone();
    let q_empty = q.clone();

    let total: i64 = db::query!(
        "SELECT COUNT(*) FROM users \
         WHERE ({q_empty} = '' OR username LIKE {q_like} OR email LIKE {q_like2} OR first_name LIKE {q_like3} OR last_name LIKE {q_like4})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let rows = db::query!(
        "SELECT id, username, email, first_name, last_name, phone, status, email_verified, online_status, \
                CAST(created_at AS CHAR) AS created_at \
         FROM users \
         WHERE ({q_empty} = '' OR username LIKE {q_like} OR email LIKE {q_like2} OR first_name LIKE {q_like3} OR last_name LIKE {q_like4}) \
         ORDER BY id DESC LIMIT {per_page} OFFSET {offset}"
    )
    .select_as::<AdminUserRow>()
    .await?;

    let packages = db::query!(
        "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(status AS CHAR) AS status, CAST(featured AS CHAR) AS featured \
         FROM packages WHERE status = '1' ORDER BY id ASC"
    )
    .select_as::<AdminPkgRow>()
    .await?;
    let mut pkg_opts = String::from("<option value=\"0\">No Package (User Only)</option>");
    for p in &packages {
        pkg_opts.push_str(&format!(
            "<option value=\"{}\">{} ({:.2})</option>",
            p.id,
            esc(&p.title.clone().unwrap_or_default()),
            p.price,
        ));
    }

    let mut html = String::new();
    for u in &rows {
        let name = format!(
            "{} {}",
            u.first_name.as_deref().unwrap_or(""),
            u.last_name.as_deref().unwrap_or("")
        );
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
        let vf_lbl = if u.email_verified == 1 { "Unverify" } else { "Verify" };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><a href=\"/admin/register-user/{}\">@{}</a></td><td>{}</td><td>{}</td><td>{}</td>\
             <td style=\"white-space:nowrap\">\
               <a class=\"btn btn-outline\" href=\"/admin/register-user/{}\">Details</a> \
               <form method=\"post\" action=\"/admin/register-user/{}/status\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><input type=\"hidden\" name=\"status\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">{}</button></form> \
               <form method=\"post\" action=\"/admin/register-user/{}/verify-email\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">{}</button></form> \
               <form method=\"post\" action=\"/admin/register-user/{}/secret-login\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn\" type=\"submit\">Impersonate</button></form> \
               <form method=\"post\" action=\"/admin/register-user/{}/delete\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form>\
             </td></tr>",
            u.id,
            esc(name.trim()),
            u.id,
            esc(&u.username.clone().unwrap_or_default()),
            esc(&u.email.clone().unwrap_or_default()),
            st_badge,
            vf_badge,
            u.id,
            u.id,
            esc(&csrf),
            next_st,
            btn_lbl,
            u.id,
            esc(&csrf),
            vf_lbl,
            u.id,
            esc(&csrf),
            u.id,
            esc(&csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"7\">No users found.</td></tr>");
    }

    let total_pages = ((total + per_page - 1) / per_page).max(1);
    let mut pager = String::new();
    if page > 1 {
        pager.push_str(&format!(
            "<a class=\"btn btn-outline\" href=\"/admin/register-user?q={}&page={}\">Prev</a> ",
            helpers::urlencode(&q),
            page - 1
        ));
    }
    pager.push_str(&format!(
        "<span style=\"font-size:13px;color:var(--muted);margin:0 8px\">Page {} of {} ({} users)</span>",
        page, total_pages, total
    ));
    if page < total_pages {
        pager.push_str(&format!(
            " <a class=\"btn btn-outline\" href=\"/admin/register-user?q={}&page={}\">Next</a>",
            helpers::urlencode(&q),
            page + 1
        ));
    }

    let body = format!(
        r#"<div class="card">
  <form method="get" action="/admin/register-user" style="display:flex;gap:10px;flex-wrap:wrap;align-items:flex-end">
    <div class="field" style="flex:1;min-width:220px;margin-bottom:0"><label>Search Users</label><input name="q" value="{q}" placeholder="Username, email, or name..."></div>
    <button class="btn" type="submit">Search</button>
    <a class="btn btn-outline" href="/admin/register-user">Reset</a>
  </form>
</div>
<div class="card"><details><summary class="btn">+ Add New User</summary>
  <form method="post" action="/admin/register-user/store" style="margin-top:14px">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>Username *</label><input name="username" required></div>
      <div class="field"><label>Email *</label><input type="email" name="email" required></div>
      <div class="field"><label>First Name</label><input name="first_name"></div>
      <div class="field"><label>Last Name</label><input name="last_name"></div>
      <div class="field"><label>Password (min 8) *</label><input type="password" name="password" minlength="8" required></div>
      <div class="field"><label>Initial Package</label><select name="package_id">{pkg_opts}</select></div>
      <div class="field"><label>Microsite Visibility</label><select name="online_status"><option value="1">Public</option><option value="0">Hidden</option></select></div>
    </div>
    <button class="btn" type="submit">Create User</button>
  </form>
</details></div>
<div class="card">
  <div class="table-wrap"><table><thead><tr><th>#</th><th>Name</th><th>Username</th><th>Email</th><th>Status</th><th>Email</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>
  <div style="margin-top:14px;display:flex;align-items:center">{pager}</div>
</div>"#,
        q = esc(&q),
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("users", rtl, perms.as_deref());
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

/// `GET /admin/register-user/{id}`
pub async fn user_detail(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Registered Users").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let user = db::query!(
        "SELECT id, username, email, first_name, last_name, phone, status, email_verified, online_status, \
                CAST(created_at AS CHAR) AS created_at \
         FROM users WHERE id = {id} LIMIT 1"
    )
    .select_one_as::<AdminUserRow>()
    .await?;
    let Some(u) = user else {
        session.flash("error", "User not found.");
        return Ok(Redirect::to("/admin/register-user").into_response());
    };
    let packages = db::query!(
        "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(status AS CHAR) AS status, CAST(featured AS CHAR) AS featured \
         FROM packages WHERE status = '1' ORDER BY id ASC"
    )
    .select_as::<AdminPkgRow>()
    .await?;
    let mut pkg_opts = String::new();
    for p in &packages {
        pkg_opts.push_str(&format!(
            "<option value=\"{}\">{} — {:.2} ({})</option>",
            p.id,
            esc(&p.title.clone().unwrap_or_default()),
            p.price,
            esc(&p.term.clone().unwrap_or_default()),
        ));
    }

    let membs = db::query!(
        "SELECT m.id, m.user_id, m.package_id, u.username, p.title AS package_title, \
                CAST(m.price AS DOUBLE) AS price, m.currency, m.payment_method, m.transaction_id, \
                m.receipt, m.status, CAST(m.start_date AS CHAR) AS start_date, CAST(m.expire_date AS CHAR) AS expire_date \
         FROM memberships m \
         LEFT JOIN users u ON u.id = m.user_id \
         LEFT JOIN packages p ON p.id = m.package_id \
         WHERE m.user_id = {id} ORDER BY m.id DESC LIMIT 20"
    )
    .select_as::<AdminMembRow>()
    .await?;
    let mut memb_rows = String::new();
    for m in &membs {
        let badge = match m.status {
            1 => "<span class=\"badge badge-ok\">Success</span>",
            0 => "<span class=\"badge badge-warn\">Pending</span>",
            _ => "<span class=\"badge badge-err\">Rejected</span>",
        };
        memb_rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{:.2} {}</td><td>{}</td><td>{}</td><td>{} -> {}</td></tr>",
            m.id,
            esc(&m.package_title.clone().unwrap_or_default()),
            m.price,
            esc(&m.currency.clone().unwrap_or_default()),
            esc(&m.payment_method.clone().unwrap_or_default()),
            badge,
            esc(&m.start_date.clone().unwrap_or_default()),
            esc(&m.expire_date.clone().unwrap_or_default()),
        ));
    }
    if memb_rows.is_empty() {
        memb_rows.push_str("<tr><td colspan=\"6\">No memberships yet.</td></tr>");
    }

    let body = format!(
        r#"<div class="card" style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px">
  <div><strong>User #{id}</strong> (@{uname}) — {email}</div>
  <div style="display:flex;gap:8px;flex-wrap:wrap">
    <form method="post" action="/admin/register-user/{id}/secret-login" style="display:inline"><input type="hidden" name="_token" value="{csrf}"><button class="btn" type="submit">Impersonate User</button></form>
    <a class="btn btn-outline" href="/admin/register-user">Back to Users</a>
  </div>
</div>
<div class="card">
  <h3>Assign / Extend Package</h3>
  <form method="post" action="/admin/register-user/{id}/assign-package">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>Package *</label><select name="package_id" required>{pkg_opts}</select></div>
      <div class="field"><label>Payment Method Label</label><input name="payment_method" value="Admin Manual"></div>
    </div>
    <button class="btn" type="submit">Assign Package</button>
  </form>
</div>
<div class="card">
  <h3>Membership History</h3>
  <div class="table-wrap"><table><thead><tr><th>#</th><th>Package</th><th>Amount</th><th>Gateway</th><th>Status</th><th>Period</th></tr></thead><tbody>{memb_rows}</tbody></table></div>
</div>"#,
        id = u.id,
        uname = esc(&u.username.clone().unwrap_or_default()),
        email = esc(&u.email.clone().unwrap_or_default()),
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("users", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "User Details",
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

/// `POST /admin/register-user/store`
pub async fn user_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Registered Users").await {
        return Ok(r);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let username = f.get("username").map(|s| s.trim()).unwrap_or("").to_string();
    let email = f.get("email").map(|s| s.trim()).unwrap_or("").to_string();
    let first_name = f.get("first_name").map(|s| s.trim()).unwrap_or("").to_string();
    let last_name = f.get("last_name").map(|s| s.trim()).unwrap_or("").to_string();
    let password = f.get("password").cloned().unwrap_or_default();
    let online_status: i64 = if f.get("online_status").map(|s| s == "0").unwrap_or(false) {
        0
    } else {
        1
    };
    let pkg_id: i64 = f.get("package_id").and_then(|s| s.parse().ok()).unwrap_or(0);

    if username.is_empty()
        || username.len() > 64
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || helpers::is_reserved_slug(&username)
    {
        session.flash("error", "Invalid or reserved username.");
        return Ok(Redirect::to("/admin/register-user").into_response());
    }
    if !helpers::is_valid_email(&email) {
        session.flash("error", "Invalid email address.");
        return Ok(Redirect::to("/admin/register-user").into_response());
    }
    if password.chars().count() < 8 {
        session.flash("error", "Password must be at least 8 characters.");
        return Ok(Redirect::to("/admin/register-user").into_response());
    }
    let dup = db::query!("SELECT COUNT(*) FROM users WHERE username = {username} OR email = {email}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if dup > 0 {
        session.flash("error", "Username or email is already taken.");
        return Ok(Redirect::to("/admin/register-user").into_response());
    }

    let pkg = if pkg_id > 0 {
        db::query!(
            "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(status AS CHAR) AS status, \
                    CAST(is_trial AS CHAR) AS is_trial, trial_days, CAST(features AS CHAR) AS features \
             FROM packages WHERE id = {pkg_id} LIMIT 1"
        )
        .select_one_as::<PackageFullRow>()
        .await?
    } else {
        None
    };

    let today_ymd = db::query!("SELECT DATE_FORMAT(CURDATE(), '%Y-%m-%d') AS d")
        .select_one_as::<DateStrRow>()
        .await?
        .map(|r| r.d)
        .unwrap_or_else(|| "2026-01-01".to_string());
    let pw_hash = laravel::hash::make(&password).await?;

    db::transaction(async |tx| -> laravel::Result<()> {
        let new_id = db::query!(
            tx,
            "INSERT INTO users (first_name, last_name, email, username, password, status, online_status, email_verified, created_at, updated_at) \
             VALUES ({first_name}, {last_name}, {email}, {username}, {pw_hash}, 1, {online_status}, 1, NOW(), NOW())"
        )
        .insert_returning_id()
        .await?
        .or_abort(500)?;

        let admin_langs = db::query!(
            tx,
            "SELECT name, code, is_default, rtl, CAST(customer_keywords AS CHAR) AS keywords FROM languages ORDER BY id"
        )
        .select_as::<LangSeedRow>()
        .await?;
        for lang in admin_langs {
            let lname = lang.name;
            let lcode = lang.code;
            let ldef = lang.is_default;
            let lrtl = lang.rtl;
            let lkw = lang.keywords;
            let lid = db::query!(
                tx,
                "INSERT INTO user_languages (name, code, is_default, rtl, user_id, type, keywords, created_at, updated_at) \
                 VALUES ({lname}, {lcode}, {ldef}, {lrtl}, {new_id}, 'admin', {lkw}, NOW(), NOW())"
            )
            .insert_returning_id()
            .await?
            .or_abort(500)?;
            db::query!(
                tx,
                "INSERT INTO user_home_page_texts (user_id, language_id, created_at, updated_at) VALUES ({new_id}, {lid}, NOW(), NOW())"
            )
            .insert()
            .await?;
        }

        let bs_title = username.clone();
        db::query!(
            tx,
            "INSERT INTO user_basic_settings (user_id, email, website_title, from_name, created_at, updated_at) \
             VALUES ({new_id}, {email}, {bs_title}, {bs_title}, NOW(), NOW())"
        )
        .insert()
        .await?;

        for (day, index) in [
            ("Sunday", 0),
            ("Monday", 1),
            ("Tuesday", 2),
            ("Wednesday", 3),
            ("Thursday", 4),
            ("Friday", 5),
            ("Saturday", 6),
        ] {
            db::query!(
                tx,
                "INSERT INTO user_days (user_id, day, `index`, created_at, updated_at) VALUES ({new_id}, {day}, {index}, NOW(), NOW())"
            )
            .insert()
            .await?;
        }

        if let Some(p) = &pkg {
            let (start_d, expire_d, _, _) =
                checkout::compute_membership_dates(&today_ymd, "regular", p.term.as_deref(), p.trial_days)
                    .unwrap_or_else(|_| (today_ymd.clone(), "2027-01-01".to_string(), 0, 0));
            let p_price = p.price;
            let p_id = p.id;
            let tx_id = format!("ADM{}", laravel::str::random(8).to_uppercase());
            let empty_settings = "{}";
            db::query!(
                tx,
                "INSERT INTO memberships (package_price, discount, price, currency, currency_symbol, payment_method, transaction_id, status, is_trial, trial_days, settings, package_id, user_id, start_date, expire_date, created_at, updated_at) \
                 VALUES ({p_price}, 0, {p_price}, 'IRT', 'تومان', 'Admin Manual', {tx_id}, 1, 0, 0, {empty_settings}, {p_id}, {new_id}, {start_d}, {expire_d}, NOW(), NOW())"
            )
            .insert()
            .await?;
            let perms_json = build_user_permissions_json(p.features.as_deref());
            db::query!(
                tx,
                "INSERT INTO user_permissions (package_id, user_id, permissions, created_at, updated_at) VALUES ({p_id}, {new_id}, {perms_json}, NOW(), NOW())"
            )
            .insert()
            .await?;
        }
        Ok(())
    })
    .await?;

    session.flash("success", "User account created.");
    Ok(Redirect::to("/admin/register-user").into_response())
}

/// `POST /admin/register-user/{id}/status`
pub async fn user_toggle_status(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(resp) = rbac::require_admin_perm(&session, "Registered Users").await {
        return Ok(resp);
    }
    let fields = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let st: i64 = if fields.get("status").map(|v| v == "1").unwrap_or(false) {
        1
    } else {
        0
    };
    if st == 1 {
        db::query!("UPDATE users SET status = 1, login_attempts = 0, updated_at = NOW() WHERE id = {id}")
            .update()
            .await?;
    } else {
        db::query!("UPDATE users SET status = 0, updated_at = NOW() WHERE id = {id}")
            .update()
            .await?;
    }
    session.flash("success", "User status updated.");
    Ok(Redirect::to(&format!("{}/admin/register-user", site.base_url())).into_response())
}

/// `POST /admin/register-user/{id}/verify-email`
pub async fn user_verify_email(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(resp) = rbac::require_admin_perm(&session, "Registered Users").await {
        return Ok(resp);
    }
    db::query!(
        "UPDATE users SET email_verified = IF(email_verified = 1, 0, 1), updated_at = NOW() WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "User email verification status updated.");
    Ok(Redirect::to("/admin/register-user").into_response())
}

/// `POST /admin/register-user/{id}/assign-package`
pub async fn user_assign_package(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(resp) = rbac::require_admin_perm(&session, "Registered Users").await {
        return Ok(resp);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let pkg_id: i64 = f.get("package_id").and_then(|s| s.parse().ok()).unwrap_or(0);
    let payment_method = f
        .get("payment_method")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Admin Manual")
        .to_string();

    let pkg = db::query!(
        "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(status AS CHAR) AS status, \
                CAST(is_trial AS CHAR) AS is_trial, trial_days, CAST(features AS CHAR) AS features \
         FROM packages WHERE id = {pkg_id} LIMIT 1"
    )
    .select_one_as::<PackageFullRow>()
    .await?;
    let Some(p) = pkg else {
        session.flash("error", "Selected package not found.");
        return Ok(Redirect::to(&format!("/admin/register-user/{}", id)).into_response());
    };
    let today_ymd = db::query!("SELECT DATE_FORMAT(CURDATE(), '%Y-%m-%d') AS d")
        .select_one_as::<DateStrRow>()
        .await?
        .map(|r| r.d)
        .unwrap_or_else(|| "2026-01-01".to_string());
    let (start_d, expire_d, _, _) =
        checkout::compute_membership_dates(&today_ymd, "regular", p.term.as_deref(), p.trial_days)
            .unwrap_or_else(|_| (today_ymd.clone(), "2027-01-01".to_string(), 0, 0));
    let p_price = p.price;
    let tx_id = format!("ADM{}", laravel::str::random(8).to_uppercase());
    let perms_json = build_user_permissions_json(p.features.as_deref());

    db::transaction(async |tx| -> laravel::Result<()> {
        // Expire any currently active membership so the new package takes precedence cleanly.
        db::query!(
            tx,
            "UPDATE memberships SET expire_date = DATE_SUB(CURDATE(), INTERVAL 1 DAY), updated_at = NOW() \
             WHERE user_id = {id} AND status = 1 AND expire_date >= CURDATE()"
        )
        .update()
        .await?;

        let empty_settings = "{}";
        db::query!(
            tx,
            "INSERT INTO memberships (package_price, discount, price, currency, currency_symbol, payment_method, transaction_id, status, is_trial, trial_days, settings, package_id, user_id, start_date, expire_date, created_at, updated_at) \
             VALUES ({p_price}, 0, {p_price}, 'IRT', 'تومان', {payment_method}, {tx_id}, 1, 0, 0, {empty_settings}, {pkg_id}, {id}, {start_d}, {expire_d}, NOW(), NOW())"
        )
        .insert()
        .await?;

        let perm_exists = db::query!("SELECT COUNT(*) FROM user_permissions WHERE user_id = {id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if perm_exists > 0 {
            db::query!(
                tx,
                "UPDATE user_permissions SET package_id = {pkg_id}, permissions = {perms_json}, updated_at = NOW() WHERE user_id = {id}"
            )
            .update()
            .await?;
        } else {
            db::query!(
                tx,
                "INSERT INTO user_permissions (package_id, user_id, permissions, created_at, updated_at) VALUES ({pkg_id}, {id}, {perms_json}, NOW(), NOW())"
            )
            .insert()
            .await?;
        }
        Ok(())
    })
    .await?;

    session.flash("success", "Package assigned to user.");
    Ok(Redirect::to(&format!("/admin/register-user/{}", id)).into_response())
}

/// `POST /admin/register-user/{id}/secret-login`
pub async fn user_secret_login(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let aid = match rbac::require_admin_perm(&session, "Registered Users").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let user = db::query!("SELECT username, email, first_name, status FROM users WHERE id = {id} LIMIT 1")
        .select_one_as::<UserMailRow>()
        .await?;
    let Some(u) = user else {
        session.flash("error", "User not found.");
        return Ok(Redirect::to("/admin/register-user").into_response());
    };
    if u.status != 1 {
        session.flash("error", "Activate this user before impersonating.");
        return Ok(Redirect::to("/admin/register-user").into_response());
    }
    let uname = u.username.unwrap_or_else(|| format!("user#{}", id));
    session.put("user_id", id);
    session.put("impersonated_by_admin", aid);
    session.put("impersonated_username", uname);
    Ok(Redirect::to("/user/dashboard").into_response())
}

/// `POST /admin/register-user/{id}/delete`
pub async fn user_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(resp) = rbac::require_admin_perm(&session, "Registered Users").await {
        return Ok(resp);
    }
    db::transaction(async |tx| -> laravel::Result<()> {
        db::query!(tx, "DELETE FROM memberships WHERE user_id = {id}").delete().await?;
        db::query!(tx, "DELETE FROM user_permissions WHERE user_id = {id}").delete().await?;
        db::query!(tx, "DELETE FROM user_basic_settings WHERE user_id = {id}").delete().await?;
        db::query!(tx, "DELETE FROM user_languages WHERE user_id = {id}").delete().await?;
        db::query!(tx, "DELETE FROM user_home_page_texts WHERE user_id = {id}").delete().await?;
        db::query!(tx, "DELETE FROM user_days WHERE user_id = {id}").delete().await?;
        db::query!(tx, "DELETE FROM user_custom_domains WHERE user_id = {id}").delete().await?;
        db::query!(tx, "DELETE FROM user_qr_codes WHERE user_id = {id}").delete().await?;
        db::query!(tx, "DELETE FROM users WHERE id = {id}").delete().await?;
        Ok(())
    })
    .await?;
    session.flash("success", "User deleted.");
    Ok(Redirect::to("/admin/register-user").into_response())
}

/// `GET /admin/packages`
pub async fn packages_list(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Packages").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(status AS CHAR) AS status, CAST(featured AS CHAR) AS featured \
         FROM packages ORDER BY id DESC"
    )
    .select_as::<AdminPkgRow>()
    .await?;
    let mut html = String::new();
    for p in &rows {
        let is_active = p.status.as_deref() == Some("1");
        let is_feat = p.featured.as_deref() == Some("1");
        let st = if is_active {
            "<span class=\"badge badge-ok\">Active</span>"
        } else {
            "<span class=\"badge badge-err\">Inactive</span>"
        };
        let ft = if is_feat { "Yes" } else { "No" };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{:.2}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td>\
               <a class=\"btn btn-outline\" href=\"/admin/packages/{}/edit\">Edit</a> \
               <form method=\"post\" action=\"/admin/packages/{}/toggle\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Toggle</button></form> \
               <form method=\"post\" action=\"/admin/packages/{}/delete\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form>\
             </td></tr>",
            p.id,
            esc(&p.title.clone().unwrap_or_default()),
            p.price,
            esc(&p.term.clone().unwrap_or_default()),
            ft,
            st,
            p.id,
            p.id,
            esc(&csrf),
            p.id,
            esc(&csrf),
        ));
    }

    let mut feat_boxes = String::new();
    for f in PACKAGE_FEATURES {
        feat_boxes.push_str(&format!(
            "<label style=\"display:inline-flex;align-items:center;gap:5px;padding:4px 8px;border:1px solid var(--border);border-radius:7px;font-size:12.5px;cursor:pointer\">\
             <input type=\"checkbox\" name=\"features[]\" value=\"{}\"> {}</label>",
            esc(f),
            esc(f),
        ));
    }

    let body = format!(
        r#"<div class="card"><h3>Add Package</h3>
<form method="post" action="/admin/packages/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Price</label><input type="number" step="0.01" name="price" value="0"></div>
  <div class="field"><label>Term</label><select name="term"><option value="monthly">monthly</option><option value="yearly">yearly</option><option value="lifetime">lifetime</option></select></div>
  <div class="field"><label>Featured</label><select name="featured"><option value="0">No</option><option value="1">Yes</option></select></div>
  <div class="field"><label>Is Trial</label><select name="is_trial"><option value="0">No</option><option value="1">Yes</option></select></div>
  <div class="field"><label>Trial Days</label><input type="number" min="0" name="trial_days" value="0"></div>
</div>
<details style="margin:10px 0 14px"><summary style="cursor:pointer;font-weight:600;font-size:13.5px">Features &amp; Resource Quotas (999999 = Unlimited)</summary>
  <div style="display:flex;flex-wrap:wrap;gap:6px;margin:10px 0 14px">{feat_boxes}</div>
  <div class="form-grid">
    <div class="field"><label>vCards</label><input type="number" min="0" name="number_of_vcards" value="1"></div>
    <div class="field"><label>Blogs</label><input type="number" min="0" name="number_of_blogs" value="10"></div>
    <div class="field"><label>Blog Categories</label><input type="number" min="0" name="number_of_blog_categories" value="5"></div>
    <div class="field"><label>Services</label><input type="number" min="0" name="number_of_services" value="10"></div>
    <div class="field"><label>Skills</label><input type="number" min="0" name="number_of_skills" value="15"></div>
    <div class="field"><label>Portfolios</label><input type="number" min="0" name="number_of_portfolios" value="10"></div>
    <div class="field"><label>Portfolio Categories</label><input type="number" min="0" name="number_of_portfolio_categories" value="5"></div>
    <div class="field"><label>Languages</label><input type="number" min="0" name="number_of_languages" value="3"></div>
    <div class="field"><label>Job Experiences</label><input type="number" min="0" name="number_of_job_expriences" value="10"></div>
    <div class="field"><label>Educations</label><input type="number" min="0" name="number_of_education" value="10"></div>
  </div>
</details>
<button class="btn" type="submit">Create Package</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Title</th><th>Price</th><th>Term</th><th>Featured</th><th>Status</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("packages", rtl, perms.as_deref());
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
pub async fn payment_log(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Payment Log").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT m.id, m.user_id, m.package_id, u.username, p.title AS package_title, \
                CAST(m.price AS DOUBLE) AS price, m.currency, m.payment_method, m.transaction_id, \
                m.receipt, m.status, CAST(m.start_date AS CHAR) AS start_date, CAST(m.expire_date AS CHAR) AS expire_date \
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
        let receipt_cell = match safe_receipt_filename(m.receipt.as_deref()) {
            Some(r) => format!(
                "<a href=\"/assets/front/img/membership/receipt/{}\" target=\"_blank\"><img src=\"/assets/front/img/membership/receipt/{}\" alt=\"receipt\" style=\"height:36px;border-radius:6px\"></a>",
                esc(&r),
                esc(&r),
            ),
            None => "-".to_string(),
        };
        let action_cell = if m.status == 0 {
            format!(
                "<form method=\"post\" action=\"/admin/payment-log/{}/decision\" style=\"display:inline\">\
                 <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                 <button class=\"btn\" name=\"decision\" value=\"approve\" type=\"submit\">Approve</button> \
                 <button class=\"btn btn-outline\" name=\"decision\" value=\"reject\" type=\"submit\">Reject</button></form>",
                m.id,
                esc(&csrf),
            )
        } else {
            "-".to_string()
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>@{}</td><td>{}</td><td>{:.2} {}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            m.id,
            esc(&m.transaction_id.clone().unwrap_or_default()),
            esc(&m.username.clone().unwrap_or_default()),
            esc(&m.package_title.clone().unwrap_or_default()),
            m.price,
            esc(&m.currency.clone().unwrap_or_default()),
            esc(&m.payment_method.clone().unwrap_or_default()),
            receipt_cell,
            badge,
            esc(&m.expire_date.clone().unwrap_or_default()),
            action_cell,
        ));
    }
    let body = format!(
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>#</th><th>Transaction</th><th>User</th><th>Package</th><th>Amount</th><th>Gateway</th><th>Receipt</th><th>Status</th><th>Expires</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div></div>",
        html
    );
    let nav = admin_nav_filtered("payments", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Payment Log",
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

/// `POST /admin/payment-log/{id}/decision`
pub async fn payment_log_decision(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(resp) = rbac::require_admin_perm(&session, "Payment Log").await {
        return Ok(resp);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let approve = matches!(f.get("decision").map(|s| s.trim()), Some("approve" | "1"));

    let today_ymd = db::query!("SELECT DATE_FORMAT(CURDATE(), '%Y-%m-%d') AS d")
        .select_one_as::<DateStrRow>()
        .await?
        .map(|r| r.d)
        .unwrap_or_else(|| "2026-01-01".to_string());

    enum DecisionOutcome {
        NotFound,
        Already(i64),
        Approved {
            user_id: i64,
            package_id: i64,
            start_d: String,
            expire_d: String,
        },
        Rejected {
            user_id: i64,
            package_id: i64,
        },
    }

    let outcome = db::transaction(async |tx| -> laravel::Result<DecisionOutcome> {
        let memb = db::query!(
            tx,
            "SELECT id, user_id, package_id, CAST(price AS DOUBLE) AS price, currency, payment_method, status, \
                    CAST(start_date AS CHAR) AS start_date, CAST(expire_date AS CHAR) AS expire_date \
             FROM memberships WHERE id = {id} LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<MembershipTxRow>()
        .await?;
        let Some(m) = memb else {
            return Ok(DecisionOutcome::NotFound);
        };
        if m.status != 0 {
            return Ok(DecisionOutcome::Already(m.status));
        }
        if !approve {
            db::query!(tx, "UPDATE memberships SET status = 2, updated_at = NOW() WHERE id = {id}")
                .update()
                .await?;
            return Ok(DecisionOutcome::Rejected {
                user_id: m.user_id,
                package_id: m.package_id,
            });
        }

        let pkg_id = m.package_id;
        let uid = m.user_id;
        let pkg = db::query!(
            tx,
            "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(status AS CHAR) AS status, \
                    CAST(is_trial AS CHAR) AS is_trial, trial_days, CAST(features AS CHAR) AS features \
             FROM packages WHERE id = {pkg_id} LIMIT 1"
        )
        .select_one_as::<PackageFullRow>()
        .await?;

        let existing_start = m.start_date.unwrap_or_default();
        let existing_expire = m.expire_date.unwrap_or_default();
        let (start_d, expire_d) = if !existing_start.is_empty() && existing_start >= today_ymd {
            (existing_start, existing_expire)
        } else {
            let term = pkg.as_ref().and_then(|p| p.term.as_deref());
            let tdays = pkg.as_ref().and_then(|p| p.trial_days);
            let (s, e, _, _) = checkout::compute_membership_dates(&today_ymd, "regular", term, tdays)
                .unwrap_or_else(|_| (today_ymd.clone(), "2027-01-01".to_string(), 0, 0));
            (s, e)
        };

        db::query!(
            tx,
            "UPDATE memberships SET expire_date = DATE_SUB(CURDATE(), INTERVAL 1 DAY), updated_at = NOW() \
             WHERE user_id = {uid} AND id <> {id} AND status = 1 AND expire_date >= CURDATE() \
               AND (is_trial = 1 OR package_id IN (SELECT id FROM packages WHERE term = 'lifetime'))"
        )
        .update()
        .await?;

        db::query!(
            tx,
            "UPDATE memberships SET status = 1, start_date = {start_d}, expire_date = {expire_d}, updated_at = NOW() WHERE id = {id}"
        )
        .update()
        .await?;

        db::query!(tx, "UPDATE users SET status = 1, updated_at = NOW() WHERE id = {uid}")
            .update()
            .await?;

        if let Some(p) = &pkg {
            let perms_json = build_user_permissions_json(p.features.as_deref());
            let perm_cnt = db::query!("SELECT COUNT(*) FROM user_permissions WHERE user_id = {uid}")
                .scalar::<i64>()
                .await?
                .unwrap_or(0);
            if perm_cnt > 0 {
                db::query!(
                    tx,
                    "UPDATE user_permissions SET package_id = {pkg_id}, permissions = {perms_json}, updated_at = NOW() WHERE user_id = {uid}"
                )
                .update()
                .await?;
            } else {
                db::query!(
                    tx,
                    "INSERT INTO user_permissions (package_id, user_id, permissions, created_at, updated_at) VALUES ({pkg_id}, {uid}, {perms_json}, NOW(), NOW())"
                )
                .insert()
                .await?;
            }
        }

        Ok(DecisionOutcome::Approved {
            user_id: uid,
            package_id: pkg_id,
            start_d,
            expire_d,
        })
    })
    .await?;

    match outcome {
        DecisionOutcome::NotFound => {
            session.flash("error", "Membership record not found.");
        }
        DecisionOutcome::Already(st) => {
            session.flash("error", format!("Membership #{} was already processed (status {}).", id, st));
        }
        DecisionOutcome::Approved {
            user_id,
            package_id,
            start_d,
            expire_d,
        } => {
            if let Some(u) = db::query!("SELECT username, email, first_name, status FROM users WHERE id = {user_id} LIMIT 1")
                .select_one_as::<UserMailRow>()
                .await?
            {
                if let Some(to_email) = u.email.as_deref().filter(|s| !s.trim().is_empty()) {
                    let pkg_title = db::query!("SELECT title FROM packages WHERE id = {package_id} LIMIT 1")
                        .scalar::<String>()
                        .await?
                        .unwrap_or_else(|| "Membership".to_string());
                    let uname = u.first_name.as_deref().or(u.username.as_deref()).unwrap_or("User");
                    let body = format!(
                        "<p>Hello {},</p><p>Your payment for <strong>{}</strong> has been approved.</p><p>Active period: {} to {}</p>",
                        esc(uname),
                        esc(&pkg_title),
                        esc(&start_d),
                        esc(&expire_d),
                    );
                    let _ = mail::enqueue_email(
                        None,
                        to_email,
                        Some(uname),
                        None,
                        "Membership Payment Approved",
                        &body,
                        None,
                    )
                    .await;
                }
            }
            session.flash("success", format!("Membership #{} approved and activated.", id));
        }
        DecisionOutcome::Rejected {
            user_id,
            package_id,
        } => {
            if let Some(u) = db::query!("SELECT username, email, first_name, status FROM users WHERE id = {user_id} LIMIT 1")
                .select_one_as::<UserMailRow>()
                .await?
            {
                if let Some(to_email) = u.email.as_deref().filter(|s| !s.trim().is_empty()) {
                    let pkg_title = db::query!("SELECT title FROM packages WHERE id = {package_id} LIMIT 1")
                        .scalar::<String>()
                        .await?
                        .unwrap_or_else(|| "Membership".to_string());
                    let uname = u.first_name.as_deref().or(u.username.as_deref()).unwrap_or("User");
                    let body = format!(
                        "<p>Hello {},</p><p>Your offline payment submission for <strong>{}</strong> could not be approved. Please contact support or resubmit a valid receipt.</p>",
                        esc(uname),
                        esc(&pkg_title),
                    );
                    let _ = mail::enqueue_email(
                        None,
                        to_email,
                        Some(uname),
                        None,
                        "Membership Payment Rejected",
                        &body,
                        None,
                    )
                    .await;
                }
            }
            session.flash("success", format!("Membership #{} rejected.", id));
        }
    }

    Ok(Redirect::to("/admin/payment-log").into_response())
}

/// `GET /admin/gateways`
pub async fn gateways_list(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Payment Gateways").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, name, keyword, status, CAST(information AS CHAR) AS information FROM payment_gateways ORDER BY id ASC"
    )
    .select_as::<AdminGatewayRow>()
    .await?;
    let mut html = String::new();
    for g in &rows {
        let st = if g.status == 1 {
            "<span class=\"badge badge-ok\">Enabled</span>"
        } else {
            "<span class=\"badge badge-warn\">Disabled</span>"
        };
        let info_obj = g
            .information
            .as_deref()
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();

        let mut fields_html = String::new();
        for (k, v) in &info_obj {
            let val_str = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => if *b { "1".to_string() } else { "0".to_string() },
                _ => String::new(),
            };
            if is_secret_gateway_key(k) {
                let mask = mask_secret_preview(&val_str);
                let ph = if mask.is_empty() {
                    "(unset)".to_string()
                } else {
                    format!("{} (blank keeps existing)", mask)
                };
                fields_html.push_str(&format!(
                    "<div class=\"field\"><label>{}</label><input type=\"password\" name=\"info[{}]\" value=\"\" placeholder=\"{}\"></div>",
                    esc(k),
                    esc(k),
                    esc(&ph),
                ));
            } else {
                fields_html.push_str(&format!(
                    "<div class=\"field\"><label>{}</label><input name=\"info[{}]\" value=\"{}\"></div>",
                    esc(k),
                    esc(k),
                    esc(&val_str),
                ));
            }
        }
        if fields_html.is_empty() {
            fields_html.push_str(
                "<div class=\"field\"><label>text</label><input name=\"info[text]\" value=\"\"></div>",
            );
        }

        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td>\
             <td>\
               <form method=\"post\" action=\"/admin/gateways/{}/toggle\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">{}</button></form> \
               <details style=\"display:inline-block\"><summary class=\"btn btn-outline\">Configure</summary>\
                 <form method=\"post\" action=\"/admin/gateways/{}/update\" style=\"margin-top:8px;min-width:280px\">\
                   <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                   <div class=\"field\"><label>Status</label><select name=\"status\"><option value=\"1\"{}>Enabled</option><option value=\"0\"{}>Disabled</option></select></div>\
                   {}\
                   <button class=\"btn\" type=\"submit\">Save Credentials</button>\
                 </form>\
               </details>\
             </td></tr>",
            g.id,
            esc(&g.name.clone().unwrap_or_default()),
            esc(&g.keyword.clone().unwrap_or_default()),
            st,
            g.id,
            esc(&csrf),
            if g.status == 1 { "Disable" } else { "Enable" },
            g.id,
            esc(&csrf),
            if g.status == 1 { " selected" } else { "" },
            if g.status != 1 { " selected" } else { "" },
            fields_html,
        ));
    }
    let body = format!(
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>#</th><th>Name</th><th>Keyword</th><th>Status</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div></div>",
        html
    );
    let nav = admin_nav_filtered("gateways", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Payment Gateways",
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

/// `GET /admin/coupons`
pub async fn coupons_list(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Packages").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, name, code, type AS coupon_type, CAST(value AS DOUBLE) AS value, \
                start_date, end_date, CAST(total_uses AS CHAR) AS total_uses, \
                CAST(maximum_uses_limit AS CHAR) AS maximum_uses_limit \
         FROM coupons ORDER BY id DESC"
    )
    .select_as::<AdminCouponRow>()
    .await?;
    let mut html = String::new();
    for c in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td><td>{:.2}</td><td>{} / {}</td><td>{} -> {}</td>\
             <td><form method=\"post\" action=\"/admin/coupons/{}/delete\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            c.id,
            esc(&c.name.clone().unwrap_or_default()),
            esc(&c.code.clone().unwrap_or_default()),
            esc(&c.coupon_type.clone().unwrap_or_default()),
            c.value,
            esc(&c.total_uses.clone().unwrap_or_else(|| "0".to_string())),
            esc(&c.maximum_uses_limit.clone().unwrap_or_else(|| "∞".to_string())),
            esc(&c.start_date.clone().unwrap_or_default()),
            esc(&c.end_date.clone().unwrap_or_default()),
            c.id,
            esc(&csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"8\">No coupons found.</td></tr>");
    }
    let body = format!(
        r#"<div class="card"><h3>Create Coupon</h3>
<form method="post" action="/admin/coupons/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" placeholder="Spring Discount" required></div>
  <div class="field"><label>Code *</label><input name="code" placeholder="SAVE20" required></div>
  <div class="field"><label>Type</label><select name="type"><option value="fixed">Fixed</option><option value="percentage">Percentage (%)</option></select></div>
  <div class="field"><label>Value *</label><input type="number" step="0.01" min="0.01" name="value" required></div>
  <div class="field"><label>Start Date</label><input type="date" name="start_date" value="2026-01-01"></div>
  <div class="field"><label>End Date</label><input type="date" name="end_date" value="2027-12-31"></div>
  <div class="field"><label>Max Uses (blank = unlimited)</label><input type="number" min="1" name="maximum_uses_limit"></div>
</div>
<button class="btn" type="submit">Create Coupon</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Name</th><th>Code</th><th>Type</th><th>Value</th><th>Uses</th><th>Dates</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("coupons", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Coupons",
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

/// `GET /admin/languages`
pub async fn languages_list(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Language Management").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, code, rtl, is_default FROM languages ORDER BY id ASC")
        .select_as::<AdminLangRow>()
        .await?;
    let mut html = String::new();
    for l in &rows {
        let def_cell = if l.is_default == 1 {
            "<span class=\"badge badge-ok\">Default</span>".to_string()
        } else {
            format!(
                "<form method=\"post\" action=\"/admin/languages/{}/default\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Set Default</button></form>",
                l.id,
                esc(&csrf),
            )
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td>\
             <td><a class=\"btn btn-outline\" href=\"/admin/languages/keywords/{}\">Edit Keywords</a></td></tr>",
            l.id,
            esc(&l.name.clone().unwrap_or_default()),
            esc(&l.code.clone().unwrap_or_default()),
            if l.rtl == 1 { "RTL" } else { "LTR" },
            def_cell,
            l.id,
        ));
    }
    let body = format!(
        r#"<div class="card"><h3>Add Language</h3>
<form method="post" action="/admin/languages/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" placeholder="Persian" required></div>
  <div class="field"><label>Code *</label><input name="code" placeholder="fa" required></div>
  <div class="field"><label>Direction</label><select name="rtl"><option value="0">LTR</option><option value="1">RTL</option></select></div>
</div>
<button class="btn" type="submit">Add Language</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Name</th><th>Code</th><th>Direction</th><th>Default</th><th>Keywords</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("languages", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Languages",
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

/// `GET /admin/subscribers`
pub async fn subscribers_list(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Subscribers").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, email, CAST(created_at AS CHAR) AS created_at FROM subscribers ORDER BY id DESC LIMIT 200"
    )
    .select_as::<AdminSubRow>()
    .await?;
    let mut html = String::new();
    for s in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/subscribers/{}/delete\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            s.id,
            esc(&s.email.clone().unwrap_or_default()),
            esc(&s.created_at.clone().unwrap_or_default()),
            s.id,
            esc(&csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No subscribers yet.</td></tr>");
    }
    let body = format!(
        r#"<div class="card" style="display:flex;justify-content:space-between;align-items:center">
  <strong>Newsletter Subscribers</strong>
  <a class="btn" href="/admin/subscribers/export">Export CSV</a>
</div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Email</th><th>Subscribed At</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#
    );
    let nav = admin_nav_filtered("subscribers", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Subscribers",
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

/// `GET /admin/subscribers/export`
pub async fn subscribers_export(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    if let Err(resp) = rbac::require_admin_perm(&session, "Subscribers").await {
        return Ok(resp);
    }
    let rows = db::query!(
        "SELECT id, email, CAST(created_at AS CHAR) AS created_at FROM subscribers ORDER BY id DESC"
    )
    .select_as::<AdminSubRow>()
    .await?;
    let mut csv = String::from("id,email,created_at\r\n");
    for s in &rows {
        csv.push_str(&format!(
            "{},{},{}\r\n",
            s.id,
            csv_safe_cell(s.email.as_deref().unwrap_or("")),
            csv_safe_cell(s.created_at.as_deref().unwrap_or("")),
        ));
    }
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"subscribers.csv\""),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        csv,
    )
        .into_response())
}

/// `GET /admin/profile`
pub async fn admin_profile(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let avatar_html = match admin.image.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(img) => format!(
            "<img src=\"/assets/admin/img/propics/{}\" alt=\"\" style=\"height:64px;width:64px;border-radius:50%;object-fit:cover;margin-bottom:10px\">",
            esc(img)
        ),
        None => String::new(),
    };
    let body = format!(
        r#"<div class="card" style="max-width:680px">
  <h3>My Admin Profile</h3>
  {avatar_html}
  <form method="post" action="/admin/profile" enctype="multipart/form-data">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>First Name *</label><input name="first_name" value="{fnm}" required></div>
      <div class="field"><label>Last Name *</label><input name="last_name" value="{lnm}" required></div>
      <div class="field"><label>Username *</label><input name="username" value="{unm}" required></div>
      <div class="field"><label>Email *</label><input type="email" name="email" value="{eml}" required></div>
      <div class="field"><label>Profile Avatar (JPG/PNG)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
    </div>
    <h4 style="margin-top:16px">Change Password (optional)</h4>
    <div class="form-grid">
      <div class="field"><label>Current Password</label><input type="password" name="current_password"></div>
      <div class="field"><label>New Password (min 8)</label><input type="password" name="new_password" minlength="8"></div>
      <div class="field"><label>Confirm New Password</label><input type="password" name="password_confirmation" minlength="8"></div>
    </div>
    <button class="btn" type="submit">Update Profile</button>
  </form>
</div>"#,
        csrf = esc(&csrf),
        fnm = esc(&admin.first_name.clone().unwrap_or_default()),
        lnm = esc(&admin.last_name.clone().unwrap_or_default()),
        unm = esc(&admin.username.clone().unwrap_or_default()),
        eml = esc(&admin.email.clone().unwrap_or_default()),
    );
    let nav = admin_nav_filtered("profile", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "My Profile",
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

/// `POST /admin/profile`
pub async fn admin_profile_update(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let (admin, _) = match require_admin_perm(&session, "").await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    let aid = admin.id;
    let input = match request.validate::<AdminProfileInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid profile submission.");
            return Ok(Redirect::to("/admin/profile").into_response());
        }
    };
    let first_name = input.first_name.as_deref().unwrap_or("").trim();
    let last_name = input.last_name.as_deref().unwrap_or("").trim();
    let username = input.username.as_deref().unwrap_or("").trim();
    let email = input.email.as_deref().unwrap_or("").trim();
    if first_name.is_empty()
        || last_name.is_empty()
        || username.is_empty()
        || !helpers::is_valid_email(email)
    {
        session.flash("error", "First name, last name, username, and valid email are required.");
        return Ok(Redirect::to("/admin/profile").into_response());
    }
    let dup = db::query!(
        "SELECT COUNT(*) FROM admins WHERE id <> {aid} AND (username = {username} OR email = {email})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if dup > 0 {
        session.flash("error", "Username or email is already used by another admin.");
        return Ok(Redirect::to("/admin/profile").into_response());
    }

    let new_pw = input.new_password.as_deref().unwrap_or("");
    let cur_pw = input.current_password.as_deref().unwrap_or("");
    let conf_pw = input.password_confirmation.as_deref().unwrap_or("");
    let new_hash = if !new_pw.is_empty() {
        if new_pw.chars().count() < 8 {
            session.flash("error", "New password must be at least 8 characters.");
            return Ok(Redirect::to("/admin/profile").into_response());
        }
        if new_pw != conf_pw {
            session.flash("error", "Password confirmation does not match.");
            return Ok(Redirect::to("/admin/profile").into_response());
        }
        let valid_cur = match admin.password.as_deref() {
            Some(h) => laravel::hash::check(cur_pw, h).await,
            None => false,
        };
        if !valid_cur {
            session.flash("error", "Current password is incorrect.");
            return Ok(Redirect::to("/admin/profile").into_response());
        }
        Some(laravel::hash::make(new_pw).await?)
    } else {
        None
    };

    let new_image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/admin/img/propics",
                "adm",
                false,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(n) => {
                    if let Some(old) = admin.image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/admin/img/propics", old).await;
                    }
                    Some(n)
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/profile").into_response());
                }
            }
        } else {
            admin.image
        }
    } else {
        admin.image
    };

    if let Some(pw_hash) = new_hash {
        db::query!(
            "UPDATE admins SET first_name = {first_name}, last_name = {last_name}, username = {username}, \
             email = {email}, image = {new_image}, password = {pw_hash}, updated_at = NOW() WHERE id = {aid}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "UPDATE admins SET first_name = {first_name}, last_name = {last_name}, username = {username}, \
             email = {email}, image = {new_image}, updated_at = NOW() WHERE id = {aid}"
        )
        .update()
        .await?;
    }

    session.flash("success", "Admin profile updated.");
    Ok(Redirect::to("/admin/profile").into_response())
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

    #[test]
    fn csv_safe_cell_neutralizes_formula_prefixes_and_quotes() {
        assert_eq!(csv_safe_cell("=CMD()"), "\"'=CMD()\"");
        assert_eq!(csv_safe_cell(" +1+1"), "\"' +1+1\"");
        assert_eq!(csv_safe_cell("user@example.com"), "\"user@example.com\"");
        assert_eq!(csv_safe_cell("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn safe_receipt_filename_blocks_traversal() {
        assert_eq!(
            safe_receipt_filename(Some("rec_abc.png")),
            Some("rec_abc.png".to_string())
        );
        assert_eq!(safe_receipt_filename(Some("../etc/passwd")), None);
        assert_eq!(safe_receipt_filename(Some("sub/a.png")), None);
        assert_eq!(safe_receipt_filename(Some("")), None);
    }
}
