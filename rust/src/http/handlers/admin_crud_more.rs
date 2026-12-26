//! Additional Admin Panel CRUD modules (SSR, zero Node/React dependency).
//!
//! Protected by `rbac::require_admin_perm`:
//! - Packages (`"Packages"`): store, edit, update, toggle, delete (with features + 10 quotas)
//! - Blogs (`"Blogs"`): index, store, update, delete (with validated image upload)
//! - Basic Settings (`"Settings"`): index, update (hex, logo/favicon/preloader uploads, Enamad, SMTP)
//! - Menu Builder (`"Menu Builder"`): index, update
//! - Roles (`"Role Management"`): index (Create + Edit + 22-permission matrix + Delete)
//! - Admins (`"Admins Management"`): index (Create + Edit + Toggle + Delete + avatar)
//! - SEO (`"Settings"`): index, update
//! - Popups (`"Announcement Popup"`): index, store, update, toggle, delete + uploads

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::config::site::Site;
use crate::http::handlers::admin_crud::{mask_secret_preview};
use crate::support::ssr::{admin_nav_filtered, esc, panel_brand, render_panel, PanelPage};
use crate::support::{helpers, rbac};

pub const ADMIN_PERMISSIONS: &[&str] = &[
    "Dashboard",
    "Packages",
    "Payment Log",
    "Subdomains",
    "Custom Domains",
    "Menu Builder",
    "Home Page",
    "Footer",
    "Pages",
    "Blogs",
    "FAQ Management",
    "Contact Page",
    "Announcement Popup",
    "Registered Users",
    "Push Notification",
    "Subscribers",
    "Payment Gateways",
    "Settings",
    "Language Management",
    "Role Management",
    "Admins Management",
    "Sitemap",
];

