//! Additional User Panel CRUD modules (SSR, zero Node/React dependency).
//!
//! Strictly scoped to `user_id` from the authenticated session and guarded by
//! package feature & quota checks (`permissions::`).
//! - Settings & PDF CV: `/user/basic-settings`, `update`, `/user/cv-upload`, `/user/cv-delete`
//! - Experiences: `/user/job-experiences`, `store`, `{id}/update`, `{id}/delete`
//! - Educations: `/user/educations`, `store`, `{id}/update`, `{id}/delete`
//! - Achievements: `/user/achievements`, `store`, `{id}/update`, `{id}/delete`
//! - Testimonials: `/user/testimonials`, `store`, `{id}/update`, `{id}/delete`
//! - Blog Categories: `/user/blog-categories`, `store`, `{id}/update`, `{id}/delete`
//! - Blogs: `/user/blogs`, `store`, `{id}/update`, `{id}/delete`
//! - vCards: `/user/vcards`, `store`, `{id}/edit`, `{id}/update`, `{id}/delete`
//! - CVs: `/user/cvs`, `store`, `{id}/edit`, `{id}/update`, sections, `{id}/delete`
//! - Languages: `/user/languages`, `store`, `{id}/update`, `{id}/delete`
//! - Galleries: `/user/galleries`, `store`, `{id}/update`, `{id}/delete`
//! - Work Processes: `/user/work-processes`, `store`, `{id}/update`, `{id}/delete`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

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
    code: String,
    is_default: i64,
    rtl: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardItemRow {
    id: i64,
    vcard_name: Option<String>,
    name: Option<String>,
    occupation: Option<String>,
    profile_image: Option<String>,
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
    profile_image: Option<String>,
    cover_image: Option<String>,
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
    image: Option<String>,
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
    image: Option<String>,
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
    content: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    is_continue: i64,
    serial_number: i64,
    lang_id: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct EduItemRow {
    id: i64,
    degree_name: Option<String>,
    short_description: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    serial_number: i64,
    lang_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AchItemRow {
    id: i64,
    title: Option<String>,
    subtitle: Option<String>,
    symbol: Option<String>,
    image: Option<String>,
    count: Option<i64>,
    serial_number: i64,
    language_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TestiItemRow {
    id: i64,
    image: String,
    name: Option<String>,
    occupation: Option<String>,
    content: Option<String>,
    serial_number: i64,
    lang_id: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BlogCatRow {
    id: i64,
    name: Option<String>,
    status: i64,
    language_id: i64,
    serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BlogItemRow {
    id: i64,
    title: Option<String>,
    image: Option<String>,
    content: Option<String>,
    serial_number: i64,
    language_id: i64,
    category_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct GalleryItemRow {
    id: i64,
    name: Option<String>,
    image: Option<String>,
    serial_number: Option<i64>,
    language_id: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct WorkProcessItemRow {
    id: i64,
    title: Option<String>,
    subtitle: Option<String>,
    image: Option<String>,
    serial_number: Option<i64>,
    language_id: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UserSettingRow {
    id: i64,
    theme: Option<String>,
    base_color: Option<String>,
    secondary_base_color: Option<String>,
    website_title: Option<String>,
    logo: Option<String>,
    favicon: Option<String>,
    preloader: Option<String>,
    cv: Option<String>,
    cv_original: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct UserBasicSettingsInput {
    pub website_title: Option<String>,
    pub theme: Option<String>,
    pub base_color: Option<String>,
    pub secondary_base_color: Option<String>,
    pub logo: Option<UploadedFile>,
    pub favicon: Option<UploadedFile>,
    pub preloader: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct CvPdfUploadInput {
    pub cv: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct AchievementFormInput {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub symbol: Option<String>,
    pub count: Option<String>,
    pub serial_number: Option<String>,
    pub language_id: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct TestimonialFormInput {
    pub name: Option<String>,
    pub occupation: Option<String>,
    pub content: Option<String>,
    pub serial_number: Option<String>,
    pub lang_id: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct BlogFormInput {
    pub title: Option<String>,
    pub content: Option<String>,
    pub category_id: Option<String>,
    pub language_id: Option<String>,
    pub serial_number: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct VcardFormInput {
    pub vcard_name: Option<String>,
    pub name: Option<String>,
    pub template: Option<String>,
    pub direction: Option<String>,
    pub base_color: Option<String>,
    pub occupation: Option<String>,
    pub company: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub website_url: Option<String>,
    pub address: Option<String>,
    pub introduction: Option<String>,
    pub about: Option<String>,
    pub profile_image: Option<UploadedFile>,
    pub cover_image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct CvFormInput {
    pub cv_name: Option<String>,
    pub name: Option<String>,
    pub occupation: Option<String>,
    pub contact_title: Option<String>,
    pub cv_information: Option<String>,
    pub template: Option<String>,
    pub direction: Option<String>,
    pub base_color: Option<String>,
    pub bio: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct GalleryFormInput {
    pub name: Option<String>,
    pub language_id: Option<String>,
    pub serial_number: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct WorkProcessFormInput {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub language_id: Option<String>,
    pub serial_number: Option<String>,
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
        "SELECT id, name, code, is_default, rtl FROM user_languages WHERE user_id = {uid} ORDER BY is_default DESC, id ASC"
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
    let cleaned = out.trim_matches('-').to_string();
    if cleaned.is_empty() {
        format!("item-{}", laravel::str::random(6).to_ascii_lowercase())
    } else {
        cleaned
    }
}

async fn require_active_membership(uid: i64) -> Result<(), String> {
    if permissions::user_package(uid).await.map_err(|e| e.to_string())?.is_some() {
        Ok(())
    } else {
        Err("Your membership has expired or is inactive. Please renew or extend your package.".to_string())
    }
}

// ---------- Basic Settings & PDF Resume Upload ----------

pub async fn settings_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let s = db::query!(
        "SELECT id, theme, base_color, secondary_base_color, website_title, \
                CAST(logo AS CHAR) AS logo, CAST(favicon AS CHAR) AS favicon, preloader, \
                CAST(cv AS CHAR) AS cv, cv_original \
         FROM user_basic_settings WHERE user_id = {uid} LIMIT 1"
    )
    .select_one_as::<UserSettingRow>()
    .await?;

    let (theme, bcolor, scolor, wtitle, logo, favicon, preloader, cv_file, cv_orig) = match s {
        Some(r) => (
            r.theme.unwrap_or_else(|| "home_one".to_string()),
            r.base_color.unwrap_or_else(|| "007bff".to_string()),
            r.secondary_base_color.unwrap_or_else(|| "0f766e".to_string()),
            r.website_title.unwrap_or_default(),
            r.logo.unwrap_or_default(),
            r.favicon.unwrap_or_default(),
            r.preloader.unwrap_or_default(),
            r.cv.unwrap_or_default(),
            r.cv_original.unwrap_or_default(),
        ),
        None => (
            "home_one".to_string(),
            "007bff".to_string(),
            "0f766e".to_string(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ),
    };
    let bcolor_norm = helpers::normalize_hex_color(&bcolor, "007bff");
    let scolor_norm = helpers::normalize_hex_color(&scolor, "0f766e");

    let logo_prev = thumb_html("assets/front/img/user", &logo);
    let fav_prev = thumb_html("assets/front/img/user", &favicon);
    let pre_prev = thumb_html("assets/front/img/user", &preloader);

    let cv_status_html = if !cv_file.is_empty() {
        let label = if cv_orig.is_empty() { &cv_file } else { &cv_orig };
        format!(
            r#"<div style="display:flex;flex-wrap:wrap;align-items:center;gap:10px;margin-bottom:14px;padding:10px;background:#f8fafc;border-radius:8px;border:1px solid var(--border)">
  <span class="badge badge-ok">Uploaded</span>
  <span>{label}</span>
  <a class="btn btn-outline" href="/assets/front/img/user/cv/{cv_file}">Download PDF</a>
  <form method="post" action="/user/cv-delete" style="margin:0">
    <input type="hidden" name="_token" value="{csrf}">
    <button class="btn btn-outline" type="submit">Delete PDF</button>
  </form>
</div>"#,
            label = esc(label),
            cv_file = esc(&cv_file),
            csrf = esc(&csrf),
        )
    } else {
        "<p style=\"color:var(--muted);margin-top:0\">No PDF resume uploaded yet.</p>".to_string()
    };

    let body = format!(
        r##"<div class="card" style="max-width:760px"><h3>Microsite Settings</h3>
<form method="post" action="/user/basic-settings/update" enctype="multipart/form-data">
  <input type="hidden" name="_token" value="{csrf}">
  <div class="form-grid">
    <div class="field"><label>Website Title</label><input name="website_title" value="{wtitle}"></div>
    <div class="field"><label>Theme</label><input name="theme" value="{theme}"></div>
    <div class="field"><label>Primary Brand Color</label><input type="color" name="base_color" value="#{bcolor}"></div>
    <div class="field"><label>Secondary Color</label><input type="color" name="secondary_base_color" value="#{scolor}"></div>
    <div class="field"><label>Logo (JPG/PNG, max 5MB)</label>{logo_prev}<input type="file" name="logo" accept="image/png,image/jpeg"></div>
    <div class="field"><label>Favicon (JPG/PNG, max 5MB)</label>{fav_prev}<input type="file" name="favicon" accept="image/png,image/jpeg"></div>
    <div class="field"><label>Preloader (JPG/PNG/GIF/WebP, max 5MB)</label>{pre_prev}<input type="file" name="preloader" accept="image/png,image/jpeg,image/gif,image/webp"></div>
  </div>
  <button class="btn" type="submit">Save Settings</button>
</form></div>
<div class="card" id="cv" style="max-width:760px">
  <h3>Resume PDF (CV Upload)</h3>
  {cv_status_html}
  <form method="post" action="/user/cv-upload" enctype="multipart/form-data">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="field"><label>Upload Resume PDF (.pdf, max 10MB)</label><input type="file" name="cv" accept="application/pdf,.pdf" required></div>
    <button class="btn" type="submit">Upload PDF Resume</button>
  </form>
</div>"##,
        csrf = esc(&csrf),
        wtitle = esc(&wtitle),
        theme = esc(&theme),
        bcolor = esc(&bcolor_norm),
        scolor = esc(&scolor_norm),
    );
    let nav = user_nav("settings", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Site Settings",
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

pub async fn settings_update(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let input = match request.validate::<UserBasicSettingsInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid settings submission.");
            return Ok(Redirect::to("/user/basic-settings").into_response());
        }
    };
    let wtitle = input.website_title.as_deref().unwrap_or("").trim().to_string();
    let theme = input
        .theme
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("home_one")
        .to_string();
    let bcolor = helpers::normalize_hex_color(input.base_color.as_deref().unwrap_or("007bff"), "007bff");
    let scolor = helpers::normalize_hex_color(
        input.secondary_base_color.as_deref().unwrap_or("0f766e"),
        "0f766e",
    );

    let existing = db::query!(
        "SELECT id, theme, base_color, secondary_base_color, website_title, \
                CAST(logo AS CHAR) AS logo, CAST(favicon AS CHAR) AS favicon, preloader, \
                CAST(cv AS CHAR) AS cv, cv_original \
         FROM user_basic_settings WHERE user_id = {uid} LIMIT 1"
    )
    .select_one_as::<UserSettingRow>()
    .await?;

    let old_logo = existing.as_ref().and_then(|r| r.logo.clone()).unwrap_or_default();
    let old_fav = existing.as_ref().and_then(|r| r.favicon.clone()).unwrap_or_default();
    let old_pre = existing.as_ref().and_then(|r| r.preloader.clone()).unwrap_or_default();

    let mut new_logo = old_logo.clone();
    let mut logo_replaced = false;
    if has_uploaded_file(&input.logo) {
        match helpers::save_validated_image_upload(
            input.logo.as_ref().unwrap(),
            "assets/front/img/user",
            "logo",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_logo = f;
                logo_replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/basic-settings").into_response());
            }
        }
    }

    let mut new_fav = old_fav.clone();
    let mut fav_replaced = false;
    if has_uploaded_file(&input.favicon) {
        match helpers::save_validated_image_upload(
            input.favicon.as_ref().unwrap(),
            "assets/front/img/user",
            "fav",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_fav = f;
                fav_replaced = true;
            }
            Err(msg) => {
                if logo_replaced {
                    helpers::delete_stored_upload_if_local("assets/front/img/user", &new_logo).await;
                }
                session.flash("error", msg);
                return Ok(Redirect::to("/user/basic-settings").into_response());
            }
        }
    }

    let mut new_pre = old_pre.clone();
    let mut pre_replaced = false;
    if has_uploaded_file(&input.preloader) {
        match helpers::save_validated_image_upload(
            input.preloader.as_ref().unwrap(),
            "assets/front/img/user",
            "pre",
            true,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_pre = f;
                pre_replaced = true;
            }
            Err(msg) => {
                if logo_replaced {
                    helpers::delete_stored_upload_if_local("assets/front/img/user", &new_logo).await;
                }
                if fav_replaced {
                    helpers::delete_stored_upload_if_local("assets/front/img/user", &new_fav).await;
                }
                session.flash("error", msg);
                return Ok(Redirect::to("/user/basic-settings").into_response());
            }
        }
    }

    let logo_opt = if new_logo.is_empty() { None } else { Some(new_logo.clone()) };
    let fav_opt = if new_fav.is_empty() { None } else { Some(new_fav.clone()) };
    let pre_opt = if new_pre.is_empty() { None } else { Some(new_pre.clone()) };

    if existing.is_some() {
        db::query!(
            "UPDATE user_basic_settings SET website_title = {wtitle}, theme = {theme}, base_color = {bcolor}, \
             secondary_base_color = {scolor}, logo = {logo_opt}, favicon = {fav_opt}, preloader = {pre_opt}, \
             updated_at = NOW() WHERE user_id = {uid}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "INSERT INTO user_basic_settings (user_id, website_title, theme, base_color, secondary_base_color, logo, favicon, preloader, created_at, updated_at) \
             VALUES ({uid}, {wtitle}, {theme}, {bcolor}, {scolor}, {logo_opt}, {fav_opt}, {pre_opt}, NOW(), NOW())"
        )
        .insert()
        .await?;
    }

    if logo_replaced && !old_logo.is_empty() && old_logo != new_logo {
        helpers::delete_stored_upload_if_local("assets/front/img/user", &old_logo).await;
    }
    if fav_replaced && !old_fav.is_empty() && old_fav != new_fav {
        helpers::delete_stored_upload_if_local("assets/front/img/user", &old_fav).await;
    }
    if pre_replaced && !old_pre.is_empty() && old_pre != new_pre {
        helpers::delete_stored_upload_if_local("assets/front/img/user", &old_pre).await;
    }

    session.flash("success", "Site settings saved.");
    Ok(Redirect::to("/user/basic-settings").into_response())
}

/// `POST /user/cv-upload`
pub async fn cv_upload_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let input = match request.validate::<CvPdfUploadInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid PDF upload request.");
            return Ok(Redirect::to("/user/basic-settings#cv").into_response());
        }
    };
    let Some(file) = input.cv else {
        session.flash("error", "Please select a .pdf file to upload.");
        return Ok(Redirect::to("/user/basic-settings#cv").into_response());
    };
    let (stored_name, original_name) = match helpers::save_validated_pdf_upload(
        &file,
        "assets/front/img/user/cv",
        "cvpdf",
        10 * 1024 * 1024,
    )
    .await
    {
        Ok(pair) => pair,
        Err(msg) => {
            session.flash("error", msg);
            return Ok(Redirect::to("/user/basic-settings#cv").into_response());
        }
    };

    let existing_cv = db::query!(
        "SELECT CAST(cv AS CHAR) FROM user_basic_settings WHERE user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?;

    let row_exists = db::query!("SELECT id FROM user_basic_settings WHERE user_id = {uid} LIMIT 1")
        .scalar::<i64>()
        .await?
        .is_some();
    if row_exists {
        db::query!(
            "UPDATE user_basic_settings SET cv = {stored_name}, cv_original = {original_name}, updated_at = NOW() \
             WHERE user_id = {uid}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "INSERT INTO user_basic_settings (user_id, cv, cv_original, created_at, updated_at) \
             VALUES ({uid}, {stored_name}, {original_name}, NOW(), NOW())"
        )
        .insert()
        .await?;
    }

    if let Some(old_cv) = existing_cv.filter(|s| !s.is_empty() && *s != stored_name) {
        helpers::delete_stored_upload_if_local("assets/front/img/user/cv", &old_cv).await;
    }

    session.flash("success", "PDF resume uploaded successfully.");
    Ok(Redirect::to("/user/basic-settings#cv").into_response())
}

/// `POST /user/cv-delete`
pub async fn cv_upload_delete(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_cv = db::query!(
        "SELECT CAST(cv AS CHAR) FROM user_basic_settings WHERE user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    db::query!(
        "UPDATE user_basic_settings SET cv = NULL, cv_original = NULL, updated_at = NOW() WHERE user_id = {uid}"
    )
    .update()
    .await?;
    if !old_cv.is_empty() {
        helpers::delete_stored_upload_if_local("assets/front/img/user/cv", &old_cv).await;
    }
    session.flash("success", "PDF resume removed.");
    Ok(Redirect::to("/user/basic-settings#cv").into_response())
}

// ---------- Job Experiences ----------

pub async fn exp_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let gate_banner = feature_banner_html(uid, "Experience").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::JobExperiences).await;

    let rows = db::query!(
        "SELECT id, company_name, designation, CAST(content AS CHAR) AS content, \
                CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, \
                is_continue, serial_number, lang_id \
         FROM job_experiences WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<ExpItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let end_disp = if r.is_continue == 1 {
            "Present".to_string()
        } else {
            r.end_date.clone().unwrap_or_default()
        };
        let l_opts = lang_select_options(&langs, r.lang_id);
        html.push_str(&format!(
            r#"<tr>
  <td>{desig}</td>
  <td>{comp}</td>
  <td>{sdate} — {end_disp}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/job-experiences/{id}/update" class="card" style="margin-top:8px;min-width:280px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Company *</label><input name="company_name" value="{comp}" required></div>
        <div class="field"><label>Role / Designation *</label><input name="designation" value="{desig}" required></div>
        <div class="field"><label>Start Date</label><input type="date" name="start_date" value="{sdate}"></div>
        <div class="field"><label>End Date (leave empty if current)</label><input type="date" name="end_date" value="{edate}"></div>
        <div class="field"><label>Language</label><select name="lang_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <div class="field"><label>Description</label><textarea name="content" rows="2">{content}</textarea></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            desig = esc(r.designation.as_deref().unwrap_or("")),
            comp = esc(r.company_name.as_deref().unwrap_or("")),
            sdate = esc(r.start_date.as_deref().unwrap_or("")),
            edate = esc(r.end_date.as_deref().unwrap_or("")),
            end_disp = esc(&end_disp),
            l_opts = l_opts,
            serial = r.serial_number,
            content = esc(r.content.as_deref().unwrap_or("")),
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/job-experiences/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No experiences yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Job Experiences Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Experience</h3>
<form method="post" action="/user/job-experiences/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Company *</label><input name="company_name" required></div>
  <div class="field"><label>Role / Designation *</label><input name="designation" required></div>
  <div class="field"><label>Start Date</label><input type="date" name="start_date"></div>
  <div class="field"><label>End Date</label><input type="date" name="end_date"></div>
  <div class="field"><label>Language</label><select name="lang_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Description</label><textarea name="content" rows="2"></textarea></div>
<button class="btn" type="submit">Add Experience</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Role</th><th>Company</th><th>Period</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("exp", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Experiences",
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

pub async fn exp_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Experience").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/job-experiences").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::JobExperiences).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/job-experiences").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let company = f.get("company_name").map(|s| s.trim()).unwrap_or("");
    let role = f.get("designation").map(|s| s.trim()).unwrap_or("");
    if company.is_empty() || role.is_empty() {
        session.flash("error", "Company and designation are required.");
        return Ok(Redirect::to("/user/job-experiences").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("lang_id").map(|s| s.as_str())).await;
    let start_date = f.get("start_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let end_date = f.get("end_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let content = f.get("content").map(|s| s.trim()).unwrap_or("");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    let is_continue: i64 = if end_date.is_none() { 1 } else { 0 };
    db::query!(
        "INSERT INTO job_experiences (user_id, lang_id, company_name, designation, content, start_date, end_date, is_continue, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {company}, {role}, {content}, COALESCE({start_date}, CURDATE()), {end_date}, {is_continue}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Experience added.");
    Ok(Redirect::to("/user/job-experiences").into_response())
}

pub async fn exp_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Experience").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/job-experiences").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::JobExperiences).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/job-experiences").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let company = f.get("company_name").map(|s| s.trim()).unwrap_or("");
    let role = f.get("designation").map(|s| s.trim()).unwrap_or("");
    if company.is_empty() || role.is_empty() {
        session.flash("error", "Company and designation are required.");
        return Ok(Redirect::to("/user/job-experiences").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("lang_id").map(|s| s.as_str())).await;
    let start_date = f.get("start_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let end_date = f.get("end_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let content = f.get("content").map(|s| s.trim()).unwrap_or("");
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    let is_continue: i64 = if end_date.is_none() { 1 } else { 0 };
    db::query!(
        "UPDATE job_experiences SET lang_id = {lid}, company_name = {company}, designation = {role}, content = {content}, \
         start_date = COALESCE({start_date}, start_date), end_date = {end_date}, is_continue = {is_continue}, \
         serial_number = {serial}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Experience updated.");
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
    let langs = user_languages_list(uid).await;
    let gate_banner = feature_banner_html(uid, "Experience").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::Educations).await;

    let rows = db::query!(
        "SELECT id, degree_name, CAST(short_description AS CHAR) AS short_description, \
                CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, \
                serial_number, lang_id \
         FROM user_educations WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<EduItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let l_opts = lang_select_options(&langs, r.lang_id.unwrap_or(0));
        html.push_str(&format!(
            r#"<tr>
  <td>{deg}</td>
  <td>{sdate} — {edate}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/educations/{id}/update" class="card" style="margin-top:8px;min-width:270px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Degree *</label><input name="degree_name" value="{deg}" required></div>
        <div class="field"><label>Start Date</label><input type="date" name="start_date" value="{sdate}"></div>
        <div class="field"><label>End Date</label><input type="date" name="end_date" value="{edate}"></div>
        <div class="field"><label>Language</label><select name="lang_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <div class="field"><label>Description</label><textarea name="short_description" rows="2">{desc}</textarea></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            deg = esc(r.degree_name.as_deref().unwrap_or("")),
            sdate = esc(r.start_date.as_deref().unwrap_or("")),
            edate = esc(r.end_date.as_deref().unwrap_or("")),
            l_opts = l_opts,
            serial = r.serial_number,
            desc = esc(r.short_description.as_deref().unwrap_or("")),
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/educations/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"3\">No education records yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Educations Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Education</h3>
<form method="post" action="/user/educations/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Degree *</label><input name="degree_name" required></div>
  <div class="field"><label>Start Date</label><input type="date" name="start_date"></div>
  <div class="field"><label>End Date</label><input type="date" name="end_date"></div>
  <div class="field"><label>Language</label><select name="lang_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Description</label><textarea name="short_description" rows="2"></textarea></div>
<button class="btn" type="submit">Add Education</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Degree</th><th>Period</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("edu", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Educations",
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

pub async fn edu_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Experience").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/educations").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::Educations).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/educations").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let degree = f.get("degree_name").map(|s| s.trim()).unwrap_or("");
    if degree.is_empty() {
        session.flash("error", "Degree name is required.");
        return Ok(Redirect::to("/user/educations").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("lang_id").map(|s| s.as_str())).await;
    let slug = make_slug(degree);
    let desc = f.get("short_description").map(|s| s.trim()).unwrap_or("");
    let start_date = f.get("start_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let end_date = f.get("end_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_educations (user_id, lang_id, degree_name, slug, short_description, start_date, end_date, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {degree}, {slug}, {desc}, {start_date}, {end_date}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Education added.");
    Ok(Redirect::to("/user/educations").into_response())
}

pub async fn edu_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Experience").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/educations").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::Educations).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/educations").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let degree = f.get("degree_name").map(|s| s.trim()).unwrap_or("");
    if degree.is_empty() {
        session.flash("error", "Degree name is required.");
        return Ok(Redirect::to("/user/educations").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("lang_id").map(|s| s.as_str())).await;
    let slug = make_slug(degree);
    let desc = f.get("short_description").map(|s| s.trim()).unwrap_or("");
    let start_date = f.get("start_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let end_date = f.get("end_date").map(|s| s.trim()).filter(|s| !s.is_empty());
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "UPDATE user_educations SET lang_id = {lid}, degree_name = {degree}, slug = {slug}, short_description = {desc}, \
         start_date = {start_date}, end_date = {end_date}, serial_number = {serial}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Education updated.");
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
    let langs = user_languages_list(uid).await;
    let gate_banner = feature_banner_html(uid, "Achievements").await.unwrap_or_default();

    let rows = db::query!(
        "SELECT id, title, subtitle, symbol, image, count, serial_number, language_id \
         FROM user_achievements WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<AchItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let l_opts = lang_select_options(&langs, r.language_id.unwrap_or(0));
        let img = r.image.as_deref().unwrap_or("");
        let cnt = r.count.unwrap_or(0);
        html.push_str(&format!(
            r#"<tr>
  <td>{thumb}</td>
  <td>{title}</td>
  <td>{cnt}{sym}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/achievements/{id}/update" enctype="multipart/form-data" class="card" style="margin-top:8px;min-width:270px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Title *</label><input name="title" value="{title}" required></div>
        <div class="field"><label>Subtitle</label><input name="subtitle" value="{sub}"></div>
        <div class="field"><label>Count *</label><input type="number" name="count" value="{cnt}" required></div>
        <div class="field"><label>Symbol (e.g. +)</label><input name="symbol" value="{sym}"></div>
        <div class="field"><label>Replace Image (JPG/PNG)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
        <div class="field"><label>Language</label><select name="language_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            thumb = thumb_html("assets/user/images/achievement", img),
            title = esc(r.title.as_deref().unwrap_or("")),
            sub = esc(r.subtitle.as_deref().unwrap_or("")),
            sym = esc(r.symbol.as_deref().unwrap_or("")),
            cnt = cnt,
            serial = r.serial_number,
            l_opts = l_opts,
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/achievements/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"5\">No achievements yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{gate_banner}
<div class="card"><h3>Add Achievement</h3>
<form method="post" action="/user/achievements/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Subtitle</label><input name="subtitle"></div>
  <div class="field"><label>Count *</label><input type="number" name="count" value="10" required></div>
  <div class="field"><label>Symbol</label><input name="symbol" placeholder="+"></div>
  <div class="field"><label>Image (JPG/PNG, max 5MB)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
  <div class="field"><label>Language</label><select name="language_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Achievement</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Image</th><th>Title</th><th>Count</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("ach", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Achievements",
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

pub async fn ach_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Achievements").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/achievements").into_response());
    }
    let input = match request.validate::<AchievementFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid achievement submission.");
            return Ok(Redirect::to("/user/achievements").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() {
        session.flash("error", "Title is required.");
        return Ok(Redirect::to("/user/achievements").into_response());
    }
    let image = if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/user/images/achievement",
            "ach",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => Some(f),
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/achievements").into_response());
            }
        }
    } else {
        None
    };
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let subtitle = input.subtitle.as_deref().unwrap_or("").trim().to_string();
    let symbol = input.symbol.as_deref().unwrap_or("").trim().to_string();
    let count: i64 = input.count.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_achievements (user_id, language_id, image, symbol, title, subtitle, count, serial_number) \
         VALUES ({uid}, {lid}, {image}, {symbol}, {title}, {subtitle}, {count}, {serial})"
    )
    .insert()
    .await?;
    session.flash("success", "Achievement added.");
    Ok(Redirect::to("/user/achievements").into_response())
}

pub async fn ach_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Achievements").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/achievements").into_response());
    }
    let existing = db::query!(
        "SELECT COALESCE(image, '') FROM user_achievements WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(old_img) = existing else {
        session.flash("error", "Achievement not found.");
        return Ok(Redirect::to("/user/achievements").into_response());
    };
    let input = match request.validate::<AchievementFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid achievement submission.");
            return Ok(Redirect::to("/user/achievements").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() {
        session.flash("error", "Title is required.");
        return Ok(Redirect::to("/user/achievements").into_response());
    }
    let mut new_img = old_img.clone();
    let mut replaced = false;
    if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/user/images/achievement",
            "ach",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_img = f;
                replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/achievements").into_response());
            }
        }
    }
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let subtitle = input.subtitle.as_deref().unwrap_or("").trim().to_string();
    let symbol = input.symbol.as_deref().unwrap_or("").trim().to_string();
    let count: i64 = input.count.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    let img_opt = if new_img.is_empty() { None } else { Some(new_img.clone()) };
    db::query!(
        "UPDATE user_achievements SET language_id = {lid}, image = {img_opt}, symbol = {symbol}, title = {title}, \
         subtitle = {subtitle}, count = {count}, serial_number = {serial} WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    if replaced && !old_img.is_empty() && old_img != new_img {
        helpers::delete_stored_upload_if_local("assets/user/images/achievement", &old_img).await;
    }
    session.flash("success", "Achievement updated.");
    Ok(Redirect::to("/user/achievements").into_response())
}

pub async fn ach_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_img = db::query!(
        "SELECT COALESCE(image, '') FROM user_achievements WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let deleted = db::query!("DELETE FROM user_achievements WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 && !old_img.is_empty() {
        helpers::delete_stored_upload_if_local("assets/user/images/achievement", &old_img).await;
    }
    session.flash("success", "Achievement deleted.");
    Ok(Redirect::to("/user/achievements").into_response())
}

// ---------- Testimonials ----------

pub async fn testi_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let gate_banner = feature_banner_html(uid, "Testimonial").await.unwrap_or_default();

    let rows = db::query!(
        "SELECT id, image, name, occupation, CAST(content AS CHAR) AS content, serial_number, lang_id \
         FROM user_testimonials WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<TestiItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let l_opts = lang_select_options(&langs, r.lang_id);
        html.push_str(&format!(
            r#"<tr>
  <td>{thumb}</td>
  <td>{name}</td>
  <td>{occ}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/testimonials/{id}/update" enctype="multipart/form-data" class="card" style="margin-top:8px;min-width:280px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Name *</label><input name="name" value="{name}" required></div>
        <div class="field"><label>Occupation</label><input name="occupation" value="{occ}"></div>
        <div class="field"><label>Replace Photo (JPG/PNG)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
        <div class="field"><label>Language</label><select name="lang_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <div class="field"><label>Content *</label><textarea name="content" rows="3" required>{content}</textarea></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            thumb = thumb_html("assets/front/img/user/testimonials", &r.image),
            name = esc(r.name.as_deref().unwrap_or("")),
            occ = esc(r.occupation.as_deref().unwrap_or("")),
            serial = r.serial_number,
            l_opts = l_opts,
            content = esc(r.content.as_deref().unwrap_or("")),
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/testimonials/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"5\">No testimonials yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{gate_banner}
<div class="card"><h3>Add Testimonial</h3>
<form method="post" action="/user/testimonials/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Occupation</label><input name="occupation"></div>
  <div class="field"><label>Photo (JPG/PNG, max 5MB)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
  <div class="field"><label>Language</label><select name="lang_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Content *</label><textarea name="content" rows="3" required></textarea></div>
<button class="btn" type="submit">Add Testimonial</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Photo</th><th>Name</th><th>Occupation</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("testi", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Testimonials",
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

pub async fn testi_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Testimonial").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/testimonials").into_response());
    }
    let input = match request.validate::<TestimonialFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid testimonial submission.");
            return Ok(Redirect::to("/user/testimonials").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    let content = input.content.as_deref().unwrap_or("").trim().to_string();
    if name.is_empty() || content.is_empty() {
        session.flash("error", "Name and content are required.");
        return Ok(Redirect::to("/user/testimonials").into_response());
    }
    let image = if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/testimonials",
            "testi",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => f,
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/testimonials").into_response());
            }
        }
    } else {
        String::new()
    };
    let lid = resolve_lang_id(uid, input.lang_id.as_deref()).await;
    let occ = input.occupation.as_deref().unwrap_or("").trim().to_string();
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_testimonials (user_id, lang_id, image, name, occupation, content, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {image}, {name}, {occ}, {content}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Testimonial added.");
    Ok(Redirect::to("/user/testimonials").into_response())
}

pub async fn testi_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Testimonial").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/testimonials").into_response());
    }
    let existing = db::query!(
        "SELECT image FROM user_testimonials WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(old_img) = existing else {
        session.flash("error", "Testimonial not found.");
        return Ok(Redirect::to("/user/testimonials").into_response());
    };
    let input = match request.validate::<TestimonialFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid testimonial submission.");
            return Ok(Redirect::to("/user/testimonials").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    let content = input.content.as_deref().unwrap_or("").trim().to_string();
    if name.is_empty() || content.is_empty() {
        session.flash("error", "Name and content are required.");
        return Ok(Redirect::to("/user/testimonials").into_response());
    }
    let mut new_img = old_img.clone();
    let mut replaced = false;
    if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/testimonials",
            "testi",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_img = f;
                replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/testimonials").into_response());
            }
        }
    }
    let lid = resolve_lang_id(uid, input.lang_id.as_deref()).await;
    let occ = input.occupation.as_deref().unwrap_or("").trim().to_string();
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    db::query!(
        "UPDATE user_testimonials SET lang_id = {lid}, image = {new_img}, name = {name}, occupation = {occ}, \
         content = {content}, serial_number = {serial}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    if replaced && !old_img.is_empty() && old_img != new_img {
        helpers::delete_stored_upload_if_local("assets/front/img/user/testimonials", &old_img).await;
    }
    session.flash("success", "Testimonial updated.");
    Ok(Redirect::to("/user/testimonials").into_response())
}

