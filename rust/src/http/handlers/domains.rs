//! Custom Domains (User & Admin) and Admin Social Links (SSR).

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::ssr::{esc, render_panel, NavItem, PanelPage};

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
struct DomainRow {
    id: i64,
    user_id: i64,
    requested_domain: Option<String>,
    current_domain: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SocialRow {
    id: i64,
    icon: Option<String>,
    url: Option<String>,
    serial_number: i64,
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

pub fn normalize_domain(raw: &str) -> Option<String> {
    let cleaned = raw
        .trim()
        .to_lowercase()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    if cleaned.is_empty() || !cleaned.contains('.') || cleaned.contains(' ') {
        None
    } else {
        Some(cleaned)
    }
}

fn domain_badge(status: i64) -> &'static str {
    match status {
        1 => "<span class=\"badge badge-ok\">Connected</span>",
        0 => "<span class=\"badge badge-warn\">Pending</span>",
        _ => "<span class=\"badge badge-err\">Rejected</span>",
    }
}

/// `GET /user/domains`
pub async fn user_domains_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, user_id, requested_domain, current_domain, status FROM user_custom_domains WHERE user_id = {uid} ORDER BY id DESC"
    ).select_as::<DomainRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.requested_domain.clone().unwrap_or_default()),
            esc(&r.current_domain.clone().unwrap_or_default()),
            domain_badge(r.status),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"3\">No custom domain requests yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Request Custom Domain</h3>
<form method="post" action="/user/domains/request"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Domain (e.g. portfolio.example.com)</label><input name="custom_domain" required></div>
  <button class="btn" type="submit">Submit Request</button>
</form></div>
<div class="card"><table><thead><tr><th>Requested</th><th>Current</th><th>Status</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: false },
        NavItem { label: "Custom Domain", href: "/user/domains", active: true },
        NavItem { label: "Site Settings", href: "/user/basic-settings", active: false },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ];
    let uname = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    Ok(render_panel(&PanelPage {
        title: "Custom Domain", brand: &brand, user_name: uname.trim(), rtl: false,
        base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

/// `POST /user/domains/request`
pub async fn user_domains_request(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let Some(domain) = f.get("custom_domain").and_then(|s| normalize_domain(s)) else {
        session.flash("error", "Please enter a valid domain name.");
        return Ok(Redirect::to("/user/domains").into_response());
    };
    db::query!(
        "INSERT INTO user_custom_domains (user_id, requested_domain, status, created_at, updated_at) \
         VALUES ({uid}, {domain}, 0, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Custom domain request submitted.");
    Ok(Redirect::to("/user/domains").into_response())
}

/// `GET /admin/domains`
pub async fn admin_domains_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, user_id, requested_domain, current_domain, status FROM user_custom_domains ORDER BY id DESC LIMIT 100"
    ).select_as::<DomainRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>User #{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/domains/{}/status\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\">\
             <select name=\"status\"><option value=\"0\">Pending</option><option value=\"1\">Connected</option><option value=\"2\">Rejected</option></select>\
             <button class=\"btn btn-outline\" type=\"submit\">Save</button></form></td></tr>",
            r.id, r.user_id, esc(&r.requested_domain.clone().unwrap_or_default()),
            domain_badge(r.status), r.id, esc(&csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"5\">No domain requests.</td></tr>"); }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>User</th><th>Requested</th><th>Status</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/admin/dashboard", active: false },
        NavItem { label: "Domains", href: "/admin/domains", active: true },
        NavItem { label: "Socials", href: "/admin/socials", active: false },
        NavItem { label: "Logout", href: "/admin/logout", active: false },
    ];
    Ok(render_panel(&PanelPage {
        title: "Custom Domains", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

/// `POST /admin/domains/{id}/status`
pub async fn admin_domains_status(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let st: i64 = f.get("status").and_then(|s| s.parse().ok()).unwrap_or(0).clamp(0, 2);
    if st == 1 {
        db::query!("UPDATE user_custom_domains SET status = 1, current_domain = requested_domain, updated_at = NOW() WHERE id = {id}")
            .update().await?;
    } else {
        db::query!("UPDATE user_custom_domains SET status = {st}, updated_at = NOW() WHERE id = {id}")
            .update().await?;
    }
    session.flash("success", "Domain status updated.");
    Ok(Redirect::to("/admin/domains").into_response())
}

/// `GET /admin/socials`
pub async fn admin_socials_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, icon, url, serial_number FROM socials ORDER BY serial_number ASC, id ASC")
        .select_as::<SocialRow>().await?;
    let mut html = String::new();
    for s in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/socials/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            s.id, esc(&s.icon.clone().unwrap_or_default()), esc(&s.url.clone().unwrap_or_default()),
            s.serial_number, s.id, esc(&csrf),
        ));
    }
    let body = format!(
        r#"<div class="card"><h3>Add Social Link</h3>
<form method="post" action="/admin/socials/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Icon Class *</label><input name="icon" placeholder="fab fa-telegram" required></div>
  <div class="field"><label>URL *</label><input type="url" name="url" required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Social</button></form></div>
<div class="card"><table><thead><tr><th>#</th><th>Icon</th><th>URL</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/admin/dashboard", active: false },
        NavItem { label: "Domains", href: "/admin/domains", active: false },
        NavItem { label: "Socials", href: "/admin/socials", active: true },
        NavItem { label: "Logout", href: "/admin/logout", active: false },
    ];
    Ok(render_panel(&PanelPage {
        title: "Social Links", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

/// `POST /admin/socials/store`
pub async fn admin_socials_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let icon = f.get("icon").map(|s| s.trim()).unwrap_or("");
    let url = f.get("url").map(|s| s.trim()).unwrap_or("");
    if icon.is_empty() || url.is_empty() {
        session.flash("error", "Icon and URL are required.");
        return Ok(Redirect::to("/admin/socials").into_response());
    }
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!("INSERT INTO socials (icon, url, serial_number) VALUES ({icon}, {url}, {serial})")
        .insert().await?;
    session.flash("success", "Social link added.");
    Ok(Redirect::to("/admin/socials").into_response())
}

/// `POST /admin/socials/{id}/delete`
pub async fn admin_socials_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM socials WHERE id = {id}").delete().await?;
    session.flash("success", "Social link deleted.");
    Ok(Redirect::to("/admin/socials").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_domain_strips_scheme_and_rejects_invalid() {
        assert_eq!(normalize_domain("https://Example.COM/"), Some("example.com".to_string()));
        assert_eq!(normalize_domain("http://sub.site.ir"), Some("sub.site.ir".to_string()));
        assert_eq!(normalize_domain("not a domain"), None);
        assert_eq!(normalize_domain("localhost"), None);
    }
}
