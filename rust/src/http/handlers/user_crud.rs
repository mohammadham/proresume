//! User Panel CRUD modules (SSR, zero Node/React dependency).
//!
//! Every query is scoped strictly to `user_id` from the authenticated session
//! and guarded by package feature & quota checks (`permissions::`).
//! - Skills: `/user/skills`, `store`, `{id}/update`, `{id}/delete`
//! - Services: `/user/services`, `store`, `{id}/update`, `{id}/delete`
//! - Portfolio Categories: `/user/portfolio-categories`, `store`, `{id}/update`, `{id}/delete`
//! - Portfolios: `/user/portfolios`, `store`, `{id}/update`, `{id}/delete`
//! - Socials: `/user/socials`, `store`, `{id}/update`, `{id}/delete`
//! - Appointments: `/user/appointments`, `{id}/status`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::http::handlers::user_panel::{
    check_limit_for_update, feature_banner_html, quota_badge_html, render_user_panel,
};
use crate::support::helpers;
use crate::support::permissions::{self, LimitResource};
use crate::support::ssr::{esc, panel_brand, user_nav, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UserLangOptRow {
    id: i64,
    name: String,
    is_default: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SkillItemRow {
    id: i64,
    title: Option<String>,
    percentage: i64,
    color: Option<String>,
    serial_number: i64,
    language_id: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ServiceItemRow {
    id: i64,
    name: Option<String>,
    image: String,
    content: String,
    serial_number: i64,
    featured: i64,
    detail_page: i64,
    lang_id: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PortfolioCatRow {
    id: i64,
    name: Option<String>,
    status: i64,
    language_id: i64,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PortfolioItemRow {
    id: i64,
    title: Option<String>,
    image: Option<String>,
    content: Option<String>,
    serial_number: i64,
    featured: i64,
    language_id: i64,
    category_id: Option<i64>,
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

#[laravel::input]
#[validate(anyone)]
pub struct ServiceFormInput {
    pub name: Option<String>,
    pub content: Option<String>,
    pub serial_number: Option<String>,
    pub featured: Option<String>,
    pub detail_page: Option<String>,
    pub lang_id: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct PortfolioFormInput {
    pub title: Option<String>,
    pub content: Option<String>,
    pub serial_number: Option<String>,
    pub featured: Option<String>,
    pub category_id: Option<String>,
    pub language_id: Option<String>,
    pub image: Option<UploadedFile>,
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
    db::query!("SELECT id FROM user_languages WHERE user_id = {uid} ORDER BY is_default DESC, id ASC LIMIT 1")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
}

async fn user_languages_list(uid: i64) -> Vec<UserLangOptRow> {
    db::query!(
        "SELECT id, name, is_default FROM user_languages WHERE user_id = {uid} ORDER BY is_default DESC, id ASC"
    )
    .select_as::<UserLangOptRow>()
    .await
    .unwrap_or_default()
}

async fn resolve_lang_id(uid: i64, raw: Option<&str>) -> i64 {
    if let Some(lid) = raw.and_then(|s| s.trim().parse::<i64>().ok()).filter(|&id| id > 0) {
        let owns = db::query!("SELECT COUNT(*) FROM user_languages WHERE id = {lid} AND user_id = {uid}")
            .scalar::<i64>()
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        if owns > 0 {
            return lid;
        }
    }
    default_user_lang(uid).await
}

fn lang_select_options(langs: &[UserLangOptRow], selected: i64) -> String {
    if langs.is_empty() {
        return "<option value=\"0\">Default</option>".to_string();
    }
    langs
        .iter()
        .map(|l| {
            let sel = if l.id == selected || (selected == 0 && l.is_default == 1) {
                " selected"
            } else {
                ""
            };
            format!("<option value=\"{}\"{}>{}</option>", l.id, sel, esc(&l.name))
        })
        .collect::<Vec<_>>()
        .join("")
}

fn has_uploaded_file(file: &Option<UploadedFile>) -> bool {
    file.as_ref()
        .map(|f| f.size() > 0 || !f.client_name().is_empty())
        .unwrap_or(false)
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
    let cleaned = out.trim_matches('-').to_string();
    if cleaned.is_empty() {
        format!("item-{}", laravel::str::random(6).to_ascii_lowercase())
    } else {
        cleaned
    }
}

fn delete_btn(action: &str, csrf: &str) -> String {
    format!(
        "<form method=\"post\" action=\"{}\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form>",
        esc(action),
        esc(csrf),
    )
}

fn thumb_html(dir: &str, file: &str) -> String {
    let f = file.trim();
    if f.is_empty() {
        return "<span style=\"color:var(--muted);font-size:12px\">—</span>".to_string();
    }
    format!(
        "<img src=\"/{}/{}\" alt=\"\" style=\"width:48px;height:48px;object-fit:cover;border-radius:8px;border:1px solid var(--border)\">",
        dir.trim_matches('/'),
        esc(f)
    )
}

// ---------- Skills ----------

pub async fn skills_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let gate_banner = feature_banner_html(uid, "Skill").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::Skills).await;

    let rows = db::query!(
        "SELECT id, title, percentage, color, serial_number, language_id \
         FROM user_skills WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<SkillItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let title_val = r.title.clone().unwrap_or_default();
        let col_val = helpers::normalize_hex_color(r.color.as_deref().unwrap_or("007bff"), "007bff");
        let l_opts = lang_select_options(&langs, r.language_id);
        html.push_str(&format!(
            r##"<tr>
  <td>{title}</td>
  <td>{pct}%</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/skills/{id}/update" class="card" style="margin-top:8px;min-width:260px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Title *</label><input name="title" value="{title}" required></div>
        <div class="field"><label>Percentage (0-100)</label><input type="number" min="0" max="100" name="percentage" value="{pct}" required></div>
        <div class="field"><label>Color</label><input type="color" name="color" value="#{col}"></div>
        <div class="field"><label>Language</label><select name="language_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"##,
            id = r.id,
            title = esc(&title_val),
            pct = r.percentage,
            serial = r.serial_number,
            col = esc(&col_val),
            l_opts = l_opts,
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/skills/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No skills yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r##"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Skills Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Skill</h3>
<form method="post" action="/user/skills/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Percentage (0-100) *</label><input type="number" min="0" max="100" name="percentage" value="80" required></div>
  <div class="field"><label>Color</label><input type="color" name="color" value="#007bff"></div>
  <div class="field"><label>Language</label><select name="language_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Skill</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Title</th><th>Level</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"##,
        csrf = esc(&csrf),
    );
    let nav = user_nav("skills", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Skills",
            brand: &brand,
            user_name: &user_name(&u),
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
    ))
}

pub async fn skills_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Skill").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/skills").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::Skills).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/skills").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() {
        session.flash("error", "Skill title is required.");
        return Ok(Redirect::to("/user/skills").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("language_id").map(|s| s.as_str())).await;
    let slug = slugify(title);
    let percentage: i64 = f.get("percentage").and_then(|s| s.parse().ok()).unwrap_or(0).clamp(0, 100);
    let color = helpers::normalize_hex_color(f.get("color").map(|s| s.as_str()).unwrap_or("007bff"), "007bff");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_skills (user_id, language_id, title, slug, percentage, color, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {title}, {slug}, {percentage}, {color}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Skill added.");
    Ok(Redirect::to("/user/skills").into_response())
}

pub async fn skills_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Skill").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/skills").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::Skills).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/skills").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let title = f.get("title").map(|s| s.trim()).unwrap_or("");
    if title.is_empty() {
        session.flash("error", "Skill title is required.");
        return Ok(Redirect::to("/user/skills").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("language_id").map(|s| s.as_str())).await;
    let slug = slugify(title);
    let percentage: i64 = f.get("percentage").and_then(|s| s.parse().ok()).unwrap_or(0).clamp(0, 100);
    let color = helpers::normalize_hex_color(f.get("color").map(|s| s.as_str()).unwrap_or("007bff"), "007bff");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "UPDATE user_skills SET language_id = {lid}, title = {title}, slug = {slug}, percentage = {percentage}, \
         color = {color}, serial_number = {serial}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Skill updated.");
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
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let gate_banner = feature_banner_html(uid, "Service").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::Services).await;

    let rows = db::query!(
        "SELECT id, name, image, CAST(content AS CHAR) AS content, serial_number, featured, detail_page, lang_id \
         FROM user_services WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<ServiceItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let name_val = r.name.clone().unwrap_or_default();
        let l_opts = lang_select_options(&langs, r.lang_id);
        let feat_chk = if r.featured == 1 { " checked" } else { "" };
        let dp_yes = if r.detail_page == 1 { " selected" } else { "" };
        let dp_no = if r.detail_page == 0 { " selected" } else { "" };
        html.push_str(&format!(
            r#"<tr>
  <td>{thumb}</td>
  <td>{name}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/services/{id}/update" enctype="multipart/form-data" class="card" style="margin-top:8px;min-width:290px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Name *</label><input name="name" value="{name}" required></div>
        <div class="field"><label>Replace Image (JPG/PNG)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
        <div class="field"><label>Language</label><select name="lang_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <div class="field"><label>Detail Page</label><select name="detail_page"><option value="1"{dp_yes}>Enabled</option><option value="0"{dp_no}>Disabled</option></select></div>
        <label style="display:inline-flex;gap:6px;align-items:center;margin-bottom:8px"><input type="checkbox" name="featured" value="1"{feat_chk}> Featured</label>
        <div class="field"><label>Description</label><textarea name="content" rows="3">{content}</textarea></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            thumb = thumb_html("assets/front/img/user/services", &r.image),
            name = esc(&name_val),
            serial = r.serial_number,
            csrf = esc(&csrf),
            l_opts = l_opts,
            dp_yes = dp_yes,
            dp_no = dp_no,
            feat_chk = feat_chk,
            content = esc(&r.content),
            del = delete_btn(&format!("/user/services/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No services yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Services Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Service</h3>
<form method="post" action="/user/services/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Image (JPG/PNG, max 5MB)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
  <div class="field"><label>Language</label><select name="lang_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
  <div class="field"><label>Detail Page</label><select name="detail_page"><option value="1">Enabled</option><option value="0">Disabled</option></select></div>
</div>
<label style="display:inline-flex;gap:6px;align-items:center;margin-bottom:10px"><input type="checkbox" name="featured" value="1"> Featured</label>
<div class="field"><label>Description</label><textarea name="content" rows="3"></textarea></div>
<button class="btn" type="submit">Add Service</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Image</th><th>Name</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("services", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Services",
            brand: &brand,
            user_name: &user_name(&u),
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
    ))
}

pub async fn services_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Service").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/services").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::Services).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/services").into_response());
    }
    let input = match request.validate::<ServiceFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid service submission.");
            return Ok(Redirect::to("/user/services").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    if name.is_empty() {
        session.flash("error", "Service name is required.");
        return Ok(Redirect::to("/user/services").into_response());
    }
    let image = if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/services",
            "srv",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => f,
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/services").into_response());
            }
        }
    } else {
        String::new()
    };
    let lid = resolve_lang_id(uid, input.lang_id.as_deref()).await;
    let slug = slugify(&name);
    let content = input.content.as_deref().unwrap_or("").trim().to_string();
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    let featured: i64 = if input.featured.as_deref().map(str::trim) == Some("1") { 1 } else { 0 };
    let detail_page: i64 = if input.detail_page.as_deref().map(str::trim) == Some("0") { 0 } else { 1 };
    db::query!(
        "INSERT INTO user_services (user_id, lang_id, image, icon, name, slug, content, serial_number, detail_page, featured, created_at, updated_at) \
         VALUES ({uid}, {lid}, {image}, '', {name}, {slug}, {content}, {serial}, {detail_page}, {featured}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Service added.");
    Ok(Redirect::to("/user/services").into_response())
}