pub const PACKAGE_FEATURES: &[&str] = &[
    "Custom Domain",
    "Subdomain",
    "QR Builder",
    "vCard",
    "Online CV & Export",
    "Follow/Unfollow",
    "Blog",
    "Portfolio",
    "Achievements",
    "Skill",
    "Service",
    "Experience",
    "Testimonial",
    "Gallery",
    "Work Process",
    "Appointment",
    "Google Analytics",
    "Disqus",
    "WhatsApp",
    "Facebook Pixel",
    "Tawk.to",
];

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    username: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BrandRow {
    id: i64,
    website_title: Option<String>,
    base_color: Option<String>,
    footer_text: Option<String>,
    copyright_text: Option<String>,
    logo: Option<String>,
    favicon: Option<String>,
    preloader: Option<String>,
    enamad_status: i64,
    enamad_code: Option<String>,
    enamad_site_id: Option<String>,
    enamad_secret_key: Option<String>,
    enamad_logo_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SmtpRow {
    id: i64,
    is_smtp: i64,
    smtp_host: Option<String>,
    smtp_port: Option<String>,
    encryption: Option<String>,
    smtp_username: Option<String>,
    smtp_password: Option<String>,
    from_mail: Option<String>,
    from_name: Option<String>,
    to_mail: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BlogRow {
    id: i64,
    title: Option<String>,
    main_image: Option<String>,
    content: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, db::FromRow)]
struct BlogImageRow {
    main_image: Option<String>,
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
    role_id: Option<i64>,
    role_name: Option<String>,
    username: Option<String>,
    email: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    image: Option<String>,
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
    image: Option<String>,
    background_image: Option<String>,
    background_color: Option<String>,
    background_opacity: Option<f64>,
    title: Option<String>,
    text: Option<String>,
    button_text: Option<String>,
    button_url: Option<String>,
    button_color: Option<String>,
    end_date: Option<String>,
    end_time: Option<String>,
    popup_type: i64,
    status: i64,
    delay: i64,
    serial_number: i64,
}

#[derive(Debug, Clone, db::FromRow)]
struct PopupImagesRow {
    image: Option<String>,
    background_image: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PackageEditRow {
    pub id: i64,
    pub title: Option<String>,
    pub price: f64,
    pub term: Option<String>,
    pub featured: Option<String>,
    pub is_trial: Option<String>,
    pub trial_days: Option<i64>,
    pub status: Option<String>,
    pub features: Option<String>,
    pub number_of_vcards: Option<i64>,
    pub number_of_blogs: Option<i64>,
    pub number_of_blog_categories: Option<i64>,
    pub number_of_services: Option<i64>,
    pub number_of_skills: Option<i64>,
    pub number_of_portfolios: Option<i64>,
    pub number_of_portfolio_categories: Option<i64>,
    pub number_of_languages: Option<i64>,
    pub number_of_job_expriences: Option<i64>,
    pub number_of_education: Option<i64>,
}

#[laravel::input]
#[validate(anyone)]
pub struct BlogFormInput {
    pub title: Option<String>,
    pub content: Option<String>,
    pub serial_number: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct BasicSettingsInput {
    pub website_title: Option<String>,
    pub base_color: Option<String>,
    pub footer_text: Option<String>,
    pub copyright_text: Option<String>,
    pub logo: Option<UploadedFile>,
    pub favicon: Option<UploadedFile>,
    pub preloader: Option<UploadedFile>,
    pub enamad_status: Option<String>,
    pub enamad_code: Option<String>,
    pub enamad_site_id: Option<String>,
    pub enamad_secret_key: Option<String>,
    pub enamad_logo_type: Option<String>,
    pub is_smtp: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<String>,
    pub encryption: Option<String>,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub from_mail: Option<String>,
    pub from_name: Option<String>,
    pub to_mail: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct PopupFormInput {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub popup_type: Option<String>,
    pub title: Option<String>,
    pub text: Option<String>,
    pub button_text: Option<String>,
    pub button_url: Option<String>,
    pub button_color: Option<String>,
    pub background_color: Option<String>,
    pub background_opacity: Option<String>,
    pub end_date: Option<String>,
    pub end_time: Option<String>,
    pub delay: Option<String>,
    pub serial_number: Option<String>,
    pub image: Option<UploadedFile>,
    pub background_image: Option<UploadedFile>,
}

async fn require_admin_perm(
    session: &Session,
    permission: &str,
) -> Result<(AdminSessionRow, Option<Vec<String>>), Response> {
    let aid = rbac::require_admin_perm(session, permission).await?;
    let row = db::query!("SELECT id, username, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>()
        .await
        .ok()
        .flatten()
        .unwrap_or(AdminSessionRow {
            id: aid,
            username: Some("Admin".to_string()),
            status: 1,
        });
    let perms = rbac::admin_permissions_set(aid).await;
    Ok((row, perms))
}

async fn default_lang_id() -> i64 {
    db::query!("SELECT id FROM languages WHERE is_default = 1 LIMIT 1")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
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
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(_)) => Ok(()),
        _ => Err("Menu JSON must be a valid JSON array.".to_string()),
    }
}

pub fn parse_string_list_field(parsed: &Value, key: &str) -> Vec<String> {
    let Some(raw) = parsed.get(key) else {
        return Vec::new();
    };
    let list: Vec<String> = match raw {
        Value::Array(arr) => arr
            .iter()
            .filter_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()))
            .map(|s| s.to_string())
            .collect(),
        Value::String(s) => {
            let t = s.trim();
            if t.starts_with('[') {
                serde_json::from_str::<Vec<String>>(t).unwrap_or_default()
            } else if !t.is_empty() {
                vec![t.to_string()]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for item in list {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

fn json_str(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => if *b { "1".to_string() } else { "0".to_string() },
        _ => String::new(),
    }
}

fn json_i64(v: &Value, key: &str, default: i64) -> i64 {
    json_str(v, key).parse::<i64>().unwrap_or(default).max(0)
}

fn enum_flag(v: &Value, key: &str, default: &str) -> String {
    match json_str(v, key).as_str() {
        "1" | "true" | "on" => "1".to_string(),
        "0" | "false" | "off" => "0".to_string(),
        _ => default.to_string(),
    }
}

// ---------- Packages mutations & Edit Matrix ----------

pub async fn package_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Packages").await {
        return Ok(r);
    }
    let v = request.parse::<Value>().unwrap_or(Value::Null);
    let title = json_str(&v, "title");
    if title.is_empty() {
        session.flash("error", "Package title is required.");
        return Ok(Redirect::to("/admin/packages").into_response());
    }
    let price: f64 = json_str(&v, "price").parse::<f64>().unwrap_or(0.0).max(0.0);
    let term_raw = json_str(&v, "term");
    let term = match term_raw.as_str() {
        "monthly" | "yearly" | "lifetime" | "daily" | "weekly" => term_raw.as_str(),
        _ => "monthly",
    };
    let slug = slugify(&title);
    let featured = enum_flag(&v, "featured", "0");
    let is_trial = enum_flag(&v, "is_trial", "0");
    let trial_days = json_i64(&v, "trial_days", 0);
    let status = enum_flag(&v, "status", "1");
    let feats = parse_string_list_field(&v, "features");
    let features_json = serde_json::to_string(&feats).unwrap_or_else(|_| "[]".to_string());

    let n_vcards = json_i64(&v, "number_of_vcards", 0);
    let n_blogs = json_i64(&v, "number_of_blogs", 0);
    let n_blog_cats = json_i64(&v, "number_of_blog_categories", 0);
    let n_services = json_i64(&v, "number_of_services", 0);
    let n_skills = json_i64(&v, "number_of_skills", 0);
    let n_portfolios = json_i64(&v, "number_of_portfolios", 0);
    let n_port_cats = json_i64(&v, "number_of_portfolio_categories", 0);
    let n_langs = json_i64(&v, "number_of_languages", 0);
    let n_jobs = json_i64(&v, "number_of_job_expriences", 0);
    let n_edu = json_i64(&v, "number_of_education", 0);

    db::query!(
        "INSERT INTO packages (title, slug, price, term, status, featured, is_trial, trial_days, features, \
         number_of_vcards, number_of_blogs, number_of_blog_categories, number_of_services, number_of_skills, \
         number_of_portfolios, number_of_portfolio_categories, number_of_languages, number_of_job_expriences, number_of_education, \
         created_at, updated_at) \
         VALUES ({title}, {slug}, {price}, {term}, {status}, {featured}, {is_trial}, {trial_days}, {features_json}, \
         {n_vcards}, {n_blogs}, {n_blog_cats}, {n_services}, {n_skills}, \
         {n_portfolios}, {n_port_cats}, {n_langs}, {n_jobs}, {n_edu}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Package created.");
    Ok(Redirect::to("/admin/packages").into_response())
}

/// `GET /admin/packages/{id}/edit`
pub async fn package_edit(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Packages").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let pkg = db::query!(
        "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(featured AS CHAR) AS featured, \
                CAST(is_trial AS CHAR) AS is_trial, trial_days, CAST(status AS CHAR) AS status, \
                CAST(features AS CHAR) AS features, number_of_vcards, number_of_blogs, \
                number_of_blog_categories, number_of_services, number_of_skills, number_of_portfolios, \
                number_of_portfolio_categories, number_of_languages, number_of_job_expriences, number_of_education \
         FROM packages WHERE id = {id} LIMIT 1"
    )
    .select_one_as::<PackageEditRow>()
    .await?;
    let Some(p) = pkg else {
        session.flash("error", "Package not found.");
        return Ok(Redirect::to("/admin/packages").into_response());
    };

    let selected_feats: Vec<String> = p
        .features
        .as_deref()
        .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
        .unwrap_or_default();

    let mut feat_boxes = String::new();
    for f in PACKAGE_FEATURES {
        let chk = if selected_feats.iter().any(|x| x == f) {
            " checked"
        } else {
            ""
        };
        feat_boxes.push_str(&format!(
            "<label style=\"display:inline-flex;align-items:center;gap:6px;padding:6px 10px;border:1px solid var(--border);border-radius:8px;font-size:13px;cursor:pointer\">\
             <input type=\"checkbox\" name=\"features[]\" value=\"{}\" {}> {}</label>",
            esc(f),
            chk,
            esc(f),
        ));
    }

    let term = p.term.as_deref().unwrap_or("monthly");
    let sel_term = |t: &str| if term == t { " selected" } else { "" };
    let is_feat = p.featured.as_deref() == Some("1");
    let is_trial = p.is_trial.as_deref() == Some("1");
    let is_active = p.status.as_deref() == Some("1");

    let body = format!(
        r#"<div class="card" style="display:flex;justify-content:space-between;align-items:center">
  <div><strong>Editing Package #{id}</strong> — Enter <code>999999</code> for Unlimited quota, <code>0</code> to disable.</div>
  <a class="btn btn-outline" href="/admin/packages">Back to Packages</a>
</div>
<div class="card">
  <form method="post" action="/admin/packages/{id}/edit">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>Title *</label><input name="title" value="{title}" required></div>
      <div class="field"><label>Price</label><input type="number" step="0.01" name="price" value="{price}"></div>
      <div class="field"><label>Term</label><select name="term">
        <option value="monthly"{t_mon}>monthly</option>
        <option value="yearly"{t_yr}>yearly</option>
        <option value="lifetime"{t_life}>lifetime</option>
      </select></div>
      <div class="field"><label>Status</label><select name="status">
        <option value="1"{st_1}>Active</option>
        <option value="0"{st_0}>Inactive</option>
      </select></div>
      <div class="field"><label>Featured</label><select name="featured">
        <option value="0"{ft_0}>No</option>
        <option value="1"{ft_1}>Yes</option>
      </select></div>
      <div class="field"><label>Is Trial</label><select name="is_trial">
        <option value="0"{tr_0}>No</option>
        <option value="1"{tr_1}>Yes</option>
      </select></div>
      <div class="field"><label>Trial Days</label><input type="number" min="0" name="trial_days" value="{trial_days}"></div>
    </div>

    <h3 style="margin-top:18px">Package Features</h3>
    <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:18px">{feat_boxes}</div>

    <h3>Resource Quotas (<code>999999</code> = Unlimited)</h3>
    <div class="form-grid">
      <div class="field"><label>vCards (<code>number_of_vcards</code>)</label><input type="number" min="0" name="number_of_vcards" value="{q_vcards}"></div>
      <div class="field"><label>Blogs (<code>number_of_blogs</code>)</label><input type="number" min="0" name="number_of_blogs" value="{q_blogs}"></div>
      <div class="field"><label>Blog Categories (<code>number_of_blog_categories</code>)</label><input type="number" min="0" name="number_of_blog_categories" value="{q_bcats}"></div>
      <div class="field"><label>Services (<code>number_of_services</code>)</label><input type="number" min="0" name="number_of_services" value="{q_srv}"></div>
      <div class="field"><label>Skills (<code>number_of_skills</code>)</label><input type="number" min="0" name="number_of_skills" value="{q_skl}"></div>
      <div class="field"><label>Portfolios (<code>number_of_portfolios</code>)</label><input type="number" min="0" name="number_of_portfolios" value="{q_prt}"></div>
      <div class="field"><label>Portfolio Categories (<code>number_of_portfolio_categories</code>)</label><input type="number" min="0" name="number_of_portfolio_categories" value="{q_pcats}"></div>
      <div class="field"><label>Languages (<code>number_of_languages</code>)</label><input type="number" min="0" name="number_of_languages" value="{q_lng}"></div>
      <div class="field"><label>Job Experiences (<code>number_of_job_expriences</code>)</label><input type="number" min="0" name="number_of_job_expriences" value="{q_exp}"></div>
      <div class="field"><label>Educations (<code>number_of_education</code>)</label><input type="number" min="0" name="number_of_education" value="{q_edu}"></div>
    </div>
    <button class="btn" type="submit">Save Package Changes</button>
  </form>
</div>"#,
        id = p.id,
        csrf = esc(&csrf),
        title = esc(&p.title.unwrap_or_default()),
        price = p.price,
        t_mon = sel_term("monthly"),
        t_yr = sel_term("yearly"),
        t_life = sel_term("lifetime"),
        st_1 = if is_active { " selected" } else { "" },
        st_0 = if !is_active { " selected" } else { "" },
        ft_0 = if !is_feat { " selected" } else { "" },
        ft_1 = if is_feat { " selected" } else { "" },
        tr_0 = if !is_trial { " selected" } else { "" },
        tr_1 = if is_trial { " selected" } else { "" },
        trial_days = p.trial_days.unwrap_or(0),
        feat_boxes = feat_boxes,
        q_vcards = p.number_of_vcards.unwrap_or(0),
        q_blogs = p.number_of_blogs.unwrap_or(0),
        q_bcats = p.number_of_blog_categories.unwrap_or(0),
        q_srv = p.number_of_services.unwrap_or(0),
        q_skl = p.number_of_skills.unwrap_or(0),
        q_prt = p.number_of_portfolios.unwrap_or(0),
        q_pcats = p.number_of_portfolio_categories.unwrap_or(0),
        q_lng = p.number_of_languages.unwrap_or(0),
        q_exp = p.number_of_job_expriences.unwrap_or(0),
        q_edu = p.number_of_education.unwrap_or(0),
    );
    let nav = admin_nav_filtered("packages", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Edit Package",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /admin/packages/{id}/edit`
pub async fn package_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Packages").await {
        return Ok(r);
    }
    let v = request.parse::<Value>().unwrap_or(Value::Null);
    let title = json_str(&v, "title");
    if title.is_empty() {
        session.flash("error", "Package title is required.");
        return Ok(Redirect::to(&format!("/admin/packages/{}/edit", id)).into_response());
    }
    let price: f64 = json_str(&v, "price").parse::<f64>().unwrap_or(0.0).max(0.0);
    let term_raw = json_str(&v, "term");
    let term = match term_raw.as_str() {
        "monthly" | "yearly" | "lifetime" | "daily" | "weekly" => term_raw.as_str(),
        _ => "monthly",
    };
    let slug = slugify(&title);
    let featured = enum_flag(&v, "featured", "0");
    let is_trial = enum_flag(&v, "is_trial", "0");
    let trial_days = json_i64(&v, "trial_days", 0);
    let status = enum_flag(&v, "status", "1");
    let feats = parse_string_list_field(&v, "features");
    let features_json = serde_json::to_string(&feats).unwrap_or_else(|_| "[]".to_string());

    let n_vcards = json_i64(&v, "number_of_vcards", 0);
    let n_blogs = json_i64(&v, "number_of_blogs", 0);
    let n_blog_cats = json_i64(&v, "number_of_blog_categories", 0);
    let n_services = json_i64(&v, "number_of_services", 0);
    let n_skills = json_i64(&v, "number_of_skills", 0);
    let n_portfolios = json_i64(&v, "number_of_portfolios", 0);
    let n_port_cats = json_i64(&v, "number_of_portfolio_categories", 0);
    let n_langs = json_i64(&v, "number_of_languages", 0);
    let n_jobs = json_i64(&v, "number_of_job_expriences", 0);
    let n_edu = json_i64(&v, "number_of_education", 0);

    db::query!(
        "UPDATE packages SET title = {title}, slug = {slug}, price = {price}, term = {term}, \
         status = {status}, featured = {featured}, is_trial = {is_trial}, trial_days = {trial_days}, features = {features_json}, \
         number_of_vcards = {n_vcards}, number_of_blogs = {n_blogs}, number_of_blog_categories = {n_blog_cats}, \
         number_of_services = {n_services}, number_of_skills = {n_skills}, number_of_portfolios = {n_portfolios}, \
         number_of_portfolio_categories = {n_port_cats}, number_of_languages = {n_langs}, \
         number_of_job_expriences = {n_jobs}, number_of_education = {n_edu}, updated_at = NOW() \
         WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "Package updated.");
    Ok(Redirect::to(&format!("/admin/packages/{}/edit", id)).into_response())
}

pub async fn package_toggle(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Packages").await {
        return Ok(r);
    }
    db::query!(
        "UPDATE packages SET status = IF(status = '1', '0', '1'), updated_at = NOW() WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "Package status updated.");
    Ok(Redirect::to("/admin/packages").into_response())
}

pub async fn package_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Packages").await {
        return Ok(r);
    }
    db::query!("DELETE FROM packages WHERE id = {id}")
        .delete()
        .await?;
    session.flash("success", "Package deleted.");
    Ok(Redirect::to("/admin/packages").into_response())
}

// ---------- Blogs ----------

pub async fn blogs_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Blogs").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, title, main_image, CAST(content AS CHAR) AS content, serial_number \
         FROM blogs ORDER BY serial_number ASC, id DESC LIMIT 100"
    )
    .select_as::<BlogRow>()
    .await?;
    let mut html = String::new();
    for r in &rows {
        let img_cell = match r.main_image.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(img) => format!(
                "<img src=\"/assets/front/img/blogs/{}\" alt=\"\" style=\"height:40px;width:56px;object-fit:cover;border-radius:6px\">",
                esc(img)
            ),
            None => "-".to_string(),
        };
        let ttl = r.title.clone().unwrap_or_default();
        let cnt = r.content.clone().unwrap_or_default();
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td>\
               <details><summary class=\"btn btn-outline\" style=\"display:inline-block;margin-bottom:4px\">Edit</summary>\
                 <form method=\"post\" action=\"/admin/blogs/{}/update\" enctype=\"multipart/form-data\" style=\"margin-top:8px;min-width:280px\">\
                   <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                   <div class=\"field\"><label>Title *</label><input name=\"title\" value=\"{}\" required></div>\
                   <div class=\"field\"><label>Order</label><input type=\"number\" name=\"serial_number\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Content *</label><textarea name=\"content\" rows=\"3\" required>{}</textarea></div>\
                   <div class=\"field\"><label>Replace Image</label><input type=\"file\" name=\"image\" accept=\"image/png,image/jpeg,image/webp\"></div>\
                   <button class=\"btn\" type=\"submit\">Save</button>\
                 </form>\
               </details> {}\
             </td></tr>",
            r.id,
            img_cell,
            esc(&ttl),
            r.serial_number,
            r.id,
            esc(&csrf),
            esc(&ttl),
            r.serial_number,
            esc(&cnt),
            delete_btn(&format!("/admin/blogs/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"5\">No blog posts found.</td></tr>");
    }
    let body = format!(
        r#"<div class="card"><h3>Add Blog Post</h3>
<form method="post" action="/admin/blogs/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
  <div class="field"><label>Cover Image (JPG/PNG/WebP)</label><input type="file" name="image" accept="image/png,image/jpeg,image/webp"></div>
</div>
<div class="field"><label>Content *</label><textarea name="content" rows="4" required></textarea></div>
<button class="btn" type="submit">Publish Post</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Image</th><th>Title</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("blogs", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Blogs",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn blogs_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Blogs").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let input = match request.validate::<BlogFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid blog submission.");
            return Ok(Redirect::to("/admin/blogs").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim();
    let content = input.content.as_deref().unwrap_or("").trim();
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    if title.is_empty() || content.is_empty() {
        session.flash("error", "Title and content are required.");
        return Ok(Redirect::to("/admin/blogs").into_response());
    }
    let image_name = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/front/img/blogs",
                "blog",
                true,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(n) => Some(n),
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/blogs").into_response());
                }
            }
        } else {
            None
        }
    } else {
        None
    };
    let slug = slugify(title);
    db::query!(
        "INSERT INTO blogs (language_id, title, slug, main_image, content, serial_number, created_at, updated_at) \
         VALUES ({lid}, {title}, {slug}, {image_name}, {content}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Blog post created.");
    Ok(Redirect::to("/admin/blogs").into_response())
}

