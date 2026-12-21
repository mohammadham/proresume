//! Additional Admin Panel CRUD modules (SSR, zero Node/React dependency).
//!
//! Protected by `admin_id` session auth:
//! - Packages mutations: `POST /admin/packages/store`, toggle, delete
//! - Blogs: `GET /admin/blogs`, `POST /admin/blogs/store`, `POST /admin/blogs/{id}/delete`
//! - Basic Settings: `GET /admin/basic-settings`, `POST /admin/basic-settings/update`
//! - Menu Builder: `GET /admin/menus`, `POST /admin/menus/update`
//! - Roles & Admins: `GET /admin/roles`, `GET /admin/admins`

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
    footer_text: Option<String>,
    copyright_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BlogRow {
    id: i64,
    title: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct RoleRow {
    id: i64,
    name: Option<String>,
    permissions: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminListRow {
    id: i64,
    username: Option<String>,
    email: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SeoRow {
    id: i64,
    language_id: i64,
    home_meta_keywords: Option<String>,
    home_meta_description: Option<String>,
    pricing_meta_keywords: Option<String>,
    pricing_meta_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PopupListRow {
    id: i64,
    name: Option<String>,
    popup_type: i64,
    status: i64,
    delay: i64,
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
    let b = db::query!("SELECT website_title, base_color, footer_text, CAST(copyright_text AS CHAR) AS copyright_text FROM basic_settings ORDER BY id ASC LIMIT 1")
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
        NavItem { label: "Blogs", href: "/admin/blogs", active: active == "blogs" },
        NavItem { label: "Pages", href: "/admin/pages", active: active == "pages" },
        NavItem { label: "FAQs", href: "/admin/faqs", active: active == "faqs" },
        NavItem { label: "Menu Builder", href: "/admin/menus", active: active == "menus" },
        NavItem { label: "Site Settings", href: "/admin/basic-settings", active: active == "settings" },
        NavItem { label: "Roles", href: "/admin/roles", active: active == "roles" },
        NavItem { label: "Admins", href: "/admin/admins", active: active == "admins" },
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

pub fn validate_menu_json(raw: &str) -> Result<(), String> {
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(serde_json::Value::Array(_)) => Ok(()),
        _ => Err("Menu JSON must be a valid JSON array.".to_string()),
    }
}

// ---------- Packages mutations ----------

pub async fn package_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() {
        session.flash("error", "Package title is required.");
        return Ok(Redirect::to("/admin/packages").into_response());
    }
    let price: f64 = f.get("price").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0).max(0.0);
    let term = f.get("term").map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("monthly");
    let slug = slugify(title);
    db::query!(
        "INSERT INTO packages (title, slug, price, term, status, featured, is_trial, trial_days, features, created_at, updated_at) \
         VALUES ({title}, {slug}, {price}, {term}, 1, 0, 0, 0, '[]', NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Package created.");
    Ok(Redirect::to("/admin/packages").into_response())
}

pub async fn package_toggle(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("UPDATE packages SET status = IF(status = 1, 0, 1), updated_at = NOW() WHERE id = {id}")
        .update().await?;
    session.flash("success", "Package status updated.");
    Ok(Redirect::to("/admin/packages").into_response())
}

pub async fn package_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM packages WHERE id = {id}").delete().await?;
    session.flash("success", "Package deleted.");
    Ok(Redirect::to("/admin/packages").into_response())
}

// ---------- Blogs ----------

pub async fn blogs_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, title, serial_number FROM blogs ORDER BY serial_number ASC, id DESC LIMIT 100")
        .select_as::<BlogRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            r.id,
            esc(&r.title.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/admin/blogs/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No blog posts found.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Blog Post</h3>
<form method="post" action="/admin/blogs/store"><input type="hidden" name="_token" value="{csrf}">
<div class="field"><label>Title *</label><input name="title" required></div>
<div class="field"><label>Content *</label><textarea name="content" rows="4" required></textarea></div>
<button class="btn" type="submit">Publish Post</button></form></div>
<div class="card"><table><thead><tr><th>#</th><th>Title</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("blogs");
    Ok(render_panel(&PanelPage {
        title: "Blogs", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn blogs_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    let content = f.get("content").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() || content.is_empty() {
        session.flash("error", "Title and content are required.");
        return Ok(Redirect::to("/admin/blogs").into_response());
    }
    let slug = slugify(title);
    db::query!(
        "INSERT INTO blogs (language_id, title, slug, content, serial_number, created_at, updated_at) \
         VALUES ({lid}, {title}, {slug}, {content}, 1, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Blog post created.");
    Ok(Redirect::to("/admin/blogs").into_response())
}

pub async fn blogs_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM blogs WHERE id = {id}").delete().await?;
    session.flash("success", "Blog post deleted.");
    Ok(Redirect::to("/admin/blogs").into_response())
}

// ---------- Basic Settings ----------

pub async fn settings_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let csrf = session.token();
    let b = db::query!(
        "SELECT website_title, base_color, footer_text, CAST(copyright_text AS CHAR) AS copyright_text \
         FROM basic_settings ORDER BY id ASC LIMIT 1"
    ).select_one_as::<BrandRow>().await?;
    let (wtitle, bcolor, ftext, ctext) = match b {
        Some(r) => (
            r.website_title.unwrap_or_else(|| "ProResume".to_string()),
            r.base_color.unwrap_or_else(|| "007bff".to_string()),
            r.footer_text.unwrap_or_default(),
            r.copyright_text.unwrap_or_default(),
        ),
        None => ("ProResume".to_string(), "007bff".to_string(), String::new(), String::new()),
    };
    let body = format!(
        r#"<div class="card" style="max-width:680px"><h3>Site Basic Settings</h3>
<form method="post" action="/admin/basic-settings/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Website Title</label><input name="website_title" value="{wt}"></div>
  <div class="field"><label>Base Color (hex)</label><input name="base_color" value="{bc}"></div>
  <div class="field"><label>Footer Text</label><textarea name="footer_text" rows="3">{ft}</textarea></div>
  <div class="field"><label>Copyright Text (HTML allowed)</label><textarea name="copyright_text" rows="2">{ct}</textarea></div>
  <button class="btn" type="submit">Save Settings</button>
</form></div>"#,
        csrf = esc(&csrf), wt = esc(&wtitle), bc = esc(&bcolor), ft = esc(&ftext), ct = esc(&ctext),
    );
    let nav = nav_for("settings");
    Ok(render_panel(&PanelPage {
        title: "Site Settings", brand: &wtitle, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &bcolor, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn settings_update(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let wtitle = f.get("website_title").map(|s| s.trim()).unwrap_or("ProResume");
    let bcolor = f.get("base_color").map(|s| s.trim().trim_start_matches('#')).filter(|s| !s.is_empty()).unwrap_or("007bff");
    let ftext = f.get("footer_text").map(|s| s.trim()).unwrap_or("");
    let ctext = f.get("copyright_text").map(|s| s.trim()).unwrap_or("");
    db::query!(
        "UPDATE basic_settings SET website_title = {wtitle}, base_color = {bcolor}, footer_text = {ftext}, copyright_text = {ctext}"
    ).update().await?;
    session.flash("success", "Site settings updated.");
    Ok(Redirect::to("/admin/basic-settings").into_response())
}

// ---------- Menu Builder ----------

pub async fn menus_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let lid = default_lang_id().await;
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let raw = db::query!("SELECT CAST(menus AS CHAR) AS menus FROM menus WHERE language_id = {lid} LIMIT 1")
        .scalar::<String>().await?.unwrap_or_else(|| "[]".to_string());
    let body = format!(
        r#"<div class="card"><h3>Menu Builder (Default Language JSON)</h3>
<form method="post" action="/admin/menus/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Menus JSON Array</label><textarea name="menus" rows="16" style="font-family:monospace">{raw}</textarea></div>
  <button class="btn" type="submit">Save Menu</button>
</form></div>"#,
        csrf = esc(&csrf),
        raw = esc(&raw),
    );
    let nav = nav_for("menus");
    Ok(render_panel(&PanelPage {
        title: "Menu Builder", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn menus_update(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let raw = f.get("menus").map(|s| s.trim()).unwrap_or("[]");
    if let Err(msg) = validate_menu_json(raw) {
        session.flash("error", msg);
        return Ok(Redirect::to("/admin/menus").into_response());
    }
    let exists = db::query!("SELECT COUNT(*) FROM menus WHERE language_id = {lid}")
        .scalar::<i64>().await?.unwrap_or(0);
    if exists > 0 {
        db::query!("UPDATE menus SET menus = {raw} WHERE language_id = {lid}").update().await?;
    } else {
        db::query!("INSERT INTO menus (language_id, menus) VALUES ({lid}, {raw})").insert().await?;
    }
    session.flash("success", "Menu updated.");
    Ok(Redirect::to("/admin/menus").into_response())
}

// ---------- Roles & Admins ----------

pub async fn roles_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let rows = db::query!("SELECT id, name, CAST(permissions AS CHAR) AS permissions FROM roles ORDER BY id ASC")
        .select_as::<RoleRow>().await?;
    let mut html = String::new();
    for r in &rows {
        let count = r.permissions.as_deref()
            .and_then(|s| serde_json::from_str::<Vec<serde_json::Value>>(s).ok())
            .map(|v| v.len())
            .unwrap_or(0);
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{} permissions</td></tr>",
            r.id,
            esc(&r.name.clone().unwrap_or_default()),
            count,
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"3\">No roles found.</td></tr>"); }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Role</th><th>Permissions</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = nav_for("roles");
    Ok(render_panel(&PanelPage {
        title: "Roles", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &session.token(),
        flash_success: None, flash_error: None, nav: &nav, body: &body,
    }))
}

pub async fn admins_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let rows = db::query!("SELECT id, username, email, status FROM admins ORDER BY id ASC")
        .select_as::<AdminListRow>().await?;
    let mut html = String::new();
    for a in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            a.id,
            esc(&a.username.clone().unwrap_or_default()),
            esc(&a.email.clone().unwrap_or_default()),
            if a.status == 1 { "<span class=\"badge badge-ok\">Active</span>" } else { "<span class=\"badge badge-err\">Disabled</span>" },
        ));
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Username</th><th>Email</th><th>Status</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = nav_for("admins");
    Ok(render_panel(&PanelPage {
        title: "Admins", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &session.token(),
        flash_success: None, flash_error: None, nav: &nav, body: &body,
    }))
}

// ---------- SEO & Popups ----------

pub async fn seo_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let lid = default_lang_id().await;
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let row = db::query!(
        "SELECT id, language_id, home_meta_keywords, home_meta_description, pricing_meta_keywords, pricing_meta_description \
         FROM seos WHERE language_id = {lid} LIMIT 1"
    ).select_one_as::<SeoRow>().await?;
    let (hk, hd, pk, pd) = match row {
        Some(r) => (
            r.home_meta_keywords.unwrap_or_default(),
            r.home_meta_description.unwrap_or_default(),
            r.pricing_meta_keywords.unwrap_or_default(),
            r.pricing_meta_description.unwrap_or_default(),
        ),
        None => (String::new(), String::new(), String::new(), String::new()),
    };
    let body = format!(
        r#"<div class="card" style="max-width:720px"><h3>SEO Settings (Default Language)</h3>
<form method="post" action="/admin/seo/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Home Meta Keywords</label><input name="home_meta_keywords" value="{hk}"></div>
  <div class="field"><label>Home Meta Description</label><textarea name="home_meta_description" rows="2">{hd}</textarea></div>
  <div class="field"><label>Pricing Meta Keywords</label><input name="pricing_meta_keywords" value="{pk}"></div>
  <div class="field"><label>Pricing Meta Description</label><textarea name="pricing_meta_description" rows="2">{pd}</textarea></div>
  <button class="btn" type="submit">Save SEO</button>
</form></div>"#,
        csrf = esc(&csrf), hk = esc(&hk), hd = esc(&hd), pk = esc(&pk), pd = esc(&pd),
    );
    let nav = nav_for("seo");
    Ok(render_panel(&PanelPage {
        title: "SEO Settings", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn seo_update(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let hk = f.get("home_meta_keywords").map(|s| s.trim()).unwrap_or("");
    let hd = f.get("home_meta_description").map(|s| s.trim()).unwrap_or("");
    let pk = f.get("pricing_meta_keywords").map(|s| s.trim()).unwrap_or("");
    let pd = f.get("pricing_meta_description").map(|s| s.trim()).unwrap_or("");
    let exists = db::query!("SELECT COUNT(*) FROM seos WHERE language_id = {lid}")
        .scalar::<i64>().await?.unwrap_or(0);
    if exists > 0 {
        db::query!(
            "UPDATE seos SET home_meta_keywords = {hk}, home_meta_description = {hd}, \
             pricing_meta_keywords = {pk}, pricing_meta_description = {pd} WHERE language_id = {lid}"
        ).update().await?;
    } else {
        db::query!(
            "INSERT INTO seos (language_id, home_meta_keywords, home_meta_description, pricing_meta_keywords, pricing_meta_description) \
             VALUES ({lid}, {hk}, {hd}, {pk}, {pd})"
        ).insert().await?;
    }
    session.flash("success", "SEO settings saved.");
    Ok(Redirect::to("/admin/seo").into_response())
}

pub async fn popups_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, type AS popup_type, status, delay FROM popups ORDER BY id DESC LIMIT 100")
        .select_as::<PopupListRow>().await?;
    let mut html = String::new();
    for p in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}ms</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/popups/{}/toggle\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\">\
             <button class=\"btn btn-outline\" type=\"submit\">Toggle</button></form></td></tr>",
            p.id,
            esc(&p.name.clone().unwrap_or_default()),
            p.popup_type,
            p.delay,
            if p.status == 1 { "<span class=\"badge badge-ok\">Active</span>" } else { "<span class=\"badge badge-warn\">Inactive</span>" },
            p.id,
            esc(&csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"6\">No popups found.</td></tr>"); }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Name</th><th>Type</th><th>Delay</th><th>Status</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = nav_for("popups");
    Ok(render_panel(&PanelPage {
        title: "Announcement Popups", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn popup_toggle(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("UPDATE popups SET status = IF(status = 1, 0, 1) WHERE id = {id}")
        .update().await?;
    session.flash("success", "Popup status toggled.");
    Ok(Redirect::to("/admin/popups").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_menu_json_requires_valid_array() {
        assert!(validate_menu_json(r#"[{"text":"Home","type":"home"}]"#).is_ok());
        assert!(validate_menu_json(r#"{"not":"array"}"#).is_err());
        assert!(validate_menu_json("broken").is_err());
    }
}