pub async fn services_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Service").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/services").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::Services).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/services").into_response());
    }
    let existing_image = db::query!("SELECT image FROM user_services WHERE id = {id} AND user_id = {uid} LIMIT 1")
        .scalar::<String>()
        .await?;
    let Some(old_image) = existing_image else {
        session.flash("error", "Service not found.");
        return Ok(Redirect::to("/user/services").into_response());
    };
    let input = match request.validate::<ServiceFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid service submission.");
            return Ok(Redirect::to("/user/services").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    if name.is_empty() {
        session.flash("error", "Service name is required.");
        return Ok(Redirect::to("/user/services").into_response());
    }
    let mut new_image = old_image.clone();
    let mut replaced = false;
    if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/services",
            "srv",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_image = f;
                replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/services").into_response());
            }
        }
    }
    let lid = resolve_lang_id(uid, input.lang_id.as_deref()).await;
    let slug = slugify(&name);
    let content = input.content.as_deref().unwrap_or("").trim().to_string();
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    let featured: i64 = if input.featured.as_deref().map(str::trim) == Some("1") { 1 } else { 0 };
    let detail_page: i64 = if input.detail_page.as_deref().map(str::trim) == Some("0") { 0 } else { 1 };
    db::query!(
        "UPDATE user_services SET lang_id = {lid}, image = {new_image}, name = {name}, slug = {slug}, \
         content = {content}, serial_number = {serial}, detail_page = {detail_page}, featured = {featured}, \
         updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    if replaced && !old_image.is_empty() && old_image != new_image {
        helpers::delete_stored_upload_if_local("assets/front/img/user/services", &old_image).await;
    }
    session.flash("success", "Service updated.");
    Ok(Redirect::to("/user/services").into_response())
}