/// `POST /admin/blogs/{id}/update`
pub async fn blogs_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Blogs").await {
        return Ok(r);
    }
    let existing = db::query!("SELECT main_image FROM blogs WHERE id = {id} LIMIT 1")
        .select_one_as::<BlogImageRow>()
        .await?;
    let Some(existing) = existing else {
        session.flash("error", "Blog post not found.");
        return Ok(Redirect::to("/admin/blogs").into_response());
    };
    let input = match request.validate::<BlogFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid blog submission.");
            return Ok(Redirect::to("/admin/blogs").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim();
    let content = input.content.as_deref().unwrap_or("").trim();
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    if title.is_empty() || content.is_empty() {
        session.flash("error", "Title and content are required.");
        return Ok(Redirect::to("/admin/blogs").into_response());
    }
    let new_image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/front/img/blogs",
                "blog",
                true,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(n) => {
                    if let Some(old) = existing.main_image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img/blogs", old).await;
                    }
                    Some(n)
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/blogs").into_response());
                }
            }
        } else {
            existing.main_image
        }
    } else {
        existing.main_image
    };
    let slug = slugify(title);
    db::query!(
        "UPDATE blogs SET title = {title}, slug = {slug}, main_image = {new_image}, content = {content}, serial_number = {serial}, updated_at = NOW() WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "Blog post updated.");
    Ok(Redirect::to("/admin/blogs").into_response())
}

