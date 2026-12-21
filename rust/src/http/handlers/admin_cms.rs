//! Admin Homepage CMS & Language Management (SSR, zero Node/React dependency):
//! - Languages: `POST /admin/languages/store`, `POST /admin/languages/{id}/default`
//! - Features: `GET /admin/features`, `POST /admin/features/store`, `POST /admin/features/{id}/delete`
//! - Testimonials: `GET /admin/testimonials`, `POST /admin/testimonials/{id}/delete`
//! - Partners: `GET /admin/partners`, `POST /admin/partners/{id}/delete`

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
struct FeatureRow {
    id: i64,
    title: Option<String>,
    icon: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TestimonialRow {
    id: i64,
    name: Option<String>,
    rank: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PartnerRow {
    id: i64,
    image: Option<String>,
    url: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ProcessRow {
    id: i64,
    title: Option<String>,
    icon: Option<String>,
    serial_number: i64,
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

fn delete_btn(action: &str, csrf: &str) -> String {
    format!(
        "<form method=\"post\" action=\"{}\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form>",
        esc(action),
        esc(csrf),
    )
}

fn nav_for(active: &str) -> Vec<NavItem<'static>> {
    vec![
        NavItem { label: "Dashboard", href: "/admin/dashboard", active: false },
        NavItem { label: "Features", href: "/admin/features", active: active == "features" },
        NavItem { label: "Testimonials", href: "/admin/testimonials", active: active == "testimonials" },
        NavItem { label: "Partners", href: "/admin/partners", active: active == "partners" },
        NavItem { label: "Languages", href: "/admin/languages", active: active == "languages" },
        NavItem { label: "Logout", href: "/admin/logout", active: false },
    ]
}

// ---------- Languages mutations ----------

pub async fn languages_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let code = f.get("code").map(|s| s.trim().to_lowercase()).unwrap_or_default();
    let rtl: i64 = if f.get("rtl").map(|s| s == "1").unwrap_or(false) { 1 } else { 0 };
    if name.is_empty() || code.is_empty() {
        session.flash("error", "Language name and code are required.");
        return Ok(Redirect::to("/admin/languages").into_response());
    }
    db::query!("INSERT INTO languages (name, code, rtl, is_default, created_at, updated_at) VALUES ({name}, {code}, {rtl}, 0, NOW(), NOW())")
        .insert().await?;
    session.flash("success", "Language added.");
    Ok(Redirect::to("/admin/languages").into_response())
}

pub async fn languages_default(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("UPDATE languages SET is_default = 0").update().await?;
    db::query!("UPDATE languages SET is_default = 1 WHERE id = {id}").update().await?;
    session.flash("success", "Default language updated.");
    Ok(Redirect::to("/admin/languages").into_response())
}

// ---------- Features ----------

pub async fn features_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, title, icon, serial_number FROM features ORDER BY serial_number ASC, id DESC")
        .select_as::<FeatureRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td></tr>",
            r.id,
            esc(&r.title.clone().unwrap_or_default()),
            esc(&r.icon.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/admin/features/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"5\">No features found.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Feature</h3>
<form method="post" action="/admin/features/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Icon Class</label><input name="icon" placeholder="fal fa-rocket"></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Text</label><textarea name="text" rows="2"></textarea></div>
<button class="btn" type="submit">Add Feature</button></form></div>
<div class="card"><table><thead><tr><th>#</th><th>Title</th><th>Icon</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("features");
    Ok(render_panel(&PanelPage {
        title: "Features", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn features_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() {
        session.flash("error", "Title is required.");
        return Ok(Redirect::to("/admin/features").into_response());
    }
    let icon = f.get("icon").map(|s| s.trim()).unwrap_or("fal fa-star");
    let text = f.get("text").map(|s| s.trim()).unwrap_or("");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!("INSERT INTO features (language_id, icon, title, text, serial_number) VALUES ({lid}, {icon}, {title}, {text}, {serial})")
        .insert().await?;
    session.flash("success", "Feature added.");
    Ok(Redirect::to("/admin/features").into_response())
}

pub async fn features_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM features WHERE id = {id}").delete().await?;
    session.flash("success", "Feature deleted.");
    Ok(Redirect::to("/admin/features").into_response())
}

// ---------- Testimonials ----------

pub async fn testimonials_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, rank, serial_number FROM testimonials ORDER BY serial_number ASC, id DESC")
        .select_as::<TestimonialRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            r.id,
            esc(&r.name.clone().unwrap_or_default()),
            esc(&r.rank.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/admin/testimonials/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"5\">No testimonials found.</td></tr>"); }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Name</th><th>Rank</th><th>Order</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = nav_for("testimonials");
    Ok(render_panel(&PanelPage {
        title: "Testimonials", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn testimonials_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM testimonials WHERE id = {id}").delete().await?;
    session.flash("success", "Testimonial deleted.");
    Ok(Redirect::to("/admin/testimonials").into_response())
}

// ---------- Partners ----------

pub async fn partners_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, image, url, serial_number FROM partners ORDER BY serial_number ASC, id DESC")
        .select_as::<PartnerRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            r.id,
            esc(&r.image.clone().unwrap_or_default()),
            esc(&r.url.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/admin/partners/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"5\">No partners found.</td></tr>"); }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Image</th><th>URL</th><th>Order</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = nav_for("partners");
    Ok(render_panel(&PanelPage {
        title: "Partners", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn partners_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM partners WHERE id = {id}").delete().await?;
    session.flash("success", "Partner deleted.");
    Ok(Redirect::to("/admin/partners").into_response())
}

// ---------- Work Processes ----------

pub async fn processes_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, title, icon, serial_number FROM processes ORDER BY serial_number ASC, id DESC")
        .select_as::<ProcessRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td></tr>",
            r.id,
            esc(&r.title.clone().unwrap_or_default()),
            esc(&r.icon.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/admin/processes/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"5\">No processes found.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Process Step</h3>
<form method="post" action="/admin/processes/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Icon Class</label><input name="icon" placeholder="fal fa-check"></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Step</button></form></div>
<div class="card"><table><thead><tr><th>#</th><th>Title</th><th>Icon</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("processes");
    Ok(render_panel(&PanelPage {
        title: "Work Processes", brand: &brand, user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl: false, base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn processes_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() {
        session.flash("error", "Title is required.");
        return Ok(Redirect::to("/admin/processes").into_response());
    }
    let icon = f.get("icon").map(|s| s.trim()).unwrap_or("fal fa-check");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!("INSERT INTO processes (language_id, icon, title, serial_number) VALUES ({lid}, {icon}, {title}, {serial})")
        .insert().await?;
    session.flash("success", "Process step added.");
    Ok(Redirect::to("/admin/processes").into_response())
}

pub async fn processes_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM processes WHERE id = {id}").delete().await?;
    session.flash("success", "Process step deleted.");
    Ok(Redirect::to("/admin/processes").into_response())
}