pub async fn services_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_img = db::query!("SELECT image FROM user_services WHERE id = {id} AND user_id = {uid} LIMIT 1")
        .scalar::<String>()
        .await?
        .unwrap_or_default();
    let deleted = db::query!("DELETE FROM user_services WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 && !old_img.is_empty() {
        helpers::delete_stored_upload_if_local("assets/front/img/user/services", &old_img).await;
    }
    session.flash("success", "Service deleted.");
    Ok(Redirect::to("/user/services").into_response())
}

// ---------- Portfolio Categories ----------

pub async fn portfolio_categories_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let gate_banner = feature_banner_html(uid, "Portfolio").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::PortfolioCategories).await;

    let rows = db::query!(
        "SELECT id, name, status, language_id, serial_number \
         FROM user_portfolio_categories WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<PortfolioCatRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let name_val = r.name.clone().unwrap_or_default();
        let l_opts = lang_select_options(&langs, r.language_id);
        let st_badge = if r.status == 1 {
            "<span class=\"badge badge-ok\">Active</span>"
        } else {
            "<span class=\"badge badge-warn\">Inactive</span>"
        };
        let st_1 = if r.status == 1 { " selected" } else { "" };
        let st_0 = if r.status == 0 { " selected" } else { "" };
        html.push_str(&format!(
            r#"<tr>
  <td>{name}</td>
  <td>{st_badge}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/portfolio-categories/{id}/update" class="card" style="margin-top:8px;min-width:250px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Name *</label><input name="name" value="{name}" required></div>
        <div class="field"><label>Language</label><select name="language_id">{l_opts}</select></div>
        <div class="field"><label>Status</label><select name="status"><option value="1"{st_1}>Active</option><option value="0"{st_0}>Inactive</option></select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            name = esc(&name_val),
            st_badge = st_badge,
            serial = r.serial_number,
            csrf = esc(&csrf),
            l_opts = l_opts,
            st_1 = st_1,
            st_0 = st_0,
            del = delete_btn(&format!("/user/portfolio-categories/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No portfolio categories yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Portfolio Categories Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Portfolio Category</h3>
<form method="post" action="/user/portfolio-categories/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Language</label><select name="language_id">{add_langs}</select></div>
  <div class="field"><label>Status</label><select name="status"><option value="1">Active</option><option value="0">Inactive</option></select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Category</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Name</th><th>Status</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("portfolio-categories", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Portfolio Categories",
            brand: &brand,
            user_name: &user_name(&u),
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
    ))
}

pub async fn portfolio_categories_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Portfolio").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/portfolio-categories").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::PortfolioCategories).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/portfolio-categories").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() {
        session.flash("error", "Category name is required.");
        return Ok(Redirect::to("/user/portfolio-categories").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("language_id").map(|s| s.as_str())).await;
    let status: i64 = if f.get("status").map(|s| s.trim()) == Some("0") { 0 } else { 1 };
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_portfolio_categories (user_id, language_id, name, status, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {name}, {status}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Portfolio category added.");
    Ok(Redirect::to("/user/portfolio-categories").into_response())
}

pub async fn portfolio_categories_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Portfolio").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/portfolio-categories").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::PortfolioCategories).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/portfolio-categories").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() {
        session.flash("error", "Category name is required.");
        return Ok(Redirect::to("/user/portfolio-categories").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("language_id").map(|s| s.as_str())).await;
    let status: i64 = if f.get("status").map(|s| s.trim()) == Some("0") { 0 } else { 1 };
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "UPDATE user_portfolio_categories SET language_id = {lid}, name = {name}, status = {status}, \
         serial_number = {serial}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Portfolio category updated.");
    Ok(Redirect::to("/user/portfolio-categories").into_response())
}