pub async fn blogs_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Blogs").await {
        return Ok(r);
    }
    if let Some(old) = db::query!("SELECT main_image FROM blogs WHERE id = {id} LIMIT 1")
        .select_one_as::<BlogImageRow>()
        .await?
        .and_then(|r| r.main_image)
    {
        helpers::delete_stored_upload_if_local("assets/front/img/blogs", &old).await;
    }
    db::query!("DELETE FROM blogs WHERE id = {id}")
        .delete()
        .await?;
    session.flash("success", "Blog post deleted.");
    Ok(Redirect::to("/admin/blogs").into_response())
}

// ---------- Basic Settings ----------

pub async fn settings_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Settings").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (_brand, _color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let b = db::query!(
        "SELECT id, website_title, base_color, footer_text, CAST(copyright_text AS CHAR) AS copyright_text, \
                logo, favicon, preloader, enamad_status, enamad_code, enamad_site_id, \
                CAST(enamad_secret_key AS CHAR) AS enamad_secret_key, enamad_logo_type \
         FROM basic_settings ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<BrandRow>()
    .await?;
    let smtp = db::query!(
        "SELECT id, is_smtp, smtp_host, smtp_port, encryption, smtp_username, smtp_password, \
                from_mail, from_name, to_mail \
         FROM basic_extendeds ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<SmtpRow>()
    .await?;

    let (
        wtitle,
        bcolor,
        ftext,
        ctext,
        logo,
        favicon,
        preloader,
        en_status,
        en_code,
        en_site_id,
        en_secret_mask,
        en_logo_type,
    ) = match b {
        Some(r) => (
            r.website_title.unwrap_or_else(|| "ProResume".to_string()),
            helpers::normalize_hex_color(r.base_color.as_deref().unwrap_or("007bff"), "007bff"),
            r.footer_text.unwrap_or_default(),
            r.copyright_text.unwrap_or_default(),
            r.logo.unwrap_or_default(),
            r.favicon.unwrap_or_default(),
            r.preloader.unwrap_or_default(),
            r.enamad_status,
            r.enamad_code.unwrap_or_default(),
            r.enamad_site_id.unwrap_or_default(),
            mask_secret_preview(r.enamad_secret_key.as_deref().unwrap_or("")),
            r.enamad_logo_type.unwrap_or_else(|| "auto".to_string()),
        ),
        None => (
            "ProResume".to_string(),
            "007bff".to_string(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            0,
            String::new(),
            String::new(),
            String::new(),
            "auto".to_string(),
        ),
    };

    let (is_smtp, s_host, s_port, s_enc, s_user, s_pass_mask, f_mail, f_name, t_mail) = match smtp
    {
        Some(s) => (
            s.is_smtp,
            s.smtp_host.unwrap_or_default(),
            s.smtp_port.unwrap_or_default(),
            s.encryption.unwrap_or_default(),
            s.smtp_username.unwrap_or_default(),
            mask_secret_preview(s.smtp_password.as_deref().unwrap_or("")),
            s.from_mail.unwrap_or_default(),
            s.from_name.unwrap_or_default(),
            s.to_mail.unwrap_or_default(),
        ),
        None => (
            0,
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ),
    };

    let img_preview = |val: &str| -> String {
        if val.trim().is_empty() {
            String::new()
        } else {
            format!(
                "<img src=\"/assets/front/img/{}\" alt=\"\" style=\"height:32px;margin-top:4px\">",
                esc(val)
            )
        }
    };

    let body = format!(
        r#"<div class="card"><h3>Site Basic Settings, Media, SMTP &amp; Enamad</h3>
<form method="post" action="/admin/basic-settings/update" enctype="multipart/form-data">
  <input type="hidden" name="_token" value="{csrf}">
  <div class="form-grid">
    <div class="field"><label>Website Title</label><input name="website_title" value="{wt}"></div>
    <div class="field"><label>Base Color (hex)</label><input name="base_color" value="{bc}"></div>
    <div class="field"><label>Logo (PNG/JPG/WebP)</label><input type="file" name="logo" accept="image/png,image/jpeg,image/webp,image/gif">{logo_prev}</div>
    <div class="field"><label>Favicon (PNG/JPG/WebP)</label><input type="file" name="favicon" accept="image/png,image/jpeg,image/webp,image/gif">{fav_prev}</div>
    <div class="field"><label>Preloader (PNG/GIF/WebP)</label><input type="file" name="preloader" accept="image/png,image/jpeg,image/webp,image/gif">{pre_prev}</div>
  </div>
  <div class="field"><label>Footer Text</label><textarea name="footer_text" rows="2">{ft}</textarea></div>
  <div class="field"><label>Copyright Text (HTML allowed)</label><textarea name="copyright_text" rows="2">{ct}</textarea></div>

  <h3 style="margin-top:18px">SMTP Mail Settings</h3>
  <div class="form-grid">
    <div class="field"><label>SMTP Enabled</label><select name="is_smtp"><option value="0"{smtp_0}>Disabled</option><option value="1"{smtp_1}>Enabled</option></select></div>
    <div class="field"><label>SMTP Host</label><input name="smtp_host" value="{s_host}"></div>
    <div class="field"><label>SMTP Port</label><input name="smtp_port" value="{s_port}"></div>
    <div class="field"><label>Encryption</label><input name="encryption" value="{s_enc}" placeholder="tls / ssl"></div>
    <div class="field"><label>SMTP Username</label><input name="smtp_username" value="{s_user}"></div>
    <div class="field"><label>SMTP Password (blank keeps existing)</label><input type="password" name="smtp_password" value="" placeholder="{s_pass_mask}"></div>
    <div class="field"><label>From Email</label><input type="email" name="from_mail" value="{f_mail}"></div>
    <div class="field"><label>From Name</label><input name="from_name" value="{f_name}"></div>
    <div class="field"><label>Contact Recipient (To Email)</label><input type="email" name="to_mail" value="{t_mail}"></div>
  </div>

  <h3 style="margin-top:18px">Enamad Trust Seal Settings</h3>
  <div class="form-grid">
    <div class="field"><label>Enamad Status</label><select name="enamad_status"><option value="0"{en_0}>Disabled</option><option value="1"{en_1}>Enabled</option></select></div>
    <div class="field"><label>Enamad Site ID</label><input name="enamad_site_id" value="{en_site_id}"></div>
    <div class="field"><label>Enamad Secret Key (blank keeps existing)</label><input type="password" name="enamad_secret_key" value="" placeholder="{en_secret_mask}"></div>
    <div class="field"><label>Enamad Logo Type</label><input name="enamad_logo_type" value="{en_logo_type}" placeholder="auto"></div>
  </div>
  <div class="field"><label>Enamad Seal Code</label><textarea name="enamad_code" rows="2">{en_code}</textarea></div>

  <button class="btn" type="submit">Save Settings</button>
</form></div>"#,
        csrf = esc(&csrf),
        wt = esc(&wtitle),
        bc = esc(&bcolor),
        logo_prev = img_preview(&logo),
        fav_prev = img_preview(&favicon),
        pre_prev = img_preview(&preloader),
        ft = esc(&ftext),
        ct = esc(&ctext),
        smtp_0 = if is_smtp != 1 { " selected" } else { "" },
        smtp_1 = if is_smtp == 1 { " selected" } else { "" },
        s_host = esc(&s_host),
        s_port = esc(&s_port),
        s_enc = esc(&s_enc),
        s_user = esc(&s_user),
        s_pass_mask = esc(if s_pass_mask.is_empty() { "Unset" } else { &s_pass_mask }),
        f_mail = esc(&f_mail),
        f_name = esc(&f_name),
        t_mail = esc(&t_mail),
        en_0 = if en_status != 1 { " selected" } else { "" },
        en_1 = if en_status == 1 { " selected" } else { "" },
        en_site_id = esc(&en_site_id),
        en_secret_mask = esc(if en_secret_mask.is_empty() { "Unset" } else { &en_secret_mask }),
        en_logo_type = esc(&en_logo_type),
        en_code = esc(&en_code),
    );
    let nav = admin_nav_filtered("settings", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Site Settings",
        brand: &wtitle,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &bcolor,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn settings_update(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Settings").await {
        return Ok(r);
    }
    let input = match request.validate::<BasicSettingsInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid basic settings submission.");
            return Ok(Redirect::to("/admin/basic-settings").into_response());
        }
    };

    let existing_bs = db::query!(
        "SELECT id, website_title, base_color, footer_text, CAST(copyright_text AS CHAR) AS copyright_text, \
                logo, favicon, preloader, enamad_status, enamad_code, enamad_site_id, \
                CAST(enamad_secret_key AS CHAR) AS enamad_secret_key, enamad_logo_type \
         FROM basic_settings ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<BrandRow>()
    .await?;

    let wtitle = input
        .website_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("ProResume");
    let bcolor = helpers::normalize_hex_color(
        input.base_color.as_deref().unwrap_or("007bff"),
        "007bff",
    );
    let ftext = input.footer_text.as_deref().map(str::trim).unwrap_or("");
    let ctext = input.copyright_text.as_deref().map(str::trim).unwrap_or("");
    let en_status: i64 = if input.enamad_status.as_deref().map(|s| s.trim() == "1").unwrap_or(false) {
        1
    } else {
        0
    };
    let en_code = input.enamad_code.as_deref().map(str::trim).unwrap_or("");
    let en_site_id = input.enamad_site_id.as_deref().map(str::trim).unwrap_or("");
    let en_logo_type = input
        .enamad_logo_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("auto");

    let mut logo_val = existing_bs.as_ref().and_then(|b| b.logo.clone());
    let mut fav_val = existing_bs.as_ref().and_then(|b| b.favicon.clone());
    let mut pre_val = existing_bs.as_ref().and_then(|b| b.preloader.clone());

    if let Some(file) = &input.logo {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(file, "assets/front/img", "logo", true, 5 * 1024 * 1024).await {
                Ok(n) => {
                    if let Some(old) = logo_val.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img", old).await;
                    }
                    logo_val = Some(n);
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/basic-settings").into_response());
                }
            }
        }
    }
    if let Some(file) = &input.favicon {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(file, "assets/front/img", "fav", true, 2 * 1024 * 1024).await {
                Ok(n) => {
                    if let Some(old) = fav_val.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img", old).await;
                    }
                    fav_val = Some(n);
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/basic-settings").into_response());
                }
            }
        }
    }
    if let Some(file) = &input.preloader {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(file, "assets/front/img", "pre", true, 5 * 1024 * 1024).await {
                Ok(n) => {
                    if let Some(old) = pre_val.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img", old).await;
                    }
                    pre_val = Some(n);
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/basic-settings").into_response());
                }
            }
        }
    }

    let en_secret = match input
        .enamad_secret_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(new_s) => Some(new_s.to_string()),
        None => existing_bs.as_ref().and_then(|b| b.enamad_secret_key.clone()),
    };

    if let Some(bs) = existing_bs {
        let bs_id = bs.id;
        db::query!(
            "UPDATE basic_settings SET website_title = {wtitle}, base_color = {bcolor}, \
             footer_text = {ftext}, copyright_text = {ctext}, logo = {logo_val}, favicon = {fav_val}, \
             preloader = {pre_val}, enamad_status = {en_status}, enamad_code = {en_code}, \
             enamad_site_id = {en_site_id}, enamad_secret_key = {en_secret}, enamad_logo_type = {en_logo_type} \
             WHERE id = {bs_id}"
        )
        .update()
        .await?;
    }

    if let Some(be) = db::query!(
        "SELECT id, is_smtp, smtp_host, smtp_port, encryption, smtp_username, smtp_password, from_mail, from_name, to_mail \
         FROM basic_extendeds ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<SmtpRow>()
    .await?
    {
        let be_id = be.id;
        let is_smtp: i64 = if input.is_smtp.as_deref().map(|s| s.trim() == "1").unwrap_or(false) {
            1
        } else {
            0
        };
        let s_host = input.smtp_host.as_deref().map(str::trim).unwrap_or("");
        let s_port = input.smtp_port.as_deref().map(str::trim).unwrap_or("");
        let s_enc = input.encryption.as_deref().map(str::trim).unwrap_or("");
        let s_user = input.smtp_username.as_deref().map(str::trim).unwrap_or("");
        let s_pass = match input
            .smtp_password
            .as_deref()
            .filter(|s| !s.is_empty())
        {
            Some(p) => Some(p.to_string()),
            None => be.smtp_password,
        };
        let f_mail = input.from_mail.as_deref().map(str::trim).unwrap_or("");
        let f_name = input.from_name.as_deref().map(str::trim).unwrap_or("");
        let t_mail = input.to_mail.as_deref().map(str::trim).unwrap_or("");
        db::query!(
            "UPDATE basic_extendeds SET is_smtp = {is_smtp}, smtp_host = {s_host}, smtp_port = {s_port}, \
             encryption = {s_enc}, smtp_username = {s_user}, smtp_password = {s_pass}, \
             from_mail = {f_mail}, from_name = {f_name}, to_mail = {t_mail} WHERE id = {be_id}"
        )
        .update()
        .await?;
    }

    session.flash("success", "Site settings updated.");
    Ok(Redirect::to("/admin/basic-settings").into_response())
}

