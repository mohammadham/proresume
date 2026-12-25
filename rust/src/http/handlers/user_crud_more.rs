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
use crate::support::ssr::{esc, panel_brand, render_panel, user_nav, PanelPage};
use serde_json::json;

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardItemRow {
    id: i64,
    vcard_name: Option<String>,
    name: Option<String>,
    occupation: Option<String>,
    template: i64,
    direction: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardEditRow {
    id: i64,
    vcard_name: Option<String>,
    name: Option<String>,
    occupation: Option<String>,
    company: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    address: Option<String>,
    website_url: Option<String>,
    introduction: Option<String>,
    about: Option<String>,
    template: i64,
    direction: i64,
    base_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CvItemRow {
    id: i64,
    cv_name: Option<String>,
    name: Option<String>,
    occupation: Option<String>,
    template: i64,
    direction: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CvEditRow {
    id: i64,
    cv_name: Option<String>,
    name: Option<String>,
    occupation: Option<String>,
    contact_title: Option<String>,
    cv_information: Option<String>,
    template: i64,
    direction: i64,
    base_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CvSectionRow {
    id: i64,
    name: Option<String>,
    icon: Option<String>,
    column: i64,
    order: i64,
    content: Option<String>,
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
struct UserSettingRow {
    theme: Option<String>,
    base_color: Option<String>,
    website_title: Option<String>,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, first_name, last_name FROM users WHERE id = {uid} AND status = 1 LIMIT 1")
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

fn user_name(u: &SessionUserRow) -> String {
    format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""))
        .trim()
        .to_string()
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
    let (brand, color, rtl) = panel_brand(&session).await;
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
    let nav = user_nav("settings", rtl);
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
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, company_name, designation, CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, is_continue \
         FROM job_experiences WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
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
</div>
<div class="field"><label>Description</label><textarea name="content" rows="2"></textarea></div>
<button class="btn" type="submit">Add Experience</button></form></div>
<div class="card"><table><thead><tr><th>Role</th><th>Company</th><th>Period</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("exp", rtl);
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
    let content = f.get("content").map(|s| s.trim()).unwrap_or("");
    let is_continue: i64 = if end_date.is_none() { 1 } else { 0 };
    db::query!(
        "INSERT INTO job_experiences (user_id, lang_id, company_name, designation, content, start_date, end_date, is_continue, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {company}, {role}, {content}, COALESCE({start_date}, CURDATE()), {end_date}, {is_continue}, 1, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "Experience added.");
    Ok(Redirect::to("/user/job-experiences").into_response())
}

pub async fn exp_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM job_experiences WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Experience deleted.");
    Ok(Redirect::to("/user/job-experiences").into_response())
}

// ---------- Educations ----------

pub async fn edu_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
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
    let nav = user_nav("edu", rtl);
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
    let (brand, color, rtl) = panel_brand(&session).await;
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
    let nav = user_nav("ach", rtl);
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
        "INSERT INTO user_achievements (user_id, language_id, title, count, serial_number) \
         VALUES ({uid}, {lid}, {title}, {count}, {serial})"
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
    let (brand, color, rtl) = panel_brand(&session).await;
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
    let nav = user_nav("testi", rtl);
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
        "INSERT INTO user_testimonials (user_id, lang_id, image, name, occupation, content, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, '', {name}, {occ}, {content}, 1, NOW(), NOW())"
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
    let (brand, color, rtl) = panel_brand(&session).await;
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
    let nav = user_nav("blogs", rtl);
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

fn vcard_template_options(selected: i64) -> String {
    const OPTS: &[(i64, &str)] = &[
        (1, "1 — Classic Card"),
        (2, "2 — Obsidian Dark"),
        (3, "3 — Crisp Border"),
        (4, "4 — Aqua Radial"),
        (5, "5 — Royal Split"),
        (6, "6 — Rose Soft"),
        (7, "7 — Neon Indigo"),
        (8, "8 — Minimal Paper"),
        (9, "9 — Emerald Glass"),
        (10, "10 — Sky Executive"),
        (11, "11 — پزشک و کلینیک (Doctors & Clinics)"),
        (12, "12 — سالن زیبایی و آرایشگاه (Beauty & Salon)"),
        (13, "13 — مربی و روانشناس (Coaches & Consultants)"),
        (14, "14 — برنامه‌نویس و طراح (Tech & Freelancers)"),
        (15, "15 — بیولینک فروشگاه اینستاگرام (Social-Commerce)"),
        (16, "16 — وکیل، املاک و خدمات (Services & Legal)"),
    ];
    let mut out = String::new();
    for (id, label) in OPTS {
        let sel = if *id == selected { " selected" } else { "" };
        out.push_str(&format!("<option value=\"{id}\"{sel}>{}</option>", esc(label)));
    }
    out
}

fn cv_template_options(selected: i64) -> String {
    const OPTS: &[(i64, &str)] = &[
        (1, "1 — Classic Executive Two-Column"),
        (2, "2 — Modern Dark Sidebar"),
        (3, "3 — رزومه پزشکی و بالینی (Doctors)"),
        (4, "4 — رزومه آرایشگری و زیبایی (Beauty)"),
        (5, "5 — رزومه مربی و روانشناس (Coaches)"),
        (6, "6 — رزومه مهندسی و فناوری (Tech)"),
        (7, "7 — رزومه فروش و بازاریابی (Commerce)"),
        (8, "8 — رزومه حقوقی، املاک و خدمات (Services)"),
    ];
    let mut out = String::new();
    for (id, label) in OPTS {
        let sel = if *id == selected { " selected" } else { "" };
        out.push_str(&format!("<option value=\"{id}\"{sel}>{}</option>", esc(label)));
    }
    out
}

fn normalize_hex_color(raw: Option<&str>, fallback: &str, max_len: usize) -> String {
    let cleaned: String = raw
        .unwrap_or("")
        .trim()
        .trim_start_matches('#')
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(max_len)
        .collect();
    if cleaned.len() >= 3 {
        cleaned
    } else {
        fallback.to_string()
    }
}

pub fn build_cv_section_json(
    left_border: &str,
    duration: &str,
    title: &str,
    subtitle: &str,
    description: &str,
) -> String {
    let lb = if left_border == "1" { "1" } else { "0" };
    serde_json::to_string(&json!([{
        "left_border": lb,
        "duration": duration.trim(),
        "title": title.trim(),
        "subtitle": subtitle.trim(),
        "description": description.trim(),
        "newLines": "0"
    }]))
    .unwrap_or_else(|_| "[]".to_string())
}

pub async fn vcards_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let uname = db::query!("SELECT username FROM users WHERE id = {uid} LIMIT 1")
        .scalar::<String>().await.ok().flatten().unwrap_or_default();
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, vcard_name, name, occupation, template, direction FROM user_vcards WHERE user_id = {uid} ORDER BY id DESC"
    ).select_as::<VcardItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        let dir_badge = if r.direction == 2 {
            "<span class=\"badge badge-ok\">RTL فارسی</span>"
        } else {
            "<span class=\"badge badge-warn\">LTR</span>"
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>#{} · {}</td>\
             <td><a class=\"btn btn-outline\" href=\"/user/vcards/{}/edit\">Edit</a> \
             <a class=\"btn btn-outline\" href=\"/{}/vcard/{}\" target=\"_blank\">View</a> {}</td></tr>",
            esc(&r.vcard_name.clone().unwrap_or_default()),
            esc(&r.name.clone().unwrap_or_default()),
            esc(&r.occupation.clone().unwrap_or_default()),
            r.template,
            dir_badge,
            r.id,
            esc(&uname),
            r.id,
            delete_btn(&format!("/user/vcards/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"5\">No vCards yet.</td></tr>"); }
    let tpl_opts = vcard_template_options(if rtl { 11 } else { 1 });
    let dir_ltr_sel = if !rtl { " selected" } else { "" };
    let dir_rtl_sel = if rtl { " selected" } else { "" };
    let body = format!(
        r##"<div class="card"><h3>Create vCard</h3>
<form method="post" action="/user/vcards/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>vCard Label *</label><input name="vcard_name" required></div>
  <div class="field"><label>Full Name *</label><input name="name" required></div>
  <div class="field"><label>Template (1–16)</label><select name="template">{tpl_opts}</select></div>
  <div class="field"><label>Direction</label><select name="direction"><option value="1"{dir_ltr_sel}>LTR (English)</option><option value="2"{dir_rtl_sel}>RTL (فارسی)</option></select></div>
  <div class="field"><label>Accent Color</label><input type="color" name="base_color" value="#0f766e"></div>
  <div class="field"><label>Occupation</label><input name="occupation"></div>
  <div class="field"><label>Company / Clinic / Brand</label><input name="company"></div>
  <div class="field"><label>Phone</label><input name="phone"></div>
  <div class="field"><label>Email</label><input type="email" name="email"></div>
  <div class="field"><label>Website URL</label><input name="website_url"></div>
  <div class="field"><label>Address</label><input name="address"></div>
</div>
<div class="field"><label>Introduction / Bio</label><textarea name="introduction" rows="2"></textarea></div>
<button class="btn" type="submit">Create vCard</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Label</th><th>Name</th><th>Occupation</th><th>Template</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"##,
        csrf = esc(&csrf),
    );
    let nav = user_nav("vcards", rtl);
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
    let tpl: i64 = f.get("template").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 16);
    let dir: i64 = if f.get("direction").map(|s| s.trim()) == Some("2") { 2 } else { 1 };
    let base_color = normalize_hex_color(f.get("base_color").map(|s| s.as_str()), "007bff", 10);
    let occ = f.get("occupation").map(|s| s.trim()).unwrap_or("");
    let company = f.get("company").map(|s| s.trim()).unwrap_or("");
    let phone = f.get("phone").map(|s| s.trim()).unwrap_or("");
    let email = f.get("email").map(|s| s.trim()).unwrap_or("");
    let address = f.get("address").map(|s| s.trim()).unwrap_or("");
    let website_url = f.get("website_url").map(|s| s.trim()).unwrap_or("");
    let introduction = f.get("introduction").map(|s| s.trim()).unwrap_or("");
    db::query!(
        "INSERT INTO user_vcards (user_id, vcard_name, name, occupation, company, phone, email, address, website_url, introduction, template, direction, base_color, created_at, updated_at) \
         VALUES ({uid}, {vname}, {name}, {occ}, {company}, {phone}, {email}, {address}, {website_url}, {introduction}, {tpl}, {dir}, {base_color}, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "vCard created.");
    Ok(Redirect::to("/user/vcards").into_response())
}

pub async fn vcards_edit(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let row = db::query!(
        "SELECT id, vcard_name, name, occupation, company, phone, email, address, website_url, introduction, about, template, direction, base_color \
         FROM user_vcards WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<VcardEditRow>()
    .await?;
    let Some(vc) = row else {
        session.flash("error", "vCard not found.");
        return Ok(Redirect::to("/user/vcards").into_response());
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let tpl_opts = vcard_template_options(vc.template.clamp(1, 16));
    let dir_ltr_sel = if vc.direction != 2 { " selected" } else { "" };
    let dir_rtl_sel = if vc.direction == 2 { " selected" } else { "" };
    let bcol = normalize_hex_color(vc.base_color.as_deref(), "007bff", 10);
    let body = format!(
        r##"<div class="card">
  <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:12px">
    <h3 style="margin:0">Edit vCard</h3>
    <a class="btn btn-outline" href="/user/vcards">Back to vCards</a>
  </div>
  <form method="post" action="/user/vcards/{id}/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="form-grid">
    <div class="field"><label>vCard Label *</label><input name="vcard_name" value="{vname}" required></div>
    <div class="field"><label>Full Name *</label><input name="name" value="{name}" required></div>
    <div class="field"><label>Template (1–16)</label><select name="template">{tpl_opts}</select></div>
    <div class="field"><label>Direction</label><select name="direction"><option value="1"{dir_ltr_sel}>LTR (English)</option><option value="2"{dir_rtl_sel}>RTL (فارسی)</option></select></div>
    <div class="field"><label>Accent Color</label><input type="color" name="base_color" value="#{bcol}"></div>
    <div class="field"><label>Occupation</label><input name="occupation" value="{occ}"></div>
    <div class="field"><label>Company</label><input name="company" value="{comp}"></div>
    <div class="field"><label>Phone</label><input name="phone" value="{phone}"></div>
    <div class="field"><label>Email</label><input type="email" name="email" value="{email}"></div>
    <div class="field"><label>Website URL</label><input name="website_url" value="{web}"></div>
    <div class="field"><label>Address</label><input name="address" value="{addr}"></div>
  </div>
  <div class="field"><label>Introduction</label><textarea name="introduction" rows="2">{intro}</textarea></div>
  <div class="field"><label>About</label><textarea name="about" rows="3">{about}</textarea></div>
  <button class="btn" type="submit">Save vCard</button></form>
</div>"##,
        id = vc.id,
        csrf = esc(&csrf),
        vname = esc(&vc.vcard_name.unwrap_or_default()),
        name = esc(&vc.name.unwrap_or_default()),
        bcol = esc(&bcol),
        occ = esc(&vc.occupation.unwrap_or_default()),
        comp = esc(&vc.company.unwrap_or_default()),
        phone = esc(&vc.phone.unwrap_or_default()),
        email = esc(&vc.email.unwrap_or_default()),
        web = esc(&vc.website_url.unwrap_or_default()),
        addr = esc(&vc.address.unwrap_or_default()),
        intro = esc(&vc.introduction.unwrap_or_default()),
        about = esc(&vc.about.unwrap_or_default()),
    );
    let nav = user_nav("vcards", rtl);
    Ok(render_panel(&PanelPage {
        title: "Edit vCard", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn vcards_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let vname = f.get("vcard_name").map(|s| s.trim()).unwrap_or("");
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if vname.is_empty() || name.is_empty() {
        session.flash("error", "vCard label and name are required.");
        return Ok(Redirect::to(&format!("/user/vcards/{id}/edit")).into_response());
    }
    let tpl: i64 = f.get("template").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 16);
    let dir: i64 = if f.get("direction").map(|s| s.trim()) == Some("2") { 2 } else { 1 };
    let base_color = normalize_hex_color(f.get("base_color").map(|s| s.as_str()), "007bff", 10);
    let occ = f.get("occupation").map(|s| s.trim()).unwrap_or("");
    let company = f.get("company").map(|s| s.trim()).unwrap_or("");
    let phone = f.get("phone").map(|s| s.trim()).unwrap_or("");
    let email = f.get("email").map(|s| s.trim()).unwrap_or("");
    let address = f.get("address").map(|s| s.trim()).unwrap_or("");
    let website_url = f.get("website_url").map(|s| s.trim()).unwrap_or("");
    let introduction = f.get("introduction").map(|s| s.trim()).unwrap_or("");
    let about = f.get("about").map(|s| s.trim()).unwrap_or("");
    db::query!(
        "UPDATE user_vcards SET vcard_name = {vname}, name = {name}, occupation = {occ}, company = {company}, \
         phone = {phone}, email = {email}, address = {address}, website_url = {website_url}, \
         introduction = {introduction}, about = {about}, template = {tpl}, direction = {dir}, \
         base_color = {base_color}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    ).update().await?;
    session.flash("success", "vCard updated.");
    Ok(Redirect::to(&format!("/user/vcards/{id}/edit")).into_response())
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
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, cv_name, name, occupation, template, direction FROM user_cvs WHERE user_id = {uid} ORDER BY id DESC"
    ).select_as::<CvItemRow>().await?;
    let mut html = String::new();
    for r in &rows {
        let dir_badge = if r.direction == 2 {
            "<span class=\"badge badge-ok\">RTL فارسی</span>"
        } else {
            "<span class=\"badge badge-warn\">LTR</span>"
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>#{} · {}</td>\
             <td><a class=\"btn btn-outline\" href=\"/user/cvs/{}/edit\">Edit &amp; Sections</a> \
             <a class=\"btn btn-outline\" href=\"/{}/cv/{}\" target=\"_blank\">View</a> {}</td></tr>",
            esc(&r.cv_name.clone().unwrap_or_default()),
            esc(&r.name.clone().unwrap_or_default()),
            esc(&r.occupation.clone().unwrap_or_default()),
            r.template,
            dir_badge,
            r.id,
            esc(&uname),
            r.id,
            delete_btn(&format!("/user/cvs/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"5\">No CVs yet.</td></tr>"); }
    let tpl_opts = cv_template_options(if rtl { 3 } else { 1 });
    let dir_ltr_sel = if !rtl { " selected" } else { "" };
    let dir_rtl_sel = if rtl { " selected" } else { "" };
    let body = format!(
        r##"<div class="card"><h3>Create CV</h3>
<form method="post" action="/user/cvs/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>CV Title *</label><input name="cv_name" required></div>
  <div class="field"><label>Full Name *</label><input name="name" required></div>
  <div class="field"><label>Occupation</label><input name="occupation"></div>
  <div class="field"><label>Template (1–8)</label><select name="template">{tpl_opts}</select></div>
  <div class="field"><label>Direction</label><select name="direction"><option value="1"{dir_ltr_sel}>LTR (English)</option><option value="2"{dir_rtl_sel}>RTL (فارسی)</option></select></div>
  <div class="field"><label>Accent Color</label><input type="color" name="base_color" value="#0f766e"></div>
</div>
<div class="field"><label>Summary / About Me (saved as initial CV section)</label><textarea name="bio" rows="3"></textarea></div>
<button class="btn" type="submit">Create CV</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Title</th><th>Name</th><th>Occupation</th><th>Template</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"##,
        csrf = esc(&csrf),
    );
    let nav = user_nav("cvs", rtl);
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
    let tpl: i64 = f.get("template").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 8);
    let dir: i64 = if f.get("direction").map(|s| s.trim()) == Some("2") { 2 } else { 1 };
    let base_color = normalize_hex_color(f.get("base_color").map(|s| s.as_str()), "007bff", 20);
    let contact_title = if dir == 2 { "اطلاعات تماس" } else { "Contact Information" };
    let cv_id = db::query!(
        "INSERT INTO user_cvs (user_id, cv_name, direction, name, occupation, base_color, cv_information, contact_title, template, status, created_at, updated_at) \
         VALUES ({uid}, {cname}, {dir}, {name}, {occ}, {base_color}, '[]', {contact_title}, {tpl}, 1, NOW(), NOW())"
    ).insert_returning_id().await?;

    if !bio.is_empty() {
        if let Some(cid) = cv_id {
            let sec_name = if dir == 2 { "خلاصه / درباره من" } else { "Summary" };
            let content_json = build_cv_section_json("0", "", sec_name, "", bio);
            db::query!(
                "INSERT INTO user_cv_sections (user_cv_id, name, icon, `column`, `order`, content, created_at, updated_at) \
                 VALUES ({cid}, {sec_name}, 'fas fa-info-circle', 1, 1, {content_json}, NOW(), NOW())"
            ).insert().await?;
        }
    }

    session.flash("success", "CV created.");
    Ok(Redirect::to("/user/cvs").into_response())
}

pub async fn cvs_edit(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let row = db::query!(
        "SELECT id, cv_name, name, occupation, contact_title, CAST(cv_information AS CHAR) AS cv_information, template, direction, base_color \
         FROM user_cvs WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<CvEditRow>()
    .await?;
    let Some(cv) = row else {
        session.flash("error", "CV not found.");
        return Ok(Redirect::to("/user/cvs").into_response());
    };
    let sections = db::query!(
        "SELECT id, name, icon, `column`, `order`, CAST(content AS CHAR) AS content \
         FROM user_cv_sections WHERE user_cv_id = {id} ORDER BY `column` ASC, `order` ASC, id ASC"
    )
    .select_as::<CvSectionRow>()
    .await?;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let tpl_opts = cv_template_options(cv.template.clamp(1, 8));
    let dir_ltr_sel = if cv.direction != 2 { " selected" } else { "" };
    let dir_rtl_sel = if cv.direction == 2 { " selected" } else { "" };
    let bcol = normalize_hex_color(cv.base_color.as_deref(), "007bff", 20);

    let mut sec_rows = String::new();
    for s in &sections {
        sec_rows.push_str(&format!(
            "<tr><td>{}</td><td>Col {}</td><td>{}</td><td>{}</td></tr>",
            esc(&s.name.clone().unwrap_or_default()),
            s.column,
            s.order,
            delete_btn(&format!("/user/cvs/{}/sections/{}/delete", cv.id, s.id), &csrf),
        ));
    }
    if sec_rows.is_empty() {
        sec_rows.push_str("<tr><td colspan=\"4\">No sections yet. Add one below.</td></tr>");
    }

    let body = format!(
        r##"<div class="card">
  <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:12px">
    <h3 style="margin:0">Edit CV</h3>
    <a class="btn btn-outline" href="/user/cvs">Back to CVs</a>
  </div>
  <form method="post" action="/user/cvs/{id}/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="form-grid">
    <div class="field"><label>CV Title *</label><input name="cv_name" value="{cname}" required></div>
    <div class="field"><label>Full Name *</label><input name="name" value="{name}" required></div>
    <div class="field"><label>Occupation</label><input name="occupation" value="{occ}"></div>
    <div class="field"><label>Contact Title</label><input name="contact_title" value="{ctitle}"></div>
    <div class="field"><label>Template (1–8)</label><select name="template">{tpl_opts}</select></div>
    <div class="field"><label>Direction</label><select name="direction"><option value="1"{dir_ltr_sel}>LTR (English)</option><option value="2"{dir_rtl_sel}>RTL (فارسی)</option></select></div>
    <div class="field"><label>Accent Color</label><input type="color" name="base_color" value="#{bcol}"></div>
  </div>
  <div class="field"><label>Contact Info JSON Array</label><textarea name="cv_information" rows="3" style="font-family:monospace">{cinfo}</textarea></div>
  <button class="btn" type="submit">Save CV</button></form>
</div>
<div class="card">
  <h3>Add CV Section</h3>
  <form method="post" action="/user/cvs/{id}/sections/store"><input type="hidden" name="_token" value="{csrf}">
  <div class="form-grid">
    <div class="field"><label>Section Heading *</label><input name="name" placeholder="سوابق شغلی / Education" required></div>
    <div class="field"><label>Column</label><select name="column"><option value="1">Column 1 (Sidebar)</option><option value="2" selected>Column 2 (Main)</option></select></div>
    <div class="field"><label>Order</label><input type="number" name="order" value="1"></div>
    <div class="field"><label>Entry Title</label><input name="item_title" placeholder="Senior Engineer / پزشک متخصص"></div>
    <div class="field"><label>Subtitle / Organization</label><input name="subtitle"></div>
    <div class="field"><label>Duration</label><input name="duration" placeholder="1400 - 1405"></div>
    <div class="field"><label>Timeline Border</label><select name="left_border"><option value="1">Yes (Timeline)</option><option value="0">No</option></select></div>
  </div>
  <div class="field"><label>Description *</label><textarea name="description" rows="3" required></textarea></div>
  <button class="btn" type="submit">Add Section</button></form>
</div>
<div class="card">
  <h3>Sections</h3>
  <div class="table-wrap"><table><thead><tr><th>Heading</th><th>Column</th><th>Order</th><th>Action</th></tr></thead><tbody>{sec_rows}</tbody></table></div>
</div>"##,
        id = cv.id,
        csrf = esc(&csrf),
        cname = esc(&cv.cv_name.unwrap_or_default()),
        name = esc(&cv.name.unwrap_or_default()),
        occ = esc(&cv.occupation.unwrap_or_default()),
        ctitle = esc(&cv.contact_title.unwrap_or_default()),
        bcol = esc(&bcol),
        cinfo = esc(&cv.cv_information.unwrap_or_else(|| "[]".to_string())),
    );
    let nav = user_nav("cvs", rtl);
    Ok(render_panel(&PanelPage {
        title: "Edit CV", brand: &brand, user_name: &user_name(&u), rtl, base_color: &color,
        csrf: &csrf, flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

pub async fn cvs_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let cname = f.get("cv_name").map(|s| s.trim()).unwrap_or("");
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if cname.is_empty() || name.is_empty() {
        session.flash("error", "CV title and name are required.");
        return Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response());
    }
    let occ = f.get("occupation").map(|s| s.trim()).unwrap_or("");
    let ctitle = f.get("contact_title").map(|s| s.trim()).unwrap_or("Contact Information");
    let tpl: i64 = f.get("template").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 8);
    let dir: i64 = if f.get("direction").map(|s| s.trim()) == Some("2") { 2 } else { 1 };
    let base_color = normalize_hex_color(f.get("base_color").map(|s| s.as_str()), "007bff", 20);
    let cinfo_raw = f.get("cv_information").map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("[]");
    let cinfo = if serde_json::from_str::<serde_json::Value>(cinfo_raw).is_ok() {
        cinfo_raw
    } else {
        "[]"
    };
    db::query!(
        "UPDATE user_cvs SET cv_name = {cname}, name = {name}, occupation = {occ}, contact_title = {ctitle}, \
         cv_information = {cinfo}, template = {tpl}, direction = {dir}, base_color = {base_color}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    ).update().await?;
    session.flash("success", "CV updated.");
    Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response())
}

pub async fn cv_sections_store(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let owns = db::query!("SELECT COUNT(*) FROM user_cvs WHERE id = {id} AND user_id = {uid}")
        .scalar::<i64>().await?.unwrap_or(0);
    if owns == 0 {
        session.flash("error", "CV not found.");
        return Ok(Redirect::to("/user/cvs").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let heading = f.get("name").map(|s| s.trim()).unwrap_or("");
    let desc = f.get("description").map(|s| s.trim()).unwrap_or("");
    if heading.is_empty() || desc.is_empty() {
        session.flash("error", "Section heading and description are required.");
        return Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response());
    }
    let col: i64 = if f.get("column").map(|s| s.trim()) == Some("1") { 1 } else { 2 };
    let order: i64 = f.get("order").and_then(|s| s.parse().ok()).unwrap_or(1);
    let icon = f.get("icon").map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("fas fa-list");
    let lb = f.get("left_border").map(|s| s.trim()).unwrap_or("1");
    let duration = f.get("duration").map(|s| s.trim()).unwrap_or("");
    let item_title = f.get("item_title").map(|s| s.trim()).unwrap_or("");
    let subtitle = f.get("subtitle").map(|s| s.trim()).unwrap_or("");
    let content_json = build_cv_section_json(lb, duration, item_title, subtitle, desc);
    db::query!(
        "INSERT INTO user_cv_sections (user_cv_id, name, icon, `column`, `order`, content, created_at, updated_at) \
         VALUES ({id}, {heading}, {icon}, {col}, {order}, {content_json}, NOW(), NOW())"
    ).insert().await?;
    session.flash("success", "CV section added.");
    Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response())
}

pub async fn cv_sections_delete(
    session: Session,
    site: Section<Site>,
    Params((id, sec_id)): Params<(i64, i64)>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let owns = db::query!("SELECT COUNT(*) FROM user_cvs WHERE id = {id} AND user_id = {uid}")
        .scalar::<i64>().await?.unwrap_or(0);
    if owns > 0 {
        db::query!("DELETE FROM user_cv_sections WHERE id = {sec_id} AND user_cv_id = {id}")
            .delete().await?;
        session.flash("success", "CV section deleted.");
    }
    Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response())
}

pub async fn cvs_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let deleted = db::query!("DELETE FROM user_cvs WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 {
        db::query!("DELETE FROM user_cv_sections WHERE user_cv_id = {id}").delete().await?;
    }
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

    #[test]
    fn build_cv_section_json_produces_backward_compatible_array() {
        let raw = build_cv_section_json("1", "1400-1404", "Lead Rust Dev", "Acme", "Built API");
        let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["left_border"], "1");
        assert_eq!(arr[0]["title"], "Lead Rust Dev");
        assert_eq!(arr[0]["description"], "Built API");
    }
}