pub async fn portfolio_categories_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_portfolio_categories WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await?;
    session.flash("success", "Portfolio category deleted.");
    Ok(Redirect::to("/user/portfolio-categories").into_response())
}

// ---------- Portfolios ----------

fn cat_select_options(cats: &[PortfolioCatRow], selected: Option<i64>) -> String {
    let mut out = String::from("<option value=\"\">— Uncategorized —</option>");
    for c in cats {
        let sel = if selected == Some(c.id) { " selected" } else { "" };
        out.push_str(&format!(
            "<option value=\"{}\"{}>{}</option>",
            c.id,
            sel,
            esc(c.name.as_deref().unwrap_or(""))
        ));
    }
    out
}

pub async fn portfolios_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let cats = db::query!(
        "SELECT id, name, status, language_id, serial_number FROM user_portfolio_categories WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<PortfolioCatRow>()
    .await
    .unwrap_or_default();
    let gate_banner = feature_banner_html(uid, "Portfolio").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::Portfolios).await;

    let rows = db::query!(
        "SELECT id, title, image, CAST(content AS CHAR) AS content, serial_number, featured, language_id, category_id \
         FROM user_portfolios WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<PortfolioItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let title_val = r.title.clone().unwrap_or_default();
        let img_val = r.image.clone().unwrap_or_default();
        let l_opts = lang_select_options(&langs, r.language_id);
        let c_opts = cat_select_options(&cats, r.category_id);
        let feat_chk = if r.featured == 1 { " checked" } else { "" };
        html.push_str(&format!(
            r#"<tr>
  <td>{thumb}</td>
  <td>{title}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/portfolios/{id}/update" enctype="multipart/form-data" class="card" style="margin-top:8px;min-width:290px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Title *</label><input name="title" value="{title}" required></div>
        <div class="field"><label>Replace Image (JPG/PNG)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
        <div class="field"><label>Category</label><select name="category_id">{c_opts}</select></div>
        <div class="field"><label>Language</label><select name="language_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <label style="display:inline-flex;gap:6px;align-items:center;margin-bottom:8px"><input type="checkbox" name="featured" value="1"{feat_chk}> Featured</label>
        <div class="field"><label>Content</label><textarea name="content" rows="3">{content}</textarea></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            thumb = thumb_html("assets/front/img/user/portfolios", &img_val),
            title = esc(&title_val),
            serial = r.serial_number,
            csrf = esc(&csrf),
            c_opts = c_opts,
            l_opts = l_opts,
            feat_chk = feat_chk,
            content = esc(r.content.as_deref().unwrap_or("")),
            del = delete_btn(&format!("/user/portfolios/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No portfolio items yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let add_cats = cat_select_options(&cats, None);
    let body = format!(
        r#"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Portfolios Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Portfolio Item</h3>
<form method="post" action="/user/portfolios/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Image (JPG/PNG, max 5MB)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
  <div class="field"><label>Category</label><select name="category_id">{add_cats}</select></div>
  <div class="field"><label>Language</label><select name="language_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<label style="display:inline-flex;gap:6px;align-items:center;margin-bottom:10px"><input type="checkbox" name="featured" value="1"> Featured</label>
<div class="field"><label>Content</label><textarea name="content" rows="3"></textarea></div>
<button class="btn" type="submit">Add Portfolio</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Image</th><th>Title</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("portfolios", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Portfolios",
            brand: &brand,
            user_name: &user_name(&u),
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
    ))
}

async fn resolve_portfolio_cat_id(uid: i64, raw: Option<&str>) -> Option<i64> {
    let cid = raw.and_then(|s| s.trim().parse::<i64>().ok()).filter(|&id| id > 0)?;
    let owns = db::query!(
        "SELECT COUNT(*) FROM user_portfolio_categories WHERE id = {cid} AND user_id = {uid}"
    )
    .scalar::<i64>()
    .await
    .ok()
    .flatten()
    .unwrap_or(0);
    if owns > 0 { Some(cid) } else { None }
}

pub async fn portfolios_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Portfolio").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/portfolios").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::Portfolios).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/portfolios").into_response());
    }
    let input = match request.validate::<PortfolioFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid portfolio submission.");
            return Ok(Redirect::to("/user/portfolios").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() {
        session.flash("error", "Portfolio title is required.");
        return Ok(Redirect::to("/user/portfolios").into_response());
    }
    let image = if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/portfolios",
            "pf",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => f,
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/portfolios").into_response());
            }
        }
    } else {
        String::new()
    };
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let cat_id = resolve_portfolio_cat_id(uid, input.category_id.as_deref()).await;
    let slug = slugify(&title);
    let content = input.content.as_deref().unwrap_or("").trim().to_string();
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    let featured: i64 = if input.featured.as_deref().map(str::trim) == Some("1") { 1 } else { 0 };
    db::query!(
        "INSERT INTO user_portfolios (user_id, language_id, category_id, title, slug, image, content, serial_number, featured, created_at, updated_at) \
         VALUES ({uid}, {lid}, {cat_id}, {title}, {slug}, {image}, {content}, {serial}, {featured}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Portfolio item added.");
    Ok(Redirect::to("/user/portfolios").into_response())
}