pub async fn testi_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_img = db::query!(
        "SELECT image FROM user_testimonials WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let deleted = db::query!("DELETE FROM user_testimonials WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 && !old_img.is_empty() {
        helpers::delete_stored_upload_if_local("assets/front/img/user/testimonials", &old_img).await;
    }
    session.flash("success", "Testimonial deleted.");
    Ok(Redirect::to("/user/testimonials").into_response())
}

// ---------- Blog Categories ----------

pub async fn blog_categories_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let gate_banner = feature_banner_html(uid, "Blog").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::BlogCategories).await;

    let rows = db::query!(
        "SELECT id, name, status, language_id, serial_number \
         FROM user_blog_categories WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<BlogCatRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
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
      <form method="post" action="/user/blog-categories/{id}/update" class="card" style="margin-top:8px;min-width:250px">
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
            name = esc(r.name.as_deref().unwrap_or("")),
            st_badge = st_badge,
            serial = r.serial_number,
            csrf = esc(&csrf),
            l_opts = l_opts,
            st_1 = st_1,
            st_0 = st_0,
            del = delete_btn(&format!("/user/blog-categories/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No blog categories yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Blog Categories Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Blog Category</h3>
<form method="post" action="/user/blog-categories/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Language</label><select name="language_id">{add_langs}</select></div>
  <div class="field"><label>Status</label><select name="status"><option value="1">Active</option><option value="0">Inactive</option></select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Category</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Name</th><th>Status</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("blog-categories", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Blog Categories",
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

pub async fn blog_categories_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Blog").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/blog-categories").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::BlogCategories).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/blog-categories").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() {
        session.flash("error", "Category name is required.");
        return Ok(Redirect::to("/user/blog-categories").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("language_id").map(|s| s.as_str())).await;
    let status: i64 = if f.get("status").map(|s| s.trim()) == Some("0") { 0 } else { 1 };
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_blog_categories (user_id, language_id, name, status, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {name}, {status}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Blog category added.");
    Ok(Redirect::to("/user/blog-categories").into_response())
}

pub async fn blog_categories_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Blog").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/blog-categories").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::BlogCategories).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/blog-categories").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() {
        session.flash("error", "Category name is required.");
        return Ok(Redirect::to("/user/blog-categories").into_response());
    }
    let lid = resolve_lang_id(uid, f.get("language_id").map(|s| s.as_str())).await;
    let status: i64 = if f.get("status").map(|s| s.trim()) == Some("0") { 0 } else { 1 };
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!(
        "UPDATE user_blog_categories SET language_id = {lid}, name = {name}, status = {status}, \
         serial_number = {serial}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Blog category updated.");
    Ok(Redirect::to("/user/blog-categories").into_response())
}

