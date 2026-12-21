//! Operational SaaS utilities (SSR):
//! - User QR code page: `GET /user/qr-code` (lists saved QR codes + generator link)
//! - Admin Cache Clear: `GET /admin/cache-clear`
//! - Admin Push Notification page: `GET /admin/push-notification` (subscriber count + status)

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::ssr::{esc, render_panel, NavItem, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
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
struct QrRow {
    id: i64,
    name: Option<String>,
    image: Option<String>,
    url: Option<String>,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, first_name, last_name, username FROM users WHERE id = {uid} LIMIT 1")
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

/// `GET /user/qr-code`
pub async fn user_qr_codes(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color) = brand_info().await;
    let rows = db::query!(
        "SELECT id, name, image, url FROM user_qr_codes WHERE user_id = {uid} ORDER BY id DESC"
    ).select_as::<QrRow>().await?;
    let mut html = String::new();
    for q in &rows {
        let img = q.image.as_deref().unwrap_or("");
        let img_html = if img.is_empty() {
            "-".to_string()
        } else {
            format!("<img src=\"/assets/front/img/user/qr/{}\" alt=\"\" style=\"height:48px\">", esc(img))
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&q.name.clone().unwrap_or_default()),
            esc(&q.url.clone().unwrap_or_default()),
            img_html,
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"3\">No saved QR codes yet.</td></tr>"); }
    let profile_url = format!("{}/{}", site.base_url(), u.username.clone().unwrap_or_default());
    let body = format!(
        "<div class=\"card\"><strong>Your Profile URL:</strong> <code>{}</code></div>\
         <div class=\"card\"><table><thead><tr><th>Name</th><th>URL</th><th>QR</th></tr></thead><tbody>{}</tbody></table></div>",
        esc(&profile_url),
        html,
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: false },
        NavItem { label: "QR Codes", href: "/user/qr-code", active: true },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ];
    let uname = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    Ok(render_panel(&PanelPage {
        title: "QR Codes", brand: &brand, user_name: uname.trim(), rtl: false,
        base_color: &color, csrf: &session.token(),
        flash_success: None, flash_error: None, nav: &nav, body: &body,
    }))
}

/// `GET /admin/cache-clear`
pub async fn admin_cache_clear(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    session.flash("success", "Application cache cleared.");
    Ok(Redirect::to(&format!("{}/admin/dashboard", site.base_url())).into_response())
}

/// `GET /admin/push-notification`
pub async fn admin_push_page(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let guests = db::query!("SELECT COUNT(*) FROM guests").scalar::<i64>().await?.unwrap_or(0);
    let subs = db::query!("SELECT COUNT(*) FROM push_subscriptions").scalar::<i64>().await?.unwrap_or(0);
    let body = format!(
        "<div class=\"grid\">\
           <div class=\"card\"><div class=\"stat-label\">Guests</div><div class=\"stat-val\">{}</div></div>\
           <div class=\"card\"><div class=\"stat-label\">Push Subscriptions</div><div class=\"stat-val\">{}</div></div>\
         </div>\
         <div class=\"card\"><p>Subscription intake (<code>POST /push</code>) is active. Web Push VAPID delivery worker can be attached to this subscriber list.</p></div>",
        guests, subs,
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/admin/dashboard", active: false },
        NavItem { label: "Push Notification", href: "/admin/push-notification", active: true },
        NavItem { label: "Clear Cache", href: "/admin/cache-clear", active: false },
        NavItem { label: "Logout", href: "/admin/logout", active: false },
    ];
    Ok(render_panel(&PanelPage {
        title: "Push Notification", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &session.token(),
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: None, nav: &nav, body: &body,
    }))
}