pub async fn portfolios_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Portfolio").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/portfolios").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::Portfolios).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/portfolios").into_response());
    }
    let existing_row = db::query!(
        "SELECT COALESCE(image, '') FROM user_portfolios WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(old_image) = existing_row else {
        session.flash("error", "Portfolio item not found.");
        return Ok(Redirect::to("/user/portfolios").into_response());
    };
    let input = match request.validate::<PortfolioFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid portfolio submission.");
            return Ok(Redirect::to("/user/portfolios").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() {
        session.flash("error", "Portfolio title is required.");
        return Ok(Redirect::to("/user/portfolios").into_response());
    }
    let mut new_image = old_image.clone();
    let mut replaced = false;
    if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/portfolios",
            "pf",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_image = f;
                replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/portfolios").into_response());
            }
        }
    }
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let cat_id = resolve_portfolio_cat_id(uid, input.category_id.as_deref()).await;
    let slug = slugify(&title);
    let content = input.content.as_deref().unwrap_or("").trim().to_string();
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    let featured: i64 = if input.featured.as_deref().map(str::trim) == Some("1") { 1 } else { 0 };
    db::query!(
        "UPDATE user_portfolios SET language_id = {lid}, category_id = {cat_id}, title = {title}, slug = {slug}, \
         image = {new_image}, content = {content}, serial_number = {serial}, featured = {featured}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    if replaced && !old_image.is_empty() && old_image != new_image {
        helpers::delete_stored_upload_if_local("assets/front/img/user/portfolios", &old_image).await;
    }
    session.flash("success", "Portfolio item updated.");
    Ok(Redirect::to("/user/portfolios").into_response())
}