pub async fn blog_categories_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_blog_categories WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await?;
    session.flash("success", "Blog category deleted.");
    Ok(Redirect::to("/user/blog-categories").into_response())
}

// ---------- Blogs ----------

fn blog_cat_select_options(cats: &[BlogCatRow], selected: Option<i64>) -> String {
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

async fn resolve_blog_cat_id(uid: i64, raw: Option<&str>) -> Option<i64> {
    let cid = raw.and_then(|s| s.trim().parse::<i64>().ok()).filter(|&id| id > 0)?;
    let owns = db::query!(
        "SELECT COUNT(*) FROM user_blog_categories WHERE id = {cid} AND user_id = {uid}"
    )
    .scalar::<i64>()
    .await
    .ok()
    .flatten()
    .unwrap_or(0);
    if owns > 0 { Some(cid) } else { None }
}

pub async fn blogs_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let cats = db::query!(
        "SELECT id, name, status, language_id, serial_number FROM user_blog_categories WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<BlogCatRow>()
    .await
    .unwrap_or_default();
    let gate_banner = feature_banner_html(uid, "Blog").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::Blogs).await;

    let rows = db::query!(
        "SELECT id, title, image, CAST(content AS CHAR) AS content, serial_number, language_id, category_id \
         FROM user_blogs WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<BlogItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let l_opts = lang_select_options(&langs, r.language_id);
        let c_opts = blog_cat_select_options(&cats, r.category_id);
        let img = r.image.as_deref().unwrap_or("");
        html.push_str(&format!(
            r#"<tr>
  <td>{thumb}</td>
  <td>{title}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/blogs/{id}/update" enctype="multipart/form-data" class="card" style="margin-top:8px;min-width:290px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Title *</label><input name="title" value="{title}" required></div>
        <div class="field"><label>Replace Cover Image (JPG/PNG)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
        <div class="field"><label>Category</label><select name="category_id">{c_opts}</select></div>
        <div class="field"><label>Language</label><select name="language_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <div class="field"><label>Content *</label><textarea name="content" rows="4" required>{content}</textarea></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            thumb = thumb_html("assets/front/img/user/blogs", img),
            title = esc(r.title.as_deref().unwrap_or("")),
            serial = r.serial_number,
            c_opts = c_opts,
            l_opts = l_opts,
            content = esc(r.content.as_deref().unwrap_or("")),
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/blogs/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No blog posts yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let add_cats = blog_cat_select_options(&cats, None);
    let body = format!(
        r#"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Blogs Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Blog Post</h3>
<form method="post" action="/user/blogs/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Cover Image (JPG/PNG, max 5MB)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
  <div class="field"><label>Category</label><select name="category_id">{add_cats}</select></div>
  <div class="field"><label>Language</label><select name="language_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div>
<div class="field"><label>Content *</label><textarea name="content" rows="4" required></textarea></div>
<button class="btn" type="submit">Publish Post</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Image</th><th>Title</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("blogs", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Blogs",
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

pub async fn blogs_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Blog").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/blogs").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::Blogs).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/blogs").into_response());
    }
    let input = match request.validate::<BlogFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid blog submission.");
            return Ok(Redirect::to("/user/blogs").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    let content = input.content.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() || content.is_empty() {
        session.flash("error", "Title and content are required.");
        return Ok(Redirect::to("/user/blogs").into_response());
    }
    let image = if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/blogs",
            "blog",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => f,
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/blogs").into_response());
            }
        }
    } else {
        String::new()
    };
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let cat_id = resolve_blog_cat_id(uid, input.category_id.as_deref()).await;
    let slug = make_slug(&title);
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO user_blogs (user_id, language_id, category_id, title, slug, image, content, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {cat_id}, {title}, {slug}, {image}, {content}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Blog post published.");
    Ok(Redirect::to("/user/blogs").into_response())
}

pub async fn blogs_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Blog").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/blogs").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::Blogs).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/blogs").into_response());
    }
    let existing = db::query!(
        "SELECT COALESCE(image, '') FROM user_blogs WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(old_img) = existing else {
        session.flash("error", "Blog post not found.");
        return Ok(Redirect::to("/user/blogs").into_response());
    };
    let input = match request.validate::<BlogFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid blog submission.");
            return Ok(Redirect::to("/user/blogs").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    let content = input.content.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() || content.is_empty() {
        session.flash("error", "Title and content are required.");
        return Ok(Redirect::to("/user/blogs").into_response());
    }
    let mut new_img = old_img.clone();
    let mut replaced = false;
    if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/blogs",
            "blog",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_img = f;
                replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/blogs").into_response());
            }
        }
    }
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let cat_id = resolve_blog_cat_id(uid, input.category_id.as_deref()).await;
    let slug = make_slug(&title);
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    db::query!(
        "UPDATE user_blogs SET language_id = {lid}, category_id = {cat_id}, title = {title}, slug = {slug}, \
         image = {new_img}, content = {content}, serial_number = {serial}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    if replaced && !old_img.is_empty() && old_img != new_img {
        helpers::delete_stored_upload_if_local("assets/front/img/user/blogs", &old_img).await;
    }
    session.flash("success", "Blog post updated.");
    Ok(Redirect::to("/user/blogs").into_response())
}

