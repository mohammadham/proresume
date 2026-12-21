//! Additional User Panel CRUD modules (SSR, zero Node/React dependency).
//!
//! Strictly scoped to `user_id` from the authenticated session:
//! - Experiences: `/user/job-experiences`, store, delete
//! - Educations: `/user/educations`, store, delete
//! - Achievements: `/user/achievements`, store, delete
//! - Testimonials: `/user/testimonials`, store, delete
//! - Blogs: `/user/blogs`, store, delete
//! - vCards: `/user/vcards`, store, delete
//! - CVs: `/user/cvs`, store, delete
//! - Settings: `/user/basic-settings`, update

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
struct ExpItemRow {
    id: i64,
    company_name: Option<String>,
    designation: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    is_continue: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct EduItemRow {
    id: i64,
    degree_name: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AchItemRow {
    id: i64,
    title: Option<String>,
    count: i64,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TestiItemRow {
    id: i64,
    name: Option<String>,
    occupation: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BlogItemRow {
    id: i64,
    title: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardItemRow {
    id: i64,
    vcard_name: Option<String>,
    name: Option<String>,
    occupation: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CvItemRow {
    id: i64,
    cv_name: Option<String>,
    name: Option<String>,
    occupation: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UserSettingRow {
    theme: Option<String>,
    base_color: Option<String>,
    website_title: Option<String>,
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
        .scalar::<i64>().await.ok().flatten().unwrap_or(0)
}

async fn brand_info(session: &Session) -> (String, String, bool) {
    let b = db::query!("SELECT website_title, base_color FROM basic_settings ORDER BY id ASC LIMIT 1")
        .select_one_as::<BrandRow>().await.ok().flatten();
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
    format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""))
        .trim()
        .to_string()
}

fn nav_for(active: &str) -> Vec<NavItem<'static>> {
    vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: active == "dashboard" },
        NavItem { label: "Edit Profile", href: "/user/profile", active: active == "profile" },
        NavItem { label: "Site Settings", href: "/user/basic-settings", active: active == "settings" },
        NavItem { label: "Skills", href: "/user/skills", active: active == "skills" },
        NavItem { label: "Services", href: "/user/services", active: active == "services" },
        NavItem { label: "Portfolios", href: "/user/portfolios", active: active == "portfolios" },
        NavItem { label: "Experiences", href: "/user/job-experiences", active: active == "exp" },
        NavItem { label: "Educations", href: "/user/educations", active: active == "edu" },
        NavItem { label: "Achievements", href: "/user/achievements", active: active == "ach" },
        NavItem { label: "Testimonials", href: "/user/testimonials", active: active == "testi" },
        NavItem { label: "Blogs", href: "/user/blogs", active: active == "blogs" },
        NavItem { label: "vCards", href: "/user/vcards", active: active == "vcards" },
        NavItem { label: "CV Builder", href: "/user/cvs", active: active == "cvs" },
        NavItem { label: "Social Links", href: "/user/socials", active: active == "socials" },
        NavItem { label: "Appointments", href: "/user/appointments", active: active == "appointments" },
        NavItem { label: "Payment Log", href: "/user/payment-log", active: active == "payments" },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ]
}

fn delete_btn(action: &str, csrf: &str) -> String {
    format!(
        "<form method=\"post\" action=\"{}\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form>",
        esc(action),
        esc(csrf),
    )
}

pub fn make_slug(raw: &str) -> String {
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

// ---------- Basic Settings ----------

pub async fn settings_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let s = db::query!("SELECT theme, base_color, website_title FROM user_basic_settings WHERE user_id = {uid} LIMIT 1")
        .select_one_as::<UserSettingRow>().await?;
    let (theme, bcolor, wtitle) = match s {
        Some(r) => (
            r.theme.unwrap_or_else(|| "home_one".to_string()),
            r.base_color.unwrap_or_else(|| "007bff".to_string()),
            r.website_title.unwrap_or_default(),
        ),
        None => ("home_one".to_string(), "007bff".to_string(), String::new()),
    };
    let body = format!(
        r#"<div class="card" style="max-width:600px"><h3>Microsite Settings</h3>
<form method="post" action="/user/basic-settings/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Website Title</label><input name="website_title" value="{wtitle}"></div>
  <div class="field"><label>Theme</label><input name="theme" value="{theme}"></div>
  <div class="field"><label>Brand Color (hex)</label><input name="base_color" value="{bcolor}"></div>
  <button class="btn" type="submit">Save Settings</button>
</form></div>"#,
        csrf = esc(&csrf),
        wtitle = esc(&wtitle),
        theme = esc(&theme),
        bcolor = esc(&bcolor),
    );
    let nav = nav_for("settings");
    Ok(render_panel(&PanelPage {
        title: "Site Settings", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn settings_update(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let wtitle = f.get("website_title").map(|s| s.trim()).unwrap_or("");
    let theme = f.get("theme").map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("home_one");
    let bcolor = f.get("base_color").map(|s| s.trim().trim_start_matches('#')).filter(|s| !s.is_empty()).unwrap_or("007bff");
    db::query!("UPDATE user_basic_settings SET website_title = {wtitle}, theme = {theme}, base_color = {bcolor}, updated_at = NOW() WHERE user_id = {uid}")
        .update().await?;
    session.flash("success", "Site settings saved.");
    Ok(Redirect::to("/user/basic-settings").into_response())
}

// ---------- Job Experiences ----------

pub async fn exp_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, company_name, designation, CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, is_continue \
         FROM user_job_experiences WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<ExpItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        let end = if r.is_continue == 1 { "Present".to_string() } else { r.end_date.clone().unwrap_or_default() };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{} — {}</td><td>{}</td></tr>",
            esc(&r.designation.clone().unwrap_or_default()),
            esc(&r.company_name.clone().unwrap_or_default()),
            esc(&r.start_date.clone().unwrap_or_default()),
            esc(&end),
            delete_btn(&format!("/user/job-experiences/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No experiences yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Experience</h3>
<form method="post" action="/user/job-experiences/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Company *</label><input name="company_name" required></div>
  <div class="field"><label>Role / Designation *</label><input name="designation" required></div>
  <div class="field"><label>Start Date</label><input type="date" name="start_date"></div>
  <div class="field"><label>End Date</label><input type="date" name="end_date"></div>
</div><button class="btn" type="submit">Add Experience</button></form></div>
<div class="card"><table><thead><tr><th>Role</th><th>Company</th><th>Period</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("exp");
    Ok(render_panel(&PanelPage {
        title: "Experiences", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn exp_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let lid = default_user_lang(uid).await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let company = f.get("company_name").map(|s| s.trim()).unwrap_or("");
    let role = f.get("designation").map(|s| s.trim()).unwrap_or("");
    if company.is_empty() || role.is_empty() {
        session.flash("error", "Company and designation are required.");
        return Ok(Redirect::to("/user/job-experiences").into_response());
    }
    let start_date = f.get("start_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let end_date = f.get("end_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let is_continue: i64 = if end_date.is_none() { 1 } else { 0 };
    db::query!(
        "INSERT INTO user_job_experiences (user_id, lang_id, company_name, designation, start_date, end_date, is_continue, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {company}, {role}, {start_date}, {end_date}, {is_continue}, 1, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Experience added.");
    Ok(Redirect::to("/user/job-experiences").into_response())
}

pub async fn exp_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_job_experiences WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Experience deleted.");
    Ok(Redirect::to("/user/job-experiences").into_response())
}

// ---------- Educations ----------

pub async fn edu_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, degree_name, CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date \
         FROM user_educations WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<EduItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{} — {}</td><td>{}</td></tr>",
            esc(&r.degree_name.clone().unwrap_or_default()),
            esc(&r.start_date.clone().unwrap_or_default()),
            esc(&r.end_date.clone().unwrap_or_default()),
            delete_btn(&format!("/user/educations/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"3\">No education records yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Education</h3>
<form method="post" action="/user/educations/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Degree *</label><input name="degree_name" required></div>
  <div class="field"><label>Start Date</label><input type="date" name="start_date"></div>
  <div class="field"><label>End Date</label><input type="date" name="end_date"></div>
</div><button class="btn" type="submit">Add Education</button></form></div>
<div class="card"><table><thead><tr><th>Degree</th><th>Period</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("edu");
    Ok(render_panel(&PanelPage {
        title: "Educations", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn edu_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let lid = default_user_lang(uid).await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let degree = f.get("degree_name").map(|s| s.trim()).unwrap_or("");
    if degree.is_empty() {
        session.flash("error", "Degree name is required.");
        return Ok(Redirect::to("/user/educations").into_response());
    }
    let start_date = f.get("start_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let end_date = f.get("end_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    db::query!(
        "INSERT INTO user_educations (user_id, lang_id, degree_name, start_date, end_date, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {degree}, {start_date}, {end_date}, 1, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Education added.");
    Ok(Redirect::to("/user/educations").into_response())
}

pub async fn edu_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_educations WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Education deleted.");
    Ok(Redirect::to("/user/educations").into_response())
}

// ---------- Achievements ----------

pub async fn ach_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, title, count, serial_number FROM user_achievements WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<AchItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.title.clone().unwrap_or_default()),
            r.count,
            r.serial_number,
            delete_btn(&format!("/user/achievements/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No achievements yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Achievement</h3>
<form method="post" action="/user/achievements/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Count *</label><input type="number" name="count" value="10" required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Achievement</button></form></div>
<div class="card"><table><thead><tr><th>Title</th><th>Count</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("ach");
    Ok(render_panel(&PanelPage {
        title: "Achievements", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn ach_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let lid = default_user_lang(uid).await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() {
        session.flash("error", "Title is required.");
        return Ok(Redirect::to("/user/achievements").into_response());
    }
    let count: i64 = f.get("count").and_then(|s| s.parse().ok()).unwrap_or(0);
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_achievements (user_id, language_id, title, count, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {title}, {count}, {serial}, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Achievement added.");
    Ok(Redirect::to("/user/achievements").into_response())
}

pub async fn ach_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_achievements WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Achievement deleted.");
    Ok(Redirect::to("/user/achievements").into_response())
}

// ---------- Testimonials ----------

pub async fn testi_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, name, occupation, serial_number FROM user_testimonials WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<TestiItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.name.clone().unwrap_or_default()),
            esc(&r.occupation.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/user/testimonials/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No testimonials yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Testimonial</h3>
<form method="post" action="/user/testimonials/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Occupation</label><input name="occupation"></div>
</div>
<div class="field"><label>Content *</label><textarea name="content" rows="3" required></textarea></div>
<button class="btn" type="submit">Add Testimonial</button></form></div>
<div class="card"><table><thead><tr><th>Name</th><th>Occupation</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("testi");
    Ok(render_panel(&PanelPage {
        title: "Testimonials", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn testi_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let lid = default_user_lang(uid).await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let content = f.get("content").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() || content.is_empty() {
        session.flash("error", "Name and content are required.");
        return Ok(Redirect::to("/user/testimonials").into_response());
    }
    let occ = f.get("occupation").map(|s| s.trim()).unwrap_or("");
    db::query!(
        "INSERT INTO user_testimonials (user_id, lang_id, name, occupation, content, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {name}, {occ}, {content}, 1, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Testimonial added.");
    Ok(Redirect::to("/user/testimonials").into_response())
}

pub async fn testi_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_testimonials WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Testimonial deleted.");
    Ok(Redirect::to("/user/testimonials").into_response())
}

// ---------- Blogs ----------

pub async fn blogs_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, title, serial_number FROM user_blogs WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    ).select_as::<BlogItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.title.clone().unwrap_or_default()),
            r.serial_number,
            delete_btn(&format!("/user/blogs/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"3\">No blog posts yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Blog Post</h3>
<form method="post" action="/user/blogs/store"><input type="hidden" name="_token" value="{csrf}">
<div class="field"><label>Title *</label><input name="title" required></div>
<div class="field"><label>Content *</label><textarea name="content" rows="4" required></textarea></div>
<button class="btn" type="submit">Publish Post</button></form></div>
<div class="card"><table><thead><tr><th>Title</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("blogs");
    Ok(render_panel(&PanelPage {
        title: "Blogs", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn blogs_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let lid = default_user_lang(uid).await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    let content = f.get("content").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() || content.is_empty() {
        session.flash("error", "Title and content are required.");
        return Ok(Redirect::to("/user/blogs").into_response());
    }
    let slug = make_slug(title);
    db::query!(
        "INSERT INTO user_blogs (user_id, language_id, title, slug, content, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {title}, {slug}, {content}, 1, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Blog post published.");
    Ok(Redirect::to("/user/blogs").into_response())
}

pub async fn blogs_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_blogs WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Blog post deleted.");
    Ok(Redirect::to("/user/blogs").into_response())
}

// ---------- vCards ----------

pub async fn vcards_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let uname = db::query!("SELECT username FROM users WHERE id = {uid} LIMIT 1")
        .scalar::<String>().await.ok().flatten().unwrap_or_default();
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, vcard_name, name, occupation FROM user_vcards WHERE user_id = {uid} ORDER BY id DESC"
    ).select_as::<VcardItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td><a href=\"/{}/vcard/{}\" target=\"_blank\">View</a> {}</td></tr>",
            esc(&r.vcard_name.clone().unwrap_or_default()),
            esc(&r.name.clone().unwrap_or_default()),
            esc(&r.occupation.clone().unwrap_or_default()),
            esc(&uname),
            r.id,
            delete_btn(&format!("/user/vcards/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No vCards yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Create vCard</h3>
<form method="post" action="/user/vcards/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>vCard Label *</label><input name="vcard_name" required></div>
  <div class="field"><label>Full Name *</label><input name="name" required></div>
  <div class="field"><label>Occupation</label><input name="occupation"></div>
  <div class="field"><label>Phone</label><input name="phone"></div>
  <div class="field"><label>Email</label><input type="email" name="email"></div>
</div><button class="btn" type="submit">Create vCard</button></form></div>
<div class="card"><table><thead><tr><th>Label</th><th>Name</th><th>Occupation</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("vcards");
    Ok(render_panel(&PanelPage {
        title: "vCards", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn vcards_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let vname = f.get("vcard_name").map(|s| s.trim()).unwrap_or("");
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if vname.is_empty() || name.is_empty() {
        session.flash("error", "vCard label and name are required.");
        return Ok(Redirect::to("/user/vcards").into_response());
    }
    let occ = f.get("occupation").map(|s| s.trim()).unwrap_or("");
    let phone = f.get("phone").map(|s| s.trim()).unwrap_or("");
    let email = f.get("email").map(|s| s.trim()).unwrap_or("");
    db::query!(
        "INSERT INTO user_vcards (user_id, vcard_name, name, occupation, phone, email, template, direction, base_color, created_at, updated_at) \
         VALUES ({uid}, {vname}, {name}, {occ}, {phone}, {email}, 1, 1, '007bff', NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "vCard created.");
    Ok(Redirect::to("/user/vcards").into_response())
}

pub async fn vcards_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_vcards WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "vCard deleted.");
    Ok(Redirect::to("/user/vcards").into_response())
}

// ---------- CV Builder ----------

pub async fn cvs_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let uname = db::query!("SELECT username FROM users WHERE id = {uid} LIMIT 1")
        .scalar::<String>().await.ok().flatten().unwrap_or_default();
    let (brand, color, rtl) = brand_info(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, cv_name, name, occupation FROM user_cvs WHERE user_id = {uid} ORDER BY id DESC"
    ).select_as::<CvItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td><a href=\"/{}/cv/{}\" target=\"_blank\">View</a> {}</td></tr>",
            esc(&r.cv_name.clone().unwrap_or_default()),
            esc(&r.name.clone().unwrap_or_default()),
            esc(&r.occupation.clone().unwrap_or_default()),
            esc(&uname),
            r.id,
            delete_btn(&format!("/user/cvs/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"4\">No CVs yet.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Create CV</h3>
<form method="post" action="/user/cvs/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>CV Title *</label><input name="cv_name" required></div>
  <div class="field"><label>Full Name *</label><input name="name" required></div>
  <div class="field"><label>Occupation</label><input name="occupation"></div>
</div>
<div class="field"><label>Bio</label><textarea name="bio" rows="3"></textarea></div>
<button class="btn" type="submit">Create CV</button></form></div>
<div class="card"><table><thead><tr><th>Title</th><th>Name</th><th>Occupation</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = nav_for("cvs");
    Ok(render_panel(&PanelPage {
        title: "CV Builder", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn cvs_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let cname = f.get("cv_name").map(|s| s.trim()).unwrap_or("");
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if cname.is_empty() || name.is_empty() {
        session.flash("error", "CV title and name are required.");
        return Ok(Redirect::to("/user/cvs").into_response());
    }
    let occ = f.get("occupation").map(|s| s.trim()).unwrap_or("");
    let bio = f.get("bio").map(|s| s.trim()).unwrap_or("");
    db::query!(
        "INSERT INTO user_cvs (user_id, cv_name, name, occupation, bio, template, direction, base_color, created_at, updated_at) \
         VALUES ({uid}, {cname}, {name}, {occ}, {bio}, 1, 1, '007bff', NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "CV created.");
    Ok(Redirect::to("/user/cvs").into_response())
}

pub async fn cvs_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_cvs WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "CV deleted.");
    Ok(Redirect::to("/user/cvs").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn make_slug_cleans_punctuation() {
        assert_eq!(make_slug("My First Blog! (2026)"), "my-first-blog-2026");
    }
}