// ---------- Menu Builder ----------

pub async fn menus_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Menu Builder").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let lid = default_lang_id().await;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let raw = db::query!("SELECT CAST(menus AS CHAR) AS menus FROM menus WHERE language_id = {lid} LIMIT 1")
        .scalar::<String>()
        .await?
        .unwrap_or_else(|| "[]".to_string());
    let body = format!(
        r#"<div class="card"><h3>Menu Builder (Default Language JSON)</h3>
<form method="post" action="/admin/menus/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Menus JSON Array</label><textarea name="menus" rows="16" style="font-family:monospace">{raw}</textarea></div>
  <button class="btn" type="submit">Save Menu</button>
</form></div>"#,
        csrf = esc(&csrf),
        raw = esc(&raw),
    );
    let nav = admin_nav_filtered("menus", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Menu Builder",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn menus_update(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Menu Builder").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let raw = f.get("menus").map(|s| s.trim()).unwrap_or("[]");
    if let Err(msg) = validate_menu_json(raw) {
        session.flash("error", msg);
        return Ok(Redirect::to("/admin/menus").into_response());
    }
    let exists = db::query!("SELECT COUNT(*) FROM menus WHERE language_id = {lid}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if exists > 0 {
        db::query!("UPDATE menus SET menus = {raw} WHERE language_id = {lid}")
            .update()
            .await?;
    } else {
        db::query!("INSERT INTO menus (language_id, menus) VALUES ({lid}, {raw})")
            .insert()
            .await?;
    }
    session.flash("success", "Menu updated.");
    Ok(Redirect::to("/admin/menus").into_response())
}