pub async fn blogs_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_img = db::query!(
        "SELECT COALESCE(image, '') FROM user_blogs WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let deleted = db::query!("DELETE FROM user_blogs WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 && !old_img.is_empty() {
        helpers::delete_stored_upload_if_local("assets/front/img/user/blogs", &old_img).await;
    }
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
        .scalar::<String>()
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let gate_banner = feature_banner_html(uid, "vCard").await.unwrap_or_default();
    let quota_badge = quota_badge_html(uid, LimitResource::Vcards).await;

    let rows = db::query!(
        "SELECT id, vcard_name, name, occupation, profile_image, template, direction \
         FROM user_vcards WHERE user_id = {uid} ORDER BY id DESC"
    )
    .select_as::<VcardItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let dir_badge = if r.direction == 2 {
            "<span class=\"badge badge-ok\">RTL فارسی</span>"
        } else {
            "<span class=\"badge badge-warn\">LTR</span>"
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>#{} · {}</td>\
             <td><a class=\"btn btn-outline\" href=\"/user/vcards/{}/edit\">Edit</a> \
             <a class=\"btn btn-outline\" href=\"/{}/vcard/{}\" target=\"_blank\">View</a> {}</td></tr>",
            thumb_html("assets/front/img/user/vcard", r.profile_image.as_deref().unwrap_or("")),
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
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"6\">No vCards yet.</td></tr>");
    }
    let tpl_opts = vcard_template_options(if rtl { 11 } else { 1 });
    let dir_ltr_sel = if !rtl { " selected" } else { "" };
    let dir_rtl_sel = if rtl { " selected" } else { "" };
    let body = format!(
        r##"{gate_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>vCards Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Create vCard</h3>
<form method="post" action="/user/vcards/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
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
  <div class="field"><label>Website URL</label><input name="website_url" placeholder="https://..."></div>
  <div class="field"><label>Address</label><input name="address"></div>
  <div class="field"><label>Profile Image (JPG/PNG, max 5MB)</label><input type="file" name="profile_image" accept="image/png,image/jpeg"></div>
  <div class="field"><label>Cover Image (JPG/PNG, max 5MB)</label><input type="file" name="cover_image" accept="image/png,image/jpeg"></div>
</div>
<div class="field"><label>Introduction / Bio</label><textarea name="introduction" rows="2"></textarea></div>
<button class="btn" type="submit">Create vCard</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Photo</th><th>Label</th><th>Name</th><th>Occupation</th><th>Template</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"##,
        csrf = esc(&csrf),
    );
    let nav = user_nav("vcards", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "vCards",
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

pub async fn vcards_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "vCard").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/vcards").into_response());
    }
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::Vcards).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/vcards").into_response());
    }
    let input = match request.validate::<VcardFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid vCard submission.");
            return Ok(Redirect::to("/user/vcards").into_response());
        }
    };
    let vname = input.vcard_name.as_deref().unwrap_or("").trim().to_string();
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    if vname.is_empty() || name.is_empty() {
        session.flash("error", "vCard label and name are required.");
        return Ok(Redirect::to("/user/vcards").into_response());
    }
    let raw_web = input.website_url.as_deref().unwrap_or("").trim();
    let website_url = if raw_web.is_empty() {
        String::new()
    } else {
        let checked = helpers::safe_http_url(raw_web, false);
        if checked == "#" {
            session.flash("error", "Website URL must start with http:// or https://.");
            return Ok(Redirect::to("/user/vcards").into_response());
        }
        checked
    };

    let mut profile_image: Option<String> = None;
    if has_uploaded_file(&input.profile_image) {
        match helpers::save_validated_image_upload(
            input.profile_image.as_ref().unwrap(),
            "assets/front/img/user/vcard",
            "vcp",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => profile_image = Some(f),
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/vcards").into_response());
            }
        }
    }

    let mut cover_image: Option<String> = None;
    if has_uploaded_file(&input.cover_image) {
        match helpers::save_validated_image_upload(
            input.cover_image.as_ref().unwrap(),
            "assets/front/img/user/vcard",
            "vcc",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => cover_image = Some(f),
            Err(msg) => {
                if let Some(p) = &profile_image {
                    helpers::delete_stored_upload_if_local("assets/front/img/user/vcard", p).await;
                }
                session.flash("error", msg);
                return Ok(Redirect::to("/user/vcards").into_response());
            }
        }
    }

    let tpl: i64 = input.template.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1).clamp(1, 16);
    let dir: i64 = if input.direction.as_deref().map(str::trim) == Some("2") { 2 } else { 1 };
    let base_color = helpers::normalize_hex_color(input.base_color.as_deref().unwrap_or("007bff"), "007bff");
    let occ = input.occupation.as_deref().unwrap_or("").trim().to_string();
    let company = input.company.as_deref().unwrap_or("").trim().to_string();
    let phone = input.phone.as_deref().unwrap_or("").trim().to_string();
    let email = input.email.as_deref().unwrap_or("").trim().to_string();
    let address = input.address.as_deref().unwrap_or("").trim().to_string();
    let introduction = input.introduction.as_deref().unwrap_or("").trim().to_string();
    db::query!(
        "INSERT INTO user_vcards (user_id, vcard_name, name, occupation, company, phone, email, address, website_url, introduction, profile_image, cover_image, template, direction, base_color, created_at, updated_at) \
         VALUES ({uid}, {vname}, {name}, {occ}, {company}, {phone}, {email}, {address}, {website_url}, {introduction}, {profile_image}, {cover_image}, {tpl}, {dir}, {base_color}, NOW(), NOW())"
    )
    .insert()
    .await?;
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
        "SELECT id, vcard_name, name, occupation, company, phone, email, address, website_url, introduction, about, \
                profile_image, cover_image, template, direction, base_color \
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
    let bcol = helpers::normalize_hex_color(vc.base_color.as_deref().unwrap_or("007bff"), "007bff");
    let p_prev = thumb_html("assets/front/img/user/vcard", vc.profile_image.as_deref().unwrap_or(""));
    let c_prev = thumb_html("assets/front/img/user/vcard", vc.cover_image.as_deref().unwrap_or(""));

    let body = format!(
        r##"<div class="card">
  <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:12px">
    <h3 style="margin:0">Edit vCard</h3>
    <a class="btn btn-outline" href="/user/vcards">Back to vCards</a>
  </div>
  <form method="post" action="/user/vcards/{id}/update" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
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
    <div class="field"><label>Replace Profile Image (JPG/PNG)</label>{p_prev}<input type="file" name="profile_image" accept="image/png,image/jpeg"></div>
    <div class="field"><label>Replace Cover Image (JPG/PNG)</label>{c_prev}<input type="file" name="cover_image" accept="image/png,image/jpeg"></div>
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
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Edit vCard",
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

pub async fn vcards_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "vCard").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/vcards").into_response());
    }
    if let Err(msg) = check_limit_for_update(uid, LimitResource::Vcards).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/vcards").into_response());
    }

    #[derive(db::FromRow)]
    struct OldVcardImgs {
        profile_image: Option<String>,
        cover_image: Option<String>,
    }
    let existing = db::query!(
        "SELECT profile_image, cover_image FROM user_vcards WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<OldVcardImgs>()
    .await?;
    let Some(old_imgs) = existing else {
        session.flash("error", "vCard not found.");
        return Ok(Redirect::to("/user/vcards").into_response());
    };

    let input = match request.validate::<VcardFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid vCard submission.");
            return Ok(Redirect::to(&format!("/user/vcards/{id}/edit")).into_response());
        }
    };
    let vname = input.vcard_name.as_deref().unwrap_or("").trim().to_string();
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    if vname.is_empty() || name.is_empty() {
        session.flash("error", "vCard label and name are required.");
        return Ok(Redirect::to(&format!("/user/vcards/{id}/edit")).into_response());
    }
    let raw_web = input.website_url.as_deref().unwrap_or("").trim();
    let website_url = if raw_web.is_empty() {
        String::new()
    } else {
        let checked = helpers::safe_http_url(raw_web, false);
        if checked == "#" {
            session.flash("error", "Website URL must start with http:// or https://.");
            return Ok(Redirect::to(&format!("/user/vcards/{id}/edit")).into_response());
        }
        checked
    };

    let old_p = old_imgs.profile_image.unwrap_or_default();
    let old_c = old_imgs.cover_image.unwrap_or_default();

    let mut new_p = old_p.clone();
    let mut p_replaced = false;
    if has_uploaded_file(&input.profile_image) {
        match helpers::save_validated_image_upload(
            input.profile_image.as_ref().unwrap(),
            "assets/front/img/user/vcard",
            "vcp",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_p = f;
                p_replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to(&format!("/user/vcards/{id}/edit")).into_response());
            }
        }
    }

    let mut new_c = old_c.clone();
    let mut c_replaced = false;
    if has_uploaded_file(&input.cover_image) {
        match helpers::save_validated_image_upload(
            input.cover_image.as_ref().unwrap(),
            "assets/front/img/user/vcard",
            "vcc",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_c = f;
                c_replaced = true;
            }
            Err(msg) => {
                if p_replaced {
                    helpers::delete_stored_upload_if_local("assets/front/img/user/vcard", &new_p).await;
                }
                session.flash("error", msg);
                return Ok(Redirect::to(&format!("/user/vcards/{id}/edit")).into_response());
            }
        }
    }

    let tpl: i64 = input.template.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1).clamp(1, 16);
    let dir: i64 = if input.direction.as_deref().map(str::trim) == Some("2") { 2 } else { 1 };
    let base_color = helpers::normalize_hex_color(input.base_color.as_deref().unwrap_or("007bff"), "007bff");
    let occ = input.occupation.as_deref().unwrap_or("").trim().to_string();
    let company = input.company.as_deref().unwrap_or("").trim().to_string();
    let phone = input.phone.as_deref().unwrap_or("").trim().to_string();
    let email = input.email.as_deref().unwrap_or("").trim().to_string();
    let address = input.address.as_deref().unwrap_or("").trim().to_string();
    let introduction = input.introduction.as_deref().unwrap_or("").trim().to_string();
    let about = input.about.as_deref().unwrap_or("").trim().to_string();
    let p_opt = if new_p.is_empty() { None } else { Some(new_p.clone()) };
    let c_opt = if new_c.is_empty() { None } else { Some(new_c.clone()) };

    db::query!(
        "UPDATE user_vcards SET vcard_name = {vname}, name = {name}, occupation = {occ}, company = {company}, \
         phone = {phone}, email = {email}, address = {address}, website_url = {website_url}, \
         introduction = {introduction}, about = {about}, profile_image = {p_opt}, cover_image = {c_opt}, \
         template = {tpl}, direction = {dir}, base_color = {base_color}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;

    if p_replaced && !old_p.is_empty() && old_p != new_p {
        helpers::delete_stored_upload_if_local("assets/front/img/user/vcard", &old_p).await;
    }
    if c_replaced && !old_c.is_empty() && old_c != new_c {
        helpers::delete_stored_upload_if_local("assets/front/img/user/vcard", &old_c).await;
    }

    session.flash("success", "vCard updated.");
    Ok(Redirect::to(&format!("/user/vcards/{id}/edit")).into_response())
}

