//! User Panel CRUD modules (SSR, zero Node/React dependency).
//!
//! Every query is scoped strictly to `user_id` from the authenticated session:
//! - Skills: `/user/skills`, `POST /user/skills/store`, `POST /user/skills/{id}/delete`
//! - Services: `/user/services`, `POST /user/services/store`, `POST /user/services/{id}/delete`
//! - Portfolios: `/user/portfolios`, `POST /user/portfolios/store`, `POST /user/portfolios/{id}/delete`
//! - Socials: `/user/socials`, `POST /user/socials/store`, `POST /user/socials/{id}/delete`
//! - Appointments: `/user/appointments`, `POST /user/appointments/{id}/status`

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
struct BrandRow {
    website_title: Option<String>,
    base_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SkillItemRow {
    id: i64,
    title: Option<String>,
    percentage: i64,
    color: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ServiceItemRow {
    id: i64,
    name: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PortfolioItemRow {
    id: i64,
    title: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SocialItemRow {
    id: i64,
    icon: Option<String>,
    url: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AppointmentRow {
    id: i64,
    name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    date: Option<String>,
    time: Option<String>,
    status: i64,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, first_name, last_name FROM users WHERE id = {uid} LIMIT 1")
        .select_one_as::<SessionUserRow>()
        .await
        .ok()
        .flatten();
    match row {
        Some(u) => Ok(u),
        None => {
            session.forget("user_id");
            Err(Redirect::to(&format!("{}/login", site.base_url())).into_response())
        }
    }
}

async fn default_user_lang(uid: i64) -> i64 {
    db::query!("SELECT id FROM user_languages WHERE user_id = {uid} AND is_default = 1 LIMIT 1")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
}

async fn brand_info(session: &Session) -> (String, String, bool) {
    let b = db::query!("SELECT website_title, base_color FROM basic_settings ORDER BY id ASC LIMIT 1")
        .select_one_as::<BrandRow>()
        .await
        .ok()
        .flatten();
    let rtl = match session.get::<String>("lang") {
        Some(code) => db::query!("SELECT rtl FROM languages WHERE code = {code} LIMIT 1")
            .scalar::<i64>().await.ok().flatten().unwrap_or(0) == 1,
        None => db::query!("SELECT rtl FROM languages WHERE is_default = 1 LIMIT 1")
            .scalar::<i64>().await.ok().flatten().unwrap_or(0) == 1,
    };
    match b {
        Some(r) => (
            r.website_title.unwrap_or_else(|| "ProResume".to_string()),
            r.base_color.unwrap_or_else(|| "007bff".to_string()),
            rtl,
        ),
        None => ("ProResume".to_string(), "007bff".to_string(), rtl),
    }
}

fn user_name(u: &SessionUserRow) -> String {
    format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    )
    .trim()
    .to_string()
}

fn nav_for(active: &str) -> Vec<NavItem<'static>> {
    vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: active == "dashboard" },
        NavItem { label: "Edit Profile", href: "/user/profile", active: active == "profile" },
        NavItem { label: "Skills", href: "/user/skills", active: active == "skills" },
        NavItem { label: "Services", href: "/user/services", active: active == "services" },
        NavItem { label: "Portfolios", href: "/user/portfolios", active: active == "portfolios" },
        NavItem { label: "Social Links", href: "/user/socials", active: active == "socials" },
        NavItem { label: "Appointments", href: "/user/appointments", active: active == "appointments" },
        NavItem { label: "Payment Log", href: "/user/payment-log", active: active == "payments" },
        NavItem { label: "Change Password", href: "/user/change-password", active: active == "password" },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ]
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

fn delete_btn(action: &str, csrf: &str) -> String {
    format!(
        "<form method=\"post\" action=\"{}\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form>",
        esc(action),
        esc(csrf),
    )
}

// ---------- Skills ----------

pub async fn skills_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, title, percentage, color, serial_number FROM user_skills WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<SkillItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}%</td><td>{}</td><td>{}</td></tr>",
            esc(&r.title.clone().unwrap_or_default()),
            r.percentage,
            r.serial_number,
            delete_btn(&format!("/user/skills/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No skills yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Skill</h3>
<form method="post" action="/user/skills/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Percentage (0-100) *</label><input type="number" min="0" max="100" name="percentage" value="80" required></div>
  <div class="field"><label>Color</label><input name="color" value="007bff"></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Skill</button></form></div>
<div class="card"><table><thead><tr><th>Title</th><th>Level</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("skills");
    Ok(render_panel(&PanelPage {
        title: "Skills", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn skills_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let lid = default_user_lang(uid).await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() {
        session.flash("error", "Skill title is required.");
        return Ok(Redirect::to("/user/skills").into_response());
    }
    let slug = slugify(title);
    let percentage: i64 = f.get("percentage").and_then(|s| s.parse().ok()).unwrap_or(0).clamp(0, 100);
    let color = f.get("color").map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("007bff");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_skills (user_id, language_id, title, slug, percentage, color, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {title}, {slug}, {percentage}, {color}, {serial}, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Skill added.");
    Ok(Redirect::to("/user/skills").into_response())
}

pub async fn skills_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_skills WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Skill deleted.");
    Ok(Redirect::to("/user/skills").into_response())
}

// ---------- Services ----------

pub async fn services_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, name, serial_number FROM user_services WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<ServiceItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.name.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/user/services/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"3\">No services yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Service</h3>
<form method="post" action="/user/services/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Description</label><textarea name="content" rows="3"></textarea></div>
<button class="btn" type="submit">Add Service</button></form></div>
<div class="card"><table><thead><tr><th>Name</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("services");
    Ok(render_panel(&PanelPage {
        title: "Services", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn services_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let lid = default_user_lang(uid).await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() {
        session.flash("error", "Service name is required.");
        return Ok(Redirect::to("/user/services").into_response());
    }
    let slug = slugify(name);
    let content = f.get("content").map(|s| s.trim()).unwrap_or("");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_services (user_id, lang_id, name, slug, content, serial_number, detail_page, featured, created_at, updated_at) \
         VALUES ({uid}, {lid}, {name}, {slug}, {content}, {serial}, 1, 0, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Service added.");
    Ok(Redirect::to("/user/services").into_response())
}

pub async fn services_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_services WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Service deleted.");
    Ok(Redirect::to("/user/services").into_response())
}

// ---------- Portfolios ----------

pub async fn portfolios_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, title, serial_number FROM user_portfolios WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<PortfolioItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.title.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/user/portfolios/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"3\">No portfolio items yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Portfolio Item</h3>
<form method="post" action="/user/portfolios/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Content</label><textarea name="content" rows="3"></textarea></div>
<button class="btn" type="submit">Add Portfolio</button></form></div>
<div class="card"><table><thead><tr><th>Title</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("portfolios");
    Ok(render_panel(&PanelPage {
        title: "Portfolios", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn portfolios_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let lid = default_user_lang(uid).await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() {
        session.flash("error", "Portfolio title is required.");
        return Ok(Redirect::to("/user/portfolios").into_response());
    }
    let slug = slugify(title);
    let content = f.get("content").map(|s| s.trim()).unwrap_or("");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_portfolios (user_id, language_id, title, slug, content, serial_number, featured, created_at, updated_at) \
         VALUES ({uid}, {lid}, {title}, {slug}, {content}, {serial}, 0, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Portfolio item added.");
    Ok(Redirect::to("/user/portfolios").into_response())
}

pub async fn portfolios_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_portfolios WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Portfolio item deleted.");
    Ok(Redirect::to("/user/portfolios").into_response())
}

// ---------- Social Links ----------

pub async fn socials_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, icon, url, serial_number FROM user_socials WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<SocialItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.icon.clone().unwrap_or_default()),
            esc(&r.url.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/user/socials/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No social links yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Social Link</h3>
<form method="post" action="/user/socials/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Icon Class *</label><input name="icon" placeholder="fab fa-instagram" required></div>
  <div class="field"><label>URL *</label><input name="url" type="url" placeholder="https://..." required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Link</button></form></div>
<div class="card"><table><thead><tr><th>Icon</th><th>URL</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("socials");
    Ok(render_panel(&PanelPage {
        title: "Social Links", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn socials_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let icon = f.get("icon").map(|s| s.trim()).unwrap_or("");
    let url = f.get("url").map(|s| s.trim()).unwrap_or("");
    if icon.is_empty() || url.is_empty() {
        session.flash("error", "Icon and URL are required.");
        return Ok(Redirect::to("/user/socials").into_response());
    }
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_socials (user_id, icon, url, serial_number, created_at, updated_at) \
         VALUES ({uid}, {icon}, {url}, {serial}, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Social link added.");
    Ok(Redirect::to("/user/socials").into_response())
}

pub async fn socials_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_socials WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Social link deleted.");
    Ok(Redirect::to("/user/socials").into_response())
}

// ---------- Appointments ----------

pub async fn appointments_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, name, email, phone, CAST(date AS CHAR) AS date, time, status \
         FROM appointment_bookings WHERE user_id = {uid} ORDER BY id DESC LIMIT 100"
    ).select_as::<AppointmentRow>().await?;
    let mut html = String::new();
    for r in &rows {
        let badge = match r.status {
            1 => "<span class=\"badge badge-warn\">Pending</span>",
            2 => "<span class=\"badge badge-ok\">Approved</span>",
            3 => "<span class=\"badge badge-ok\">Completed</span>",
            _ => "<span class=\"badge badge-err\">Rejected</span>",
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{} {}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/user/appointments/{}/status\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\">\
             <select name=\"status\"><option value=\"1\">Pending</option><option value=\"2\">Approved</option><option value=\"3\">Completed</option><option value=\"4\">Rejected</option></select>\
             <button class=\"btn btn-outline\" type=\"submit\">Save</button></form></td></tr>",
            esc(&r.name.clone().unwrap_or_default()),
            esc(&r.email.clone().unwrap_or_default()),
            esc(&r.phone.clone().unwrap_or_default()),
            esc(&r.date.clone().unwrap_or_default()),
            esc(&r.time.clone().unwrap_or_default()),
            badge,
            r.id,
            esc(&csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"6\">No appointments found.</td></tr>"); }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>Name</th><th>Email</th><th>Phone</th><th>Slot</th><th>Status</th><th>Update</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let nav = nav_for("appointments");
    Ok(render_panel(&PanelPage {
        title: "Appointments", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn appointments_status(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let status: i64 = f.get("status").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 4);
    db::query!("UPDATE appointment_bookings SET status = {status}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}")
        .update().await?;
    session.flash("success", "Appointment status updated.");
    Ok(Redirect::to("/user/appointments").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_normalizes_titles() {
        assert_eq!(slugify("Web Development & Design!"), "web-development-design");
        assert_eq!(slugify("  Rust / Axum  "), "rust-axum");
    }
}
