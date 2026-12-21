//! Additional SaaS modules (SSR, zero Node/React dependency):
//! - User Contact Messages inbox: `GET /user/messages`, `POST /user/messages/{id}/delete`
//! - Admin Email Templates editor: `GET /admin/mail-templates`, `POST /admin/mail-templates/{id}/update`
//! - Admin Offline Gateways list/toggle: `GET /admin/offline-gateways`, `POST /admin/offline-gateways/{id}/toggle`
//! - Admin Useful Links CRUD: `GET /admin/ulinks`, `POST /admin/ulinks/store`, `POST /admin/ulinks/{id}/delete`
//! - Tenant Microsite subpages: `GET /{username}/services`, `GET /{username}/portfolios`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::http::handlers::microsite::is_reserved_slug;
use crate::support::ssr::{esc, html_response, render_panel, NavItem, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
}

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
struct ContactMsgRow {
    id: i64,
    fullname: Option<String>,
    email: Option<String>,
    subject: Option<String>,
    message: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct MailTplRow {
    id: i64,
    email_type: Option<String>,
    email_subject: Option<String>,
    email_body: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct OfflineGwRow {
    id: i64,
    name: Option<String>,
    status: i64,
    is_receipt: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UlinkRow {
    id: i64,
    name: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ServiceItem {
    name: Option<String>,
    content: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PortfolioItem {
    title: Option<String>,
    image: Option<String>,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, first_name, last_name FROM users WHERE id = {uid} LIMIT 1")
        .select_one_as::<SessionUserRow>().await.ok().flatten();
    match row {
        Some(u) => Ok(u),
        None => {
            session.forget("user_id");
            Err(Redirect::to(&format!("{}/login", site.base_url())).into_response())
        }
    }
}

async fn require_admin(session: &Session, site: &Site) -> Result<AdminSessionRow, Response> {
    let Some(aid) = session.get::<i64>("admin_id") else {
        return Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, username, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>().await.ok().flatten();
    match row {
        Some(a) if a.status == 1 => Ok(a),
        _ => {
            session.forget("admin_id");
            Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response())
        }
    }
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

async fn default_lang_id() -> i64 {
    db::query!("SELECT id FROM languages WHERE is_default = 1 LIMIT 1")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0)
}

// ---------- User Contact Messages Inbox ----------

pub async fn user_messages_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, fullname, email, subject, CAST(message AS CHAR) AS message \
         FROM user_contact_messages WHERE user_id = {uid} ORDER BY id DESC LIMIT 100"
    ).select_as::<ContactMsgRow>().await.unwrap_or_default();
    let mut html = String::new();
    for m in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/user/messages/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            esc(&m.fullname.clone().unwrap_or_default()),
            esc(&m.email.clone().unwrap_or_default()),
            esc(&m.subject.clone().unwrap_or_default()),
            esc(&m.message.clone().unwrap_or_default()),
            m.id,
            esc(&csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"5\">Inbox is empty.</td></tr>"); }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>From</th><th>Email</th><th>Subject</th><th>Message</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: false },
        NavItem { label: "Messages", href: "/user/messages", active: true },
        NavItem { label: "Appointments", href: "/user/appointments", active: false },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ];
    let uname = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    Ok(render_panel(&PanelPage {
        title: "Messages", brand: &brand, user_name: uname.trim(), rtl: false,
        base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn user_messages_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let _ = db::query!("DELETE FROM user_contact_messages WHERE id = {id} AND user_id = {uid}").delete().await;
    session.flash("success", "Message deleted.");
    Ok(Redirect::to("/user/messages").into_response())
}

// ---------- Admin Email Templates ----------

pub async fn admin_mail_templates(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, email_type, email_subject, CAST(email_body AS CHAR) AS email_body FROM email_templates ORDER BY id ASC"
    ).select_as::<MailTplRow>().await?;
    let mut cards = String::new();
    for t in &rows {
        cards.push_str(&format!(
            r#"<div class="card"><h3>{etype}</h3>
<form method="post" action="/admin/mail-templates/{id}/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Subject</label><input name="email_subject" value="{subj}" required></div>
  <div class="field"><label>Body (HTML)</label><textarea name="email_body" rows="4" required>{body}</textarea></div>
  <button class="btn" type="submit">Save Template</button>
</form></div>"#,
            etype = esc(&t.email_type.clone().unwrap_or_default()),
            id = t.id,
            csrf = esc(&csrf),
            subj = esc(&t.email_subject.clone().unwrap_or_default()),
            body = esc(&t.email_body.clone().unwrap_or_default()),
        ));
    }
    let nav = vec![
        NavItem { label: "Dashboard", href: "/admin/dashboard", active: false },
        NavItem { label: "Email Templates", href: "/admin/mail-templates", active: true },
        NavItem { label: "Offline Gateways", href: "/admin/offline-gateways", active: false },
        NavItem { label: "Useful Links", href: "/admin/ulinks", active: false },
        NavItem { label: "Logout", href: "/admin/logout", active: false },
    ];
    Ok(render_panel(&PanelPage {
        title: "Email Templates", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &cards,
    }))
}

pub async fn admin_mail_templates_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let subj = f.get("email_subject").map(|s| s.trim()).unwrap_or("");
    let body = f.get("email_body").map(|s| s.trim()).unwrap_or("");
    if subj.is_empty() || body.is_empty() {
        session.flash("error", "Subject and body are required.");
        return Ok(Redirect::to("/admin/mail-templates").into_response());
    }
    db::query!("UPDATE email_templates SET email_subject = {subj}, email_body = {body} WHERE id = {id}")
        .update().await?;
    session.flash("success", "Email template updated.");
    Ok(Redirect::to("/admin/mail-templates").into_response())
}

// ---------- Admin Offline Gateways ----------

pub async fn admin_offline_gateways(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, status, is_receipt FROM offline_gateways ORDER BY id ASC")
        .select_as::<OfflineGwRow>().await?;
    let mut html = String::new();
    for g in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/offline-gateways/{}/toggle\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Toggle</button></form></td></tr>",
            g.id, esc(&g.name.clone().unwrap_or_default()),
            if g.is_receipt == 1 { "Required" } else { "Optional" },
            if g.status == 1 { "<span class=\"badge badge-ok\">Enabled</span>" } else { "<span class=\"badge badge-warn\">Disabled</span>" },
            g.id, esc(&csrf),
        ));
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Name</th><th>Receipt</th><th>Status</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/admin/dashboard", active: false },
        NavItem { label: "Email Templates", href: "/admin/mail-templates", active: false },
        NavItem { label: "Offline Gateways", href: "/admin/offline-gateways", active: true },
        NavItem { label: "Useful Links", href: "/admin/ulinks", active: false },
        NavItem { label: "Logout", href: "/admin/logout", active: false },
    ];
    Ok(render_panel(&PanelPage {
        title: "Offline Gateways", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn admin_offline_gateways_toggle(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("UPDATE offline_gateways SET status = IF(status = 1, 0, 1) WHERE id = {id}")
        .update().await?;
    session.flash("success", "Offline gateway status toggled.");
    Ok(Redirect::to("/admin/offline-gateways").into_response())
}

// ---------- Admin Useful Links ----------

pub async fn admin_ulinks_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, url FROM ulinks ORDER BY id DESC LIMIT 100")
        .select_as::<UlinkRow>().await?;
    let mut html = String::new();
    for u in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/ulinks/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            u.id, esc(&u.name.clone().unwrap_or_default()), esc(&u.url.clone().unwrap_or_default()),
            u.id, esc(&csrf),
        ));
    }
    let body = format!(
        r#"<div class="card"><h3>Add Useful Link</h3>
<form method="post" action="/admin/ulinks/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Label *</label><input name="name" required></div>
  <div class="field"><label>URL *</label><input type="url" name="url" required></div>
</div><button class="btn" type="submit">Add Link</button></form></div>
<div class="card"><table><thead><tr><th>#</th><th>Label</th><th>URL</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/admin/dashboard", active: false },
        NavItem { label: "Email Templates", href: "/admin/mail-templates", active: false },
        NavItem { label: "Offline Gateways", href: "/admin/offline-gateways", active: false },
        NavItem { label: "Useful Links", href: "/admin/ulinks", active: true },
        NavItem { label: "Logout", href: "/admin/logout", active: false },
    ];
    Ok(render_panel(&PanelPage {
        title: "Useful Links", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn admin_ulinks_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let url = f.get("url").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() || url.is_empty() {
        session.flash("error", "Name and URL are required.");
        return Ok(Redirect::to("/admin/ulinks").into_response());
    }
    db::query!("INSERT INTO ulinks (language_id, name, url) VALUES ({lid}, {name}, {url})")
        .insert().await?;
    session.flash("success", "Useful link added.");
    Ok(Redirect::to("/admin/ulinks").into_response())
}

pub async fn admin_ulinks_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM ulinks WHERE id = {id}").delete().await?;
    session.flash("success", "Useful link deleted.");
    Ok(Redirect::to("/admin/ulinks").into_response())
}

// ---------- Tenant Microsite Services & Portfolios ----------

async fn tenant_id_by_username(username: &str) -> laravel::Result<Option<i64>> {
    if is_reserved_slug(username) {
        return Ok(None);
    }
    db::query!("SELECT id FROM users WHERE username = {username} AND status = 1 AND online_status = 1 LIMIT 1")
        .scalar::<i64>().await
}

pub async fn microsite_services(Params(username): Params<String>) -> laravel::Result<Response> {
    let Some(uid) = tenant_id_by_username(&username).await? else {
        return Err(laravel::abort(404));
    };
    let rows = db::query!(
        "SELECT name, CAST(content AS CHAR) AS content FROM user_services WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<ServiceItem>().await?;
    let mut cards = String::new();
    for s in &rows {
        cards.push_str(&format!(
            "<div class=\"card\"><h3>{}</h3><p>{}</p></div>",
            esc(&s.name.clone().unwrap_or_default()),
            esc(&s.content.clone().unwrap_or_default()),
        ));
    }
    if cards.is_empty() { cards.push_str("<p>No services listed yet.</p>"); }
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{u} — Services</title><style>body{{margin:0;font-family:system-ui,sans-serif;background:#f8fafc}}.wrap{{max-width:960px;margin:0 auto;padding:32px 20px}}.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}}.card{{background:#fff;border:1px solid #e2e8f0;border-radius:12px;padding:18px}}a{{color:#007bff;text-decoration:none}}</style></head>
<body><main class="wrap"><p><a href="/{u}">&larr; Back to profile</a></p><h1>Services</h1><div class="grid">{cards}</div></main></body></html>"#,
        u = esc(&username),
    );
    Ok(html_response(html))
}

pub async fn microsite_portfolios(Params(username): Params<String>) -> laravel::Result<Response> {
    let Some(uid) = tenant_id_by_username(&username).await? else {
        return Err(laravel::abort(404));
    };
    let rows = db::query!(
        "SELECT title, image FROM user_portfolios WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<PortfolioItem>().await?;
    let mut cards = String::new();
    for p in &rows {
        let img = p.image.as_deref().unwrap_or("");
        let tag = if img.is_empty() {
            String::new()
        } else {
            format!("<img src=\"/assets/front/img/user/portfolios/{}\" alt=\"\">", esc(img))
        };
        cards.push_str(&format!(
            "<div class=\"card\">{}<h3>{}</h3></div>",
            tag,
            esc(&p.title.clone().unwrap_or_default()),
        ));
    }
    if cards.is_empty() { cards.push_str("<p>No portfolio items yet.</p>"); }
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{u} — Portfolios</title><style>body{{margin:0;font-family:system-ui,sans-serif;background:#f8fafc}}.wrap{{max-width:960px;margin:0 auto;padding:32px 20px}}.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}}.card{{background:#fff;border:1px solid #e2e8f0;border-radius:12px;padding:18px}}.card img{{width:100%;height:170px;object-fit:cover;border-radius:8px;margin-bottom:8px}}a{{color:#007bff;text-decoration:none}}</style></head>
<body><main class="wrap"><p><a href="/{u}">&larr; Back to profile</a></p><h1>Portfolios</h1><div class="grid">{cards}</div></main></body></html>"#,
        u = esc(&username),
    );
    Ok(html_response(html))
}