pub async fn vcards_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    #[derive(db::FromRow)]
    struct OldVcardImgs {
        profile_image: Option<String>,
        cover_image: Option<String>,
    }
    let old = db::query!(
        "SELECT profile_image, cover_image FROM user_vcards WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<OldVcardImgs>()
    .await?;
    let deleted = db::query!("DELETE FROM user_vcards WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 {
        if let Some(o) = old {
            if let Some(p) = o.profile_image {
                helpers::delete_stored_upload_if_local("assets/front/img/user/vcard", &p).await;
            }
            if let Some(c) = o.cover_image {
                helpers::delete_stored_upload_if_local("assets/front/img/user/vcard", &c).await;
            }
        }
    }
    session.flash("success", "vCard deleted.");
    Ok(Redirect::to("/user/vcards").into_response())
}

// ---------- CV Builder ----------

pub async fn cvs_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let uname = db::query!("SELECT username FROM users WHERE id = {uid} LIMIT 1")
        .scalar::<String>()
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let gate_banner = feature_banner_html(uid, "Online CV & Export").await.unwrap_or_default();

    let rows = db::query!(
        "SELECT id, cv_name, name, occupation, image, template, direction FROM user_cvs WHERE user_id = {uid} ORDER BY id DESC"
    )
    .select_as::<CvItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let dir_badge = if r.direction == 2 {
            "<span class=\"badge badge-ok\">RTL فارسی</span>"
        } else {
            "<span class=\"badge badge-warn\">LTR</span>"
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>#{} · {}</td>\
             <td><a class=\"btn btn-outline\" href=\"/user/cvs/{}/edit\">Edit &amp; Sections</a> \
             <a class=\"btn btn-outline\" href=\"/{}/cv/{}\" target=\"_blank\">View</a> {}</td></tr>",
            thumb_html("assets/front/img/user/cv", r.image.as_deref().unwrap_or("")),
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
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"6\">No CVs yet.</td></tr>");
    }
    let tpl_opts = cv_template_options(if rtl { 3 } else { 1 });
    let dir_ltr_sel = if !rtl { " selected" } else { "" };
    let dir_rtl_sel = if rtl { " selected" } else { "" };
    let body = format!(
        r##"{gate_banner}
<div class="card"><h3>Create CV</h3>
<form method="post" action="/user/cvs/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>CV Title *</label><input name="cv_name" required></div>
  <div class="field"><label>Full Name *</label><input name="name" required></div>
  <div class="field"><label>Occupation</label><input name="occupation"></div>
  <div class="field"><label>Photo (JPG/PNG, max 5MB)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
  <div class="field"><label>Template (1–8)</label><select name="template">{tpl_opts}</select></div>
  <div class="field"><label>Direction</label><select name="direction"><option value="1"{dir_ltr_sel}>LTR (English)</option><option value="2"{dir_rtl_sel}>RTL (فارسی)</option></select></div>
  <div class="field"><label>Accent Color</label><input type="color" name="base_color" value="#0f766e"></div>
</div>
<div class="field"><label>Summary / About Me (saved as initial CV section)</label><textarea name="bio" rows="3"></textarea></div>
<button class="btn" type="submit">Create CV</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Photo</th><th>Title</th><th>Name</th><th>Occupation</th><th>Template</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"##,
        csrf = esc(&csrf),
    );
    let nav = user_nav("cvs", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "CV Builder",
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

pub async fn cvs_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Online CV & Export").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/cvs").into_response());
    }
    let input = match request.validate::<CvFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid CV submission.");
            return Ok(Redirect::to("/user/cvs").into_response());
        }
    };
    let cname = input.cv_name.as_deref().unwrap_or("").trim().to_string();
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    if cname.is_empty() || name.is_empty() {
        session.flash("error", "CV title and name are required.");
        return Ok(Redirect::to("/user/cvs").into_response());
    }
    let image = if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/cv",
            "cvimg",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => Some(f),
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/cvs").into_response());
            }
        }
    } else {
        None
    };

    let occ = input.occupation.as_deref().unwrap_or("").trim().to_string();
    let bio = input.bio.as_deref().unwrap_or("").trim().to_string();
    let tpl: i64 = input.template.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1).clamp(1, 8);
    let dir: i64 = if input.direction.as_deref().map(str::trim) == Some("2") { 2 } else { 1 };
    let base_color = helpers::normalize_hex_color(input.base_color.as_deref().unwrap_or("007bff"), "007bff");
    let contact_title = if dir == 2 { "اطلاعات تماس" } else { "Contact Information" };
    let cv_id = db::query!(
        "INSERT INTO user_cvs (user_id, cv_name, direction, image, name, occupation, base_color, cv_information, contact_title, template, status, created_at, updated_at) \
         VALUES ({uid}, {cname}, {dir}, {image}, {name}, {occ}, {base_color}, '[]', {contact_title}, {tpl}, 1, NOW(), NOW())"
    )
    .insert_returning_id()
    .await?;

    if !bio.is_empty() {
        if let Some(cid) = cv_id {
            let sec_name = if dir == 2 { "خلاصه / درباره من" } else { "Summary" };
            let content_json = build_cv_section_json("0", "", sec_name, "", &bio);
            db::query!(
                "INSERT INTO user_cv_sections (user_cv_id, name, icon, `column`, `order`, content, created_at, updated_at) \
                 VALUES ({cid}, {sec_name}, 'fas fa-info-circle', 1, 1, {content_json}, NOW(), NOW())"
            )
            .insert()
            .await?;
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
        "SELECT id, cv_name, name, occupation, contact_title, CAST(cv_information AS CHAR) AS cv_information, \
                image, template, direction, base_color \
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
    let bcol = helpers::normalize_hex_color(cv.base_color.as_deref().unwrap_or("007bff"), "007bff");
    let img_prev = thumb_html("assets/front/img/user/cv", cv.image.as_deref().unwrap_or(""));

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
  <form method="post" action="/user/cvs/{id}/update" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
  <div class="form-grid">
    <div class="field"><label>CV Title *</label><input name="cv_name" value="{cname}" required></div>
    <div class="field"><label>Full Name *</label><input name="name" value="{name}" required></div>
    <div class="field"><label>Occupation</label><input name="occupation" value="{occ}"></div>
    <div class="field"><label>Contact Title</label><input name="contact_title" value="{ctitle}"></div>
    <div class="field"><label>Replace Photo (JPG/PNG)</label>{img_prev}<input type="file" name="image" accept="image/png,image/jpeg"></div>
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
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Edit CV",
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

pub async fn cvs_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Online CV & Export").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/cvs").into_response());
    }
    let existing = db::query!(
        "SELECT COALESCE(image, '') FROM user_cvs WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(old_img) = existing else {
        session.flash("error", "CV not found.");
        return Ok(Redirect::to("/user/cvs").into_response());
    };
    let input = match request.validate::<CvFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid CV submission.");
            return Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response());
        }
    };
    let cname = input.cv_name.as_deref().unwrap_or("").trim().to_string();
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    if cname.is_empty() || name.is_empty() {
        session.flash("error", "CV title and name are required.");
        return Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response());
    }
    let mut new_img = old_img.clone();
    let mut replaced = false;
    if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/front/img/user/cv",
            "cvimg",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_img = f;
                replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response());
            }
        }
    }
    let occ = input.occupation.as_deref().unwrap_or("").trim().to_string();
    let ctitle = input
        .contact_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Contact Information")
        .to_string();
    let tpl: i64 = input.template.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1).clamp(1, 8);
    let dir: i64 = if input.direction.as_deref().map(str::trim) == Some("2") { 2 } else { 1 };
    let base_color = helpers::normalize_hex_color(input.base_color.as_deref().unwrap_or("007bff"), "007bff");
    let cinfo_raw = input
        .cv_information
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("[]");
    let cinfo = if serde_json::from_str::<serde_json::Value>(cinfo_raw).is_ok() {
        cinfo_raw
    } else {
        "[]"
    };
    let img_opt = if new_img.is_empty() { None } else { Some(new_img.clone()) };
    db::query!(
        "UPDATE user_cvs SET cv_name = {cname}, name = {name}, occupation = {occ}, contact_title = {ctitle}, \
         image = {img_opt}, cv_information = {cinfo}, template = {tpl}, direction = {dir}, base_color = {base_color}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    if replaced && !old_img.is_empty() && old_img != new_img {
        helpers::delete_stored_upload_if_local("assets/front/img/user/cv", &old_img).await;
    }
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
    if let Err(msg) = permissions::require_user_feature(uid, "Online CV & Export").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/cvs").into_response());
    }
    let owns = db::query!("SELECT COUNT(*) FROM user_cvs WHERE id = {id} AND user_id = {uid}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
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
    )
    .insert()
    .await?;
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
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if owns > 0 {
        db::query!("DELETE FROM user_cv_sections WHERE id = {sec_id} AND user_cv_id = {id}")
            .delete()
            .await?;
        session.flash("success", "CV section deleted.");
    }
    Ok(Redirect::to(&format!("/user/cvs/{id}/edit")).into_response())
}