pub async fn portfolios_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_img = db::query!(
        "SELECT COALESCE(image, '') FROM user_portfolios WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let deleted = db::query!("DELETE FROM user_portfolios WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 && !old_img.is_empty() {
        helpers::delete_stored_upload_if_local("assets/front/img/user/portfolios", &old_img).await;
    }
    session.flash("success", "Portfolio item deleted.");
    Ok(Redirect::to("/user/portfolios").into_response())
}

// ---------- Social Links ----------

pub async fn socials_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, icon, url, serial_number FROM user_socials WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<SocialItemRow>()
    .await?;
    let mut html = String::new();
    for r in &rows {
        let icon_val = r.icon.clone().unwrap_or_default();
        let url_val = r.url.clone().unwrap_or_default();
        html.push_str(&format!(
            r#"<tr>
  <td>{icon}</td>
  <td>{url}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/socials/{id}/update" class="card" style="margin-top:8px;min-width:260px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Icon Class *</label><input name="icon" value="{icon}" required></div>
        <div class="field"><label>URL *</label><input name="url" type="url" value="{url}" required></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            icon = esc(&icon_val),
            url = esc(&url_val),
            serial = r.serial_number,
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/socials/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No social links yet.</td></tr>");
    }
    let body = format!(
        r#"<div class="card"><h3>Add Social Link</h3>
<form method="post" action="/user/socials/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Icon Class *</label><input name="icon" placeholder="fab fa-instagram" required></div>
  <div class="field"><label>URL *</label><input name="url" type="url" placeholder="https://..." required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Link</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Icon</th><th>URL</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("socials", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Social Links",
            brand: &brand,
            user_name: &user_name(&u),
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
    ))
}

pub async fn socials_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let icon = f.get("icon").map(|s| s.trim()).unwrap_or("");
    let raw_url = f.get("url").map(|s| s.trim()).unwrap_or("");
    if icon.is_empty() || raw_url.is_empty() {
        session.flash("error", "Icon and URL are required.");
        return Ok(Redirect::to("/user/socials").into_response());
    }
    let url = helpers::safe_http_url(raw_url, false);
    if url == "#" {
        session.flash("error", "Please enter a valid http:// or https:// URL.");
        return Ok(Redirect::to("/user/socials").into_response());
    }
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_socials (user_id, icon, url, serial_number, created_at, updated_at) \
         VALUES ({uid}, {icon}, {url}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Social link added.");
    Ok(Redirect::to("/user/socials").into_response())
}

pub async fn socials_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let icon = f.get("icon").map(|s| s.trim()).unwrap_or("");
    let raw_url = f.get("url").map(|s| s.trim()).unwrap_or("");
    if icon.is_empty() || raw_url.is_empty() {
        session.flash("error", "Icon and URL are required.");
        return Ok(Redirect::to("/user/socials").into_response());
    }
    let url = helpers::safe_http_url(raw_url, false);
    if url == "#" {
        session.flash("error", "Please enter a valid http:// or https:// URL.");
        return Ok(Redirect::to("/user/socials").into_response());
    }
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "UPDATE user_socials SET icon = {icon}, url = {url}, serial_number = {serial}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Social link updated.");
    Ok(Redirect::to("/user/socials").into_response())
}

pub async fn socials_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_socials WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Social link deleted.");
    Ok(Redirect::to("/user/socials").into_response())
}

// ---------- Appointments (legacy fallback) ----------

pub async fn appointments_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT ab.id, ab.name, ab.email, COALESCE(ab.phone, c.contact_number, '') AS phone, \
                CAST(ab.date AS CHAR) AS date, ab.time, ab.status \
         FROM appointment_bookings ab \
         LEFT JOIN customers c ON c.id = ab.customer_id \
         WHERE ab.user_id = {uid} ORDER BY ab.id DESC LIMIT 100"
    )
    .select_as::<AppointmentRow>()
    .await?;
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
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"6\">No appointments found.</td></tr>");
    }
    let body = format!(
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>Name</th><th>Email</th><th>Phone</th><th>Slot</th><th>Status</th><th>Update</th></tr></thead><tbody>{}</tbody></table></div></div>",
        html
    );
    let nav = user_nav("appointments", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Appointments",
            brand: &brand,
            user_name: &user_name(&u),
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
    ))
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
        .update()
        .await?;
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