// ---------- Roles & Admins ----------

fn permission_matrix_html(selected: &[String]) -> String {
    let mut out = String::from("<div style=\"display:flex;flex-wrap:wrap;gap:6px;margin:8px 0 12px\">");
    for perm in ADMIN_PERMISSIONS {
        let chk = if selected.iter().any(|p| p == perm) {
            " checked"
        } else {
            ""
        };
        out.push_str(&format!(
            "<label style=\"display:inline-flex;align-items:center;gap:5px;padding:4px 8px;border:1px solid var(--border);border-radius:7px;font-size:12.5px;cursor:pointer\">\
             <input type=\"checkbox\" name=\"permissions[]\" value=\"{}\" {}> {}</label>",
            esc(perm),
            chk,
            esc(perm),
        ));
    }
    out.push_str("</div>");
    out
}

pub async fn roles_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Role Management").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, CAST(permissions AS CHAR) AS permissions FROM roles ORDER BY id ASC")
        .select_as::<RoleRow>()
        .await?;
    let mut html = String::new();
    for r in &rows {
        let list = rbac::parse_permissions_list(r.permissions.as_deref());
        let rname = r.name.clone().unwrap_or_default();
        let matrix = permission_matrix_html(&list);
        html.push_str(&format!(
            "<tr><td>{}</td><td><strong>{}</strong></td><td>{} permissions</td>\
             <td>\
               <details><summary class=\"btn btn-outline\" style=\"display:inline-block;margin-bottom:4px\">Edit &amp; Permissions</summary>\
                 <form method=\"post\" action=\"/admin/roles/{}/update\" style=\"margin-top:8px;min-width:340px\">\
                   <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                   <div class=\"field\"><label>Role Name *</label><input name=\"name\" value=\"{}\" required></div>\
                   <div style=\"font-size:12.5px;font-weight:600;margin-top:6px\">Permissions Matrix</div>\
                   {}\
                   <button class=\"btn\" type=\"submit\">Save Role</button>\
                 </form>\
               </details> {}\
             </td></tr>",
            r.id,
            esc(&rname),
            list.len(),
            r.id,
            esc(&csrf),
            esc(&rname),
            matrix,
            delete_btn(&format!("/admin/roles/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"4\">No roles found.</td></tr>");
    }
    let create_matrix = permission_matrix_html(&[]);
    let body = format!(
        r#"<div class="card"><h3>Create Role</h3>
<form method="post" action="/admin/roles/store">
  <input type="hidden" name="_token" value="{csrf}">
  <div class="field" style="max-width:360px"><label>Role Name *</label><input name="name" placeholder="e.g. Support Agent" required></div>
  <div style="font-size:13px;font-weight:600">Permissions Matrix</div>
  {create_matrix}
  <button class="btn" type="submit">Create Role</button>
</form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Role</th><th>Permissions</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("roles", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Roles",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn admins_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Admins Management").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let roles = db::query!("SELECT id, name, CAST(permissions AS CHAR) AS permissions FROM roles ORDER BY id ASC")
        .select_as::<RoleRow>()
        .await?;
    let rows = db::query!(
        "SELECT a.id, a.role_id, r.name AS role_name, a.username, a.email, a.first_name, a.last_name, a.image, a.status \
         FROM admins a LEFT JOIN roles r ON r.id = a.role_id ORDER BY a.id ASC"
    )
    .select_as::<AdminListRow>()
    .await?;

    let role_options = |selected_id: Option<i64>| -> String {
        let mut opts = String::new();
        for r in &roles {
            let sel = if selected_id == Some(r.id) { " selected" } else { "" };
            opts.push_str(&format!(
                "<option value=\"{}\"{}>{}</option>",
                r.id,
                sel,
                esc(&r.name.clone().unwrap_or_default()),
            ));
        }
        opts
    };

    let mut html = String::new();
    for a in &rows {
        let avatar = match a.image.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(img) => format!(
                "<img src=\"/assets/admin/img/propics/{}\" alt=\"\" style=\"height:34px;width:34px;border-radius:50%;object-fit:cover\">",
                esc(img)
            ),
            None => "-".to_string(),
        };
        let role_lbl = if a.role_id.is_none() || a.role_id == Some(0) {
            "<span class=\"badge badge-ok\">Super Admin</span>".to_string()
        } else {
            esc(&a.role_name.clone().unwrap_or_else(|| "Role".to_string()))
        };
        let st_badge = if a.status == 1 {
            "<span class=\"badge badge-ok\">Active</span>"
        } else {
            "<span class=\"badge badge-err\">Disabled</span>"
        };
        let toggle_btn = if a.id != 1 && a.id != admin.id {
            format!(
                "<form method=\"post\" action=\"/admin/admins/{}/toggle\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">{}</button></form> ",
                a.id,
                esc(&csrf),
                if a.status == 1 { "Disable" } else { "Enable" },
            )
        } else {
            String::new()
        };
        let del_btn = if a.id != 1 && a.id != admin.id {
            delete_btn(&format!("/admin/admins/{}/delete", a.id), &csrf)
        } else {
            String::new()
        };
        let role_select = if a.id == 1 {
            String::new()
        } else {
            format!(
                "<div class=\"field\"><label>Role *</label><select name=\"role_id\" required>{}</select></div>",
                role_options(a.role_id)
            )
        };
        let uname = a.username.clone().unwrap_or_default();
        let email = a.email.clone().unwrap_or_default();
        let fname = a.first_name.clone().unwrap_or_default();
        let lname = a.last_name.clone().unwrap_or_default();
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{} {}<br><small>@{}</small></td><td>{}</td><td>{}</td><td>{}</td>\
             <td>\
               <details><summary class=\"btn btn-outline\" style=\"display:inline-block;margin-bottom:4px\">Edit</summary>\
                 <form method=\"post\" action=\"/admin/admins/{}/update\" enctype=\"multipart/form-data\" style=\"margin-top:8px;min-width:260px\">\
                   <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                   <div class=\"field\"><label>First Name *</label><input name=\"first_name\" value=\"{}\" required></div>\
                   <div class=\"field\"><label>Last Name *</label><input name=\"last_name\" value=\"{}\" required></div>\
                   <div class=\"field\"><label>Username *</label><input name=\"username\" value=\"{}\" required></div>\
                   <div class=\"field\"><label>Email *</label><input type=\"email\" name=\"email\" value=\"{}\" required></div>\
                   {}\
                   <div class=\"field\"><label>New Password (optional)</label><input type=\"password\" name=\"password\" minlength=\"8\"></div>\
                   <div class=\"field\"><label>Avatar</label><input type=\"file\" name=\"image\" accept=\"image/png,image/jpeg\"></div>\
                   <button class=\"btn\" type=\"submit\">Save Admin</button>\
                 </form>\
               </details> {}{}\
             </td></tr>",
            a.id,
            avatar,
            esc(&fname),
            esc(&lname),
            esc(&uname),
            esc(&email),
            role_lbl,
            st_badge,
            a.id,
            esc(&csrf),
            esc(&fname),
            esc(&lname),
            esc(&uname),
            esc(&email),
            role_select,
            toggle_btn,
            del_btn,
        ));
    }

    let body = format!(
        r#"<div class="card"><h3>Create Staff Admin</h3>
<form method="post" action="/admin/admins/store" enctype="multipart/form-data">
  <input type="hidden" name="_token" value="{csrf}">
  <div class="form-grid">
    <div class="field"><label>First Name *</label><input name="first_name" required></div>
    <div class="field"><label>Last Name *</label><input name="last_name" required></div>
    <div class="field"><label>Username *</label><input name="username" required></div>
    <div class="field"><label>Email *</label><input type="email" name="email" required></div>
    <div class="field"><label>Password (min 8) *</label><input type="password" name="password" minlength="8" required></div>
    <div class="field"><label>Role *</label><select name="role_id" required>{create_roles}</select></div>
    <div class="field"><label>Avatar (JPG/PNG)</label><input type="file" name="image" accept="image/png,image/jpeg"></div>
  </div>
  <button class="btn" type="submit">Create Admin</button>
</form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Avatar</th><th>Admin</th><th>Email</th><th>Role</th><th>Status</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
        create_roles = role_options(None),
    );
    let nav = admin_nav_filtered("admins", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Admins",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

// ---------- SEO & Popups ----------

pub async fn seo_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Settings").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let lid = default_lang_id().await;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let row = db::query!(
        "SELECT id, language_id, home_meta_keywords, home_meta_description, pricing_meta_keywords, pricing_meta_description \
         FROM seos WHERE language_id = {lid} LIMIT 1"
    )
    .select_one_as::<SeoRow>()
    .await?;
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
        csrf = esc(&csrf),
        hk = esc(&hk),
        hd = esc(&hd),
        pk = esc(&pk),
        pd = esc(&pd),
    );
    let nav = admin_nav_filtered("seo", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "SEO Settings",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn seo_update(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Settings").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let hk = f.get("home_meta_keywords").map(|s| s.trim()).unwrap_or("");
    let hd = f.get("home_meta_description").map(|s| s.trim()).unwrap_or("");
    let pk = f.get("pricing_meta_keywords").map(|s| s.trim()).unwrap_or("");
    let pd = f.get("pricing_meta_description").map(|s| s.trim()).unwrap_or("");
    let exists = db::query!("SELECT COUNT(*) FROM seos WHERE language_id = {lid}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if exists > 0 {
        db::query!(
            "UPDATE seos SET home_meta_keywords = {hk}, home_meta_description = {hd}, \
             pricing_meta_keywords = {pk}, pricing_meta_description = {pd} WHERE language_id = {lid}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "INSERT INTO seos (language_id, home_meta_keywords, home_meta_description, pricing_meta_keywords, pricing_meta_description) \
             VALUES ({lid}, {hk}, {hd}, {pk}, {pd})"
        )
        .insert()
        .await?;
    }
    session.flash("success", "SEO settings saved.");
    Ok(Redirect::to("/admin/seo").into_response())
}

pub async fn popups_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Announcement Popup").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, name, image, background_image, background_color, CAST(background_opacity AS DOUBLE) AS background_opacity, \
                title, text, button_text, button_url, button_color, end_date, end_time, type AS popup_type, status, delay, serial_number \
         FROM popups ORDER BY id DESC LIMIT 100"
    )
    .select_as::<PopupListRow>()
    .await?;

    let mut html = String::new();
    for p in &rows {
        let img_preview = match p.image.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(img) => format!(
                "<img src=\"/assets/front/img/popups/{}\" alt=\"\" style=\"height:36px;border-radius:6px\">",
                esc(img)
            ),
            None => match p.background_image.as_deref().filter(|s| !s.trim().is_empty()) {
                Some(bg) => format!(
                    "<img src=\"/assets/front/img/popups/{}\" alt=\"\" style=\"height:36px;border-radius:6px\">",
                    esc(bg)
                ),
                None => "-".to_string(),
            },
        };
        let nm = p.name.clone().unwrap_or_default();
        let ttl = p.title.clone().unwrap_or_default();
        let txt = p.text.clone().unwrap_or_default();
        let bt = p.button_text.clone().unwrap_or_default();
        let bu = p.button_url.clone().unwrap_or_default();
        let bc = p.button_color.clone().unwrap_or_else(|| "#007bff".to_string());
        let bgc = p.background_color.clone().unwrap_or_else(|| "#ffffff".to_string());
        let bgo = p.background_opacity.unwrap_or(1.0);
        let ed = p.end_date.clone().unwrap_or_default();
        let et = p.end_time.clone().unwrap_or_default();
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>Type {}</td><td>{}ms</td><td>{}</td>\
             <td>\
               <form method=\"post\" action=\"/admin/popups/{}/toggle\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Toggle</button></form> \
               <details style=\"display:inline-block\"><summary class=\"btn btn-outline\">Edit</summary>\
                 <form method=\"post\" action=\"/admin/popups/{}/update\" enctype=\"multipart/form-data\" style=\"margin-top:8px;min-width:290px\">\
                   <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                   <div class=\"field\"><label>Name *</label><input name=\"name\" value=\"{}\" required></div>\
                   <div class=\"field\"><label>Type (1-7)</label><input type=\"number\" min=\"1\" max=\"7\" name=\"type\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Title</label><input name=\"title\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Text</label><textarea name=\"text\" rows=\"2\">{}</textarea></div>\
                   <div class=\"field\"><label>Button Text</label><input name=\"button_text\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Button URL</label><input name=\"button_url\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Button Color</label><input name=\"button_color\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Bg Color</label><input name=\"background_color\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Bg Opacity (0-1)</label><input type=\"number\" step=\"0.05\" min=\"0\" max=\"1\" name=\"background_opacity\" value=\"{:.2}\"></div>\
                   <div class=\"field\"><label>Delay (ms)</label><input type=\"number\" min=\"0\" name=\"delay\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Order</label><input type=\"number\" name=\"serial_number\" value=\"{}\"></div>\
                   <div class=\"field\"><label>End Date</label><input type=\"date\" name=\"end_date\" value=\"{}\"></div>\
                   <div class=\"field\"><label>End Time</label><input name=\"end_time\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Image</label><input type=\"file\" name=\"image\" accept=\"image/png,image/jpeg,image/webp\"></div>\
                   <div class=\"field\"><label>Background Image</label><input type=\"file\" name=\"background_image\" accept=\"image/png,image/jpeg,image/webp\"></div>\
                   <button class=\"btn\" type=\"submit\">Save</button>\
                 </form>\
               </details> {}\
             </td></tr>",
            p.id,
            img_preview,
            esc(&nm),
            p.popup_type,
            p.delay,
            if p.status == 1 { "<span class=\"badge badge-ok\">Active</span>" } else { "<span class=\"badge badge-warn\">Inactive</span>" },
            p.id,
            esc(&csrf),
            p.id,
            esc(&csrf),
            esc(&nm),
            p.popup_type,
            esc(&ttl),
            esc(&txt),
            esc(&bt),
            esc(&bu),
            esc(&bc),
            esc(&bgc),
            bgo,
            p.delay,
            p.serial_number,
            esc(&ed),
            esc(&et),
            delete_btn(&format!("/admin/popups/{}/delete", p.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"7\">No popups found.</td></tr>");
    }
    let body = format!(
        r##"<div class="card"><h3>Add Announcement Popup</h3>
<form method="post" action="/admin/popups/store" enctype="multipart/form-data">
  <input type="hidden" name="_token" value="{csrf}">
  <div class="form-grid">
    <div class="field"><label>Name *</label><input name="name" required></div>
    <div class="field"><label>Popup Type (1-7)</label><input type="number" min="1" max="7" name="type" value="1"></div>
    <div class="field"><label>Title</label><input name="title"></div>
    <div class="field"><label>Button Text</label><input name="button_text"></div>
    <div class="field"><label>Button URL</label><input name="button_url" placeholder="https://..."></div>
    <div class="field"><label>Button Color</label><input name="button_color" value="#007bff"></div>
    <div class="field"><label>Background Color</label><input name="background_color" value="#0f172a"></div>
    <div class="field"><label>Background Opacity (0-1)</label><input type="number" step="0.05" min="0" max="1" name="background_opacity" value="0.90"></div>
    <div class="field"><label>Delay (ms)</label><input type="number" min="0" name="delay" value="1000"></div>
    <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
    <div class="field"><label>End Date</label><input type="date" name="end_date"></div>
    <div class="field"><label>End Time</label><input name="end_time" placeholder="23:59"></div>
    <div class="field"><label>Popup Image</label><input type="file" name="image" accept="image/png,image/jpeg,image/webp"></div>
    <div class="field"><label>Background Image</label><input type="file" name="background_image" accept="image/png,image/jpeg,image/webp"></div>
  </div>
  <div class="field"><label>Text</label><textarea name="text" rows="2"></textarea></div>
  <button class="btn" type="submit">Create Popup</button>
</form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Media</th><th>Name</th><th>Type</th><th>Delay</th><th>Status</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"##,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("popups", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Announcement Popups",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn popups_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Announcement Popup").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let input = match request.validate::<PopupFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid popup submission.");
            return Ok(Redirect::to("/admin/popups").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim();
    if name.is_empty() {
        session.flash("error", "Popup name is required.");
        return Ok(Redirect::to("/admin/popups").into_response());
    }
    let ptype: i64 = input
        .popup_type
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1)
        .clamp(1, 7);
    let title = input.title.as_deref().unwrap_or("").trim();
    let text = input.text.as_deref().unwrap_or("").trim();
    let button_text = input.button_text.as_deref().unwrap_or("").trim();
    let raw_btn_url = input.button_url.as_deref().unwrap_or("").trim();
    let button_url = if raw_btn_url.is_empty() {
        String::new()
    } else {
        helpers::safe_http_url(raw_btn_url, false)
    };
    let button_color = helpers::normalize_hex_color(
        input.button_color.as_deref().unwrap_or("#007bff"),
        "#007bff",
    );
    let bg_color = helpers::normalize_hex_color(
        input.background_color.as_deref().unwrap_or("#0f172a"),
        "#0f172a",
    );
    let bg_opacity: f64 = input
        .background_opacity
        .as_deref()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    let delay: i64 = input
        .delay
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1000)
        .max(0);
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    let end_date = input.end_date.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let end_time = input.end_time.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(file, "assets/front/img/popups", "pop", true, 5 * 1024 * 1024).await {
                Ok(n) => Some(n),
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/popups").into_response());
                }
            }
        } else {
            None
        }
    } else {
        None
    };
    let bg_image = if let Some(file) = &input.background_image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(file, "assets/front/img/popups", "pbg", true, 5 * 1024 * 1024).await {
                Ok(n) => Some(n),
                Err(msg) => {
                    if let Some(img) = image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img/popups", img).await;
                    }
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/popups").into_response());
                }
            }
        } else {
            None
        }
    } else {
        None
    };

    db::query!(
        "INSERT INTO popups (language_id, name, image, background_image, background_color, background_opacity, \
         title, text, button_text, button_url, button_color, end_date, end_time, delay, serial_number, type, status, created_at, updated_at) \
         VALUES ({lid}, {name}, {image}, {bg_image}, {bg_color}, {bg_opacity}, {title}, {text}, {button_text}, \
         {button_url}, {button_color}, {end_date}, {end_time}, {delay}, {serial}, {ptype}, 1, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Popup created.");
    Ok(Redirect::to("/admin/popups").into_response())
}