pub async fn cvs_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_img = db::query!(
        "SELECT COALESCE(image, '') FROM user_cvs WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let deleted = db::query!("DELETE FROM user_cvs WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 {
        db::query!("DELETE FROM user_cv_sections WHERE user_cv_id = {id}").delete().await?;
        if !old_img.is_empty() {
            helpers::delete_stored_upload_if_local("assets/front/img/user/cv", &old_img).await;
        }
    }
    session.flash("success", "CV deleted.");
    Ok(Redirect::to("/user/cvs").into_response())
}

// ---------- User Languages ----------

pub async fn languages_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let quota_badge = quota_badge_html(uid, LimitResource::Languages).await;
    let membership_banner = match require_active_membership(uid).await {
        Ok(()) => String::new(),
        Err(msg) => format!(
            "<div class=\"alert alert-err\">{} <a href=\"/user/package-extend\" style=\"font-weight:700;color:inherit;text-decoration:underline\">Extend Package</a></div>",
            esc(&msg)
        ),
    };
    let rows = user_languages_list(uid).await;

    let mut html = String::new();
    for r in &rows {
        let def_badge = if r.is_default == 1 {
            "<span class=\"badge badge-ok\">Default</span>"
        } else {
            ""
        };
        let rtl_badge = if r.rtl == 1 { "RTL" } else { "LTR" };
        let rtl_1 = if r.rtl == 1 { " selected" } else { "" };
        let rtl_0 = if r.rtl == 0 { " selected" } else { "" };
        let def_chk = if r.is_default == 1 { " checked" } else { "" };
        html.push_str(&format!(
            r#"<tr>
  <td>{name} {def_badge}</td>
  <td><code>{code}</code></td>
  <td>{rtl_badge}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/languages/{id}/update" class="card" style="margin-top:8px;min-width:250px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Name *</label><input name="name" value="{name}" required></div>
        <div class="field"><label>Code * (e.g. fa, en)</label><input name="code" value="{code}" required></div>
        <div class="field"><label>Direction</label><select name="rtl"><option value="0"{rtl_0}>LTR</option><option value="1"{rtl_1}>RTL</option></select></div>
        <label style="display:inline-flex;gap:6px;align-items:center;margin-bottom:8px"><input type="checkbox" name="is_default" value="1"{def_chk}> Set as Default</label>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            name = esc(&r.name),
            code = esc(&r.code),
            def_badge = def_badge,
            rtl_badge = rtl_badge,
            rtl_0 = rtl_0,
            rtl_1 = rtl_1,
            def_chk = def_chk,
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/languages/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No languages configured yet.</td></tr>");
    }
    let body = format!(
        r#"{membership_banner}
<div class="card" style="display:flex;justify-content:space-between;align-items:center;gap:10px">
  <strong>Languages Quota</strong>{quota_badge}
</div>
<div class="card"><h3>Add Language</h3>
<form method="post" action="/user/languages/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Language Name *</label><input name="name" placeholder="Persian" required></div>
  <div class="field"><label>Code *</label><input name="code" placeholder="fa" maxlength="20" required></div>
  <div class="field"><label>Direction</label><select name="rtl"><option value="0">LTR</option><option value="1">RTL</option></select></div>
</div>
<label style="display:inline-flex;gap:6px;align-items:center;margin-bottom:10px"><input type="checkbox" name="is_default" value="1"> Set as Default Language</label><br>
<button class="btn" type="submit">Add Language</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Name</th><th>Code</th><th>Direction</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("languages", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Languages",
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

pub async fn languages_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = permissions::check_package_limit(uid, LimitResource::Languages).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/languages").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let code = f.get("code").map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    if name.is_empty() || code.is_empty() || code.len() > 20 {
        session.flash("error", "Valid language name and code (<= 20 chars) are required.");
        return Ok(Redirect::to("/user/languages").into_response());
    }
    let dup = db::query!(
        "SELECT COUNT(*) FROM user_languages WHERE user_id = {uid} AND LOWER(code) = LOWER({code})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if dup > 0 {
        session.flash("error", "A language with that code already exists.");
        return Ok(Redirect::to("/user/languages").into_response());
    }
    let rtl: i64 = if f.get("rtl").map(|s| s.trim()) == Some("1") { 1 } else { 0 };
    let total_langs = db::query!("SELECT COUNT(*) FROM user_languages WHERE user_id = {uid}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let is_default: i64 = if total_langs == 0 || f.contains_key("is_default") { 1 } else { 0 };
    if is_default == 1 {
        db::query!("UPDATE user_languages SET is_default = 0 WHERE user_id = {uid}")
            .update()
            .await?;
    }
    let seed_kw = db::query!(
        "SELECT CAST(customer_keywords AS CHAR) FROM languages WHERE LOWER(code) = LOWER({code}) LIMIT 1"
    )
    .scalar::<String>()
    .await
    .ok()
    .flatten()
    .unwrap_or_else(|| "{}".to_string());
    db::query!(
        "INSERT INTO user_languages (user_id, name, code, is_default, rtl, keywords, type, created_at, updated_at) \
         VALUES ({uid}, {name}, {code}, {is_default}, {rtl}, {seed_kw}, 'user', NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Language added.");
    Ok(Redirect::to("/user/languages").into_response())
}

pub async fn languages_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = check_limit_for_update(uid, LimitResource::Languages).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/languages").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let code = f.get("code").map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    if name.is_empty() || code.is_empty() || code.len() > 20 {
        session.flash("error", "Valid language name and code (<= 20 chars) are required.");
        return Ok(Redirect::to("/user/languages").into_response());
    }
    let dup = db::query!(
        "SELECT COUNT(*) FROM user_languages WHERE user_id = {uid} AND LOWER(code) = LOWER({code}) AND id <> {id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if dup > 0 {
        session.flash("error", "Another language already uses that code.");
        return Ok(Redirect::to("/user/languages").into_response());
    }
    let rtl: i64 = if f.get("rtl").map(|s| s.trim()) == Some("1") { 1 } else { 0 };
    let is_default: i64 = if f.contains_key("is_default") { 1 } else { 0 };
    if is_default == 1 {
        db::query!("UPDATE user_languages SET is_default = 0 WHERE user_id = {uid}")
            .update()
            .await?;
    }
    db::query!(
        "UPDATE user_languages SET name = {name}, code = {code}, rtl = {rtl}, is_default = {is_default}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Language updated.");
    Ok(Redirect::to("/user/languages").into_response())
}

pub async fn languages_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let total = db::query!("SELECT COUNT(*) FROM user_languages WHERE user_id = {uid}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if total <= 1 {
        session.flash("error", "You must keep at least one language.");
        return Ok(Redirect::to("/user/languages").into_response());
    }
    let is_def = db::query!("SELECT is_default FROM user_languages WHERE id = {id} AND user_id = {uid} LIMIT 1")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if is_def == 1 {
        session.flash("error", "Cannot delete the default language. Set another language as default first.");
        return Ok(Redirect::to("/user/languages").into_response());
    }
    db::query!("DELETE FROM user_languages WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await?;
    session.flash("success", "Language deleted.");
    Ok(Redirect::to("/user/languages").into_response())
}

// ---------- Galleries ----------

pub async fn galleries_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let membership_banner = match require_active_membership(uid).await {
        Ok(()) => String::new(),
        Err(msg) => format!(
            "<div class=\"alert alert-err\">{} <a href=\"/user/package-extend\" style=\"font-weight:700;color:inherit;text-decoration:underline\">Extend Package</a></div>",
            esc(&msg)
        ),
    };

    let rows = db::query!(
        "SELECT id, name, image, serial_number, language_id \
         FROM galleries WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<GalleryItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let l_opts = lang_select_options(&langs, r.language_id);
        let serial = r.serial_number.unwrap_or(1);
        html.push_str(&format!(
            r#"<tr>
  <td>{thumb}</td>
  <td>{name}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/galleries/{id}/update" enctype="multipart/form-data" class="card" style="margin-top:8px;min-width:260px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Caption / Name *</label><input name="name" value="{name}" required></div>
        <div class="field"><label>Replace Image (JPG/PNG/GIF/WebP)</label><input type="file" name="image" accept="image/png,image/jpeg,image/gif,image/webp"></div>
        <div class="field"><label>Language</label><select name="language_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            thumb = thumb_html("assets/user/gallery", r.image.as_deref().unwrap_or("")),
            name = esc(r.name.as_deref().unwrap_or("")),
            serial = serial,
            l_opts = l_opts,
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/galleries/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No gallery items yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{membership_banner}
<div class="card"><h3>Add Gallery Item</h3>
<form method="post" action="/user/galleries/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Caption / Name *</label><input name="name" required></div>
  <div class="field"><label>Image * (JPG/PNG/GIF/WebP, max 5MB)</label><input type="file" name="image" accept="image/png,image/jpeg,image/gif,image/webp" required></div>
  <div class="field"><label>Language</label><select name="language_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add to Gallery</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Image</th><th>Name</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("galleries", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Galleries",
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

pub async fn galleries_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = require_active_membership(uid).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/galleries").into_response());
    }
    let input = match request.validate::<GalleryFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid gallery submission.");
            return Ok(Redirect::to("/user/galleries").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    if name.is_empty() {
        session.flash("error", "Gallery item name is required.");
        return Ok(Redirect::to("/user/galleries").into_response());
    }
    if !has_uploaded_file(&input.image) {
        session.flash("error", "Gallery image file is required.");
        return Ok(Redirect::to("/user/galleries").into_response());
    }
    let image = match helpers::save_validated_image_upload(
        input.image.as_ref().unwrap(),
        "assets/user/gallery",
        "gal",
        true,
        5 * 1024 * 1024,
    )
    .await
    {
        Ok(f) => f,
        Err(msg) => {
            session.flash("error", msg);
            return Ok(Redirect::to("/user/galleries").into_response());
        }
    };
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO galleries (user_id, language_id, name, image, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {name}, {image}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Gallery item added.");
    Ok(Redirect::to("/user/galleries").into_response())
}

pub async fn galleries_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = require_active_membership(uid).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/galleries").into_response());
    }
    let existing = db::query!(
        "SELECT COALESCE(image, '') FROM galleries WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(old_img) = existing else {
        session.flash("error", "Gallery item not found.");
        return Ok(Redirect::to("/user/galleries").into_response());
    };
    let input = match request.validate::<GalleryFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid gallery submission.");
            return Ok(Redirect::to("/user/galleries").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim().to_string();
    if name.is_empty() {
        session.flash("error", "Gallery item name is required.");
        return Ok(Redirect::to("/user/galleries").into_response());
    }
    let mut new_img = old_img.clone();
    let mut replaced = false;
    if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/user/gallery",
            "gal",
            true,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_img = f;
                replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/galleries").into_response());
            }
        }
    }
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    db::query!(
        "UPDATE galleries SET language_id = {lid}, name = {name}, image = {new_img}, serial_number = {serial}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    if replaced && !old_img.is_empty() && old_img != new_img {
        helpers::delete_stored_upload_if_local("assets/user/gallery", &old_img).await;
    }
    session.flash("success", "Gallery item updated.");
    Ok(Redirect::to("/user/galleries").into_response())
}