pub async fn popups_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Announcement Popup").await {
        return Ok(r);
    }
    let existing = db::query!("SELECT image, background_image FROM popups WHERE id = {id} LIMIT 1")
        .select_one_as::<PopupImagesRow>()
        .await?;
    let Some(existing) = existing else {
        session.flash("error", "Popup not found.");
        return Ok(Redirect::to("/admin/popups").into_response());
    };
    let input = match request.validate::<PopupFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid popup submission.");
            return Ok(Redirect::to("/admin/popups").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim();
    if name.is_empty() {
        session.flash("error", "Popup name is required.");
        return Ok(Redirect::to("/admin/popups").into_response());
    }
    let ptype: i64 = input
        .popup_type
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1)
        .clamp(1, 7);
    let title = input.title.as_deref().unwrap_or("").trim();
    let text = input.text.as_deref().unwrap_or("").trim();
    let button_text = input.button_text.as_deref().unwrap_or("").trim();
    let raw_btn_url = input.button_url.as_deref().unwrap_or("").trim();
    let button_url = if raw_btn_url.is_empty() {
        String::new()
    } else {
        helpers::safe_http_url(raw_btn_url, false)
    };
    let button_color = helpers::normalize_hex_color(
        input.button_color.as_deref().unwrap_or("#007bff"),
        "#007bff",
    );
    let bg_color = helpers::normalize_hex_color(
        input.background_color.as_deref().unwrap_or("#0f172a"),
        "#0f172a",
    );
    let bg_opacity: f64 = input
        .background_opacity
        .as_deref()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    let delay: i64 = input
        .delay
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1000)
        .max(0);
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    let end_date = input.end_date.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let end_time = input.end_time.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(file, "assets/front/img/popups", "pop", true, 5 * 1024 * 1024).await {
                Ok(n) => {
                    if let Some(old) = existing.image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img/popups", old).await;
                    }
                    Some(n)
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/popups").into_response());
                }
            }
        } else {
            existing.image
        }
    } else {
        existing.image
    };
    let bg_image = if let Some(file) = &input.background_image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(file, "assets/front/img/popups", "pbg", true, 5 * 1024 * 1024).await {
                Ok(n) => {
                    if let Some(old) = existing.background_image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img/popups", old).await;
                    }
                    Some(n)
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/popups").into_response());
                }
            }
        } else {
            existing.background_image
        }
    } else {
        existing.background_image
    };

    db::query!(
        "UPDATE popups SET name = {name}, image = {image}, background_image = {bg_image}, \
         background_color = {bg_color}, background_opacity = {bg_opacity}, title = {title}, text = {text}, \
         button_text = {button_text}, button_url = {button_url}, button_color = {button_color}, \
         end_date = {end_date}, end_time = {end_time}, delay = {delay}, serial_number = {serial}, type = {ptype}, updated_at = NOW() \
         WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "Popup updated.");
    Ok(Redirect::to("/admin/popups").into_response())
}

pub async fn popup_toggle(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Announcement Popup").await {
        return Ok(r);
    }
    db::query!("UPDATE popups SET status = IF(status = 1, 0, 1) WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "Popup status toggled.");
    Ok(Redirect::to("/admin/popups").into_response())
}

pub async fn popups_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Announcement Popup").await {
        return Ok(r);
    }
    if let Some(imgs) = db::query!("SELECT image, background_image FROM popups WHERE id = {id} LIMIT 1")
        .select_one_as::<PopupImagesRow>()
        .await?
    {
        if let Some(img) = imgs.image.as_deref() {
            helpers::delete_stored_upload_if_local("assets/front/img/popups", img).await;
        }
        if let Some(bg) = imgs.background_image.as_deref() {
            helpers::delete_stored_upload_if_local("assets/front/img/popups", bg).await;
        }
    }
    db::query!("DELETE FROM popups WHERE id = {id}")
        .delete()
        .await?;
    session.flash("success", "Popup deleted.");
    Ok(Redirect::to("/admin/popups").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validate_menu_json_requires_valid_array() {
        assert!(validate_menu_json(r#"[{"text":"Home","type":"home"}]"#).is_ok());
        assert!(validate_menu_json(r#"{"not":"array"}"#).is_err());
        assert!(validate_menu_json("broken").is_err());
    }

    #[test]
    fn admin_permissions_list_contains_all_22_php_permissions() {
        assert_eq!(ADMIN_PERMISSIONS.len(), 22);
        assert!(ADMIN_PERMISSIONS.contains(&"Dashboard"));
        assert!(ADMIN_PERMISSIONS.contains(&"Role Management"));
        assert!(ADMIN_PERMISSIONS.contains(&"Admins Management"));
        assert!(ADMIN_PERMISSIONS.contains(&"Sitemap"));
    }

    #[test]
    fn parse_string_list_field_deduplicates_arrays() {
        let v = json!({"features": ["vCard", "QR Builder", "vCard"]});
        assert_eq!(
            parse_string_list_field(&v, "features"),
            vec!["vCard".to_string(), "QR Builder".to_string()]
        );
    }
}