pub async fn galleries_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_img = db::query!(
        "SELECT COALESCE(image, '') FROM galleries WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let deleted = db::query!("DELETE FROM galleries WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 && !old_img.is_empty() {
        helpers::delete_stored_upload_if_local("assets/user/gallery", &old_img).await;
    }
    session.flash("success", "Gallery item deleted.");
    Ok(Redirect::to("/user/galleries").into_response())
}

// ---------- Work Processes ----------

pub async fn work_processes_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let langs = user_languages_list(uid).await;
    let membership_banner = match require_active_membership(uid).await {
        Ok(()) => String::new(),
        Err(msg) => format!(
            "<div class=\"alert alert-err\">{} <a href=\"/user/package-extend\" style=\"font-weight:700;color:inherit;text-decoration:underline\">Extend Package</a></div>",
            esc(&msg)
        ),
    };

    let rows = db::query!(
        "SELECT id, title, subtitle, image, serial_number, language_id \
         FROM work_processes WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<WorkProcessItemRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let l_opts = lang_select_options(&langs, r.language_id);
        let serial = r.serial_number.unwrap_or(1);
        html.push_str(&format!(
            r#"<tr>
  <td>{thumb}</td>
  <td>{title}</td>
  <td>{sub}</td>
  <td>{serial}</td>
  <td>
    <details style="display:inline-block;margin-inline-end:6px">
      <summary class="btn btn-outline" style="list-style:none">Edit</summary>
      <form method="post" action="/user/work-processes/{id}/update" enctype="multipart/form-data" class="card" style="margin-top:8px;min-width:270px">
        <input type="hidden" name="_token" value="{csrf}">
        <div class="field"><label>Title *</label><input name="title" value="{title}" required></div>
        <div class="field"><label>Subtitle *</label><input name="subtitle" value="{sub}" required></div>
        <div class="field"><label>Replace Image (JPG/PNG)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
        <div class="field"><label>Language</label><select name="language_id">{l_opts}</select></div>
        <div class="field"><label>Order</label><input type="number" name="serial_number" value="{serial}"></div>
        <button class="btn" type="submit">Save</button>
      </form>
    </details>
    {del}
  </td>
</tr>"#,
            id = r.id,
            thumb = thumb_html("assets/user/work-process", r.image.as_deref().unwrap_or("")),
            title = esc(r.title.as_deref().unwrap_or("")),
            sub = esc(r.subtitle.as_deref().unwrap_or("")),
            serial = serial,
            l_opts = l_opts,
            csrf = esc(&csrf),
            del = delete_btn(&format!("/user/work-processes/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"5\">No work processes yet.</td></tr>");
    }
    let add_langs = lang_select_options(&langs, 0);
    let body = format!(
        r#"{membership_banner}
<div class="card"><h3>Add Work Process</h3>
<form method="post" action="/user/work-processes/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Subtitle *</label><input name="subtitle" required></div>
  <div class="field"><label>Image (JPG/PNG, max 5MB)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
  <div class="field"><label>Language</label><select name="language_id">{add_langs}</select></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Work Process</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>Image</th><th>Title</th><th>Subtitle</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = user_nav("work-processes", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Work Processes",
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

pub async fn work_processes_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = require_active_membership(uid).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/work-processes").into_response());
    }
    let input = match request.validate::<WorkProcessFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid work process submission.");
            return Ok(Redirect::to("/user/work-processes").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    let subtitle = input.subtitle.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() || subtitle.is_empty() {
        session.flash("error", "Title and subtitle are required.");
        return Ok(Redirect::to("/user/work-processes").into_response());
    }
    let image = if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/user/work-process",
            "wp",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => Some(f),
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/work-processes").into_response());
            }
        }
    } else {
        None
    };
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    db::query!(
        "INSERT INTO work_processes (user_id, language_id, image, title, subtitle, serial_number, created_at, updated_at) \
         VALUES ({uid}, {lid}, {image}, {title}, {subtitle}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Work process added.");
    Ok(Redirect::to("/user/work-processes").into_response())
}

pub async fn work_processes_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    if let Err(msg) = require_active_membership(uid).await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/work-processes").into_response());
    }
    let existing = db::query!(
        "SELECT COALESCE(image, '') FROM work_processes WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(old_img) = existing else {
        session.flash("error", "Work process not found.");
        return Ok(Redirect::to("/user/work-processes").into_response());
    };
    let input = match request.validate::<WorkProcessFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid work process submission.");
            return Ok(Redirect::to("/user/work-processes").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    let subtitle = input.subtitle.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() || subtitle.is_empty() {
        session.flash("error", "Title and subtitle are required.");
        return Ok(Redirect::to("/user/work-processes").into_response());
    }
    let mut new_img = old_img.clone();
    let mut replaced = false;
    if has_uploaded_file(&input.image) {
        match helpers::save_validated_image_upload(
            input.image.as_ref().unwrap(),
            "assets/user/work-process",
            "wp",
            false,
            5 * 1024 * 1024,
        )
        .await
        {
            Ok(f) => {
                new_img = f;
                replaced = true;
            }
            Err(msg) => {
                session.flash("error", msg);
                return Ok(Redirect::to("/user/work-processes").into_response());
            }
        }
    }
    let lid = resolve_lang_id(uid, input.language_id.as_deref()).await;
    let serial: i64 = input.serial_number.as_deref().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    let img_opt = if new_img.is_empty() { None } else { Some(new_img.clone()) };
    db::query!(
        "UPDATE work_processes SET language_id = {lid}, image = {img_opt}, title = {title}, subtitle = {subtitle}, \
         serial_number = {serial}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    if replaced && !old_img.is_empty() && old_img != new_img {
        helpers::delete_stored_upload_if_local("assets/user/work-process", &old_img).await;
    }
    session.flash("success", "Work process updated.");
    Ok(Redirect::to("/user/work-processes").into_response())
}

pub async fn work_processes_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let old_img = db::query!(
        "SELECT COALESCE(image, '') FROM work_processes WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let deleted = db::query!("DELETE FROM work_processes WHERE id = {id} AND user_id = {uid}").delete().await?;
    if deleted > 0 && !old_img.is_empty() {
        helpers::delete_stored_upload_if_local("assets/user/work-process", &old_img).await;
    }
    session.flash("success", "Work process deleted.");
    Ok(Redirect::to("/user/work-processes").into_response())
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
