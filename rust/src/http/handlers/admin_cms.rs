//! Admin Homepage CMS & Language Management (SSR, zero Node/React dependency):
//! - Languages (`"Language Management"`): store, default, keywords editor (`GET/POST /admin/languages/keywords/{id}`)
//! - Features (`"Home Page"`): index, store, delete
//! - Testimonials (`"Home Page"`): index, store, update, delete + image upload
//! - Partners (`"Home Page"`): index, store, update, delete + image upload
//! - Work Processes (`"Home Page"`): index, store, update, delete + image upload

use std::collections::{BTreeMap, HashMap};

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::config::site::Site;
use crate::support::ssr::{admin_nav_filtered, esc, panel_brand, render_panel, PanelPage};
use crate::support::{helpers, rbac};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    username: Option<String>,
    status: i64,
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
    comment: Option<String>,
    image: Option<String>,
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
    image: Option<String>,
    serial_number: i64,
}

#[derive(Debug, Clone, db::FromRow)]
struct LangKeywordsRow {
    id: i64,
    name: Option<String>,
    code: Option<String>,
    customer_keywords: Option<String>,
}

#[derive(Debug, Clone, db::FromRow)]
struct ImageOnlyRow {
    image: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct TestimonialFormInput {
    pub name: Option<String>,
    pub rank: Option<String>,
    pub comment: Option<String>,
    pub serial_number: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct PartnerFormInput {
    pub url: Option<String>,
    pub serial_number: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct ProcessFormInput {
    pub title: Option<String>,
    pub serial_number: Option<String>,
    pub image_text: Option<String>,
    pub image: Option<UploadedFile>,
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

pub fn parse_keywords_map(raw: Option<&str>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Some(text) = raw.filter(|s| !s.trim().is_empty()) else {
        return map;
    };
    if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(text) {
        for (k, v) in obj {
            let val = match v {
                Value::String(s) => s,
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                _ => String::new(),
            };
            map.insert(k, val);
        }
    }
    map
}

// ---------- Languages mutations & Keywords Editor ----------

pub async fn languages_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Language Management").await {
        return Ok(r);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let code = f.get("code").map(|s| s.trim().to_lowercase()).unwrap_or_default();
    let rtl: i64 = if f.get("rtl").map(|s| s == "1").unwrap_or(false) { 1 } else { 0 };
    if name.is_empty() || code.is_empty() {
        session.flash("error", "Language name and code are required.");
        return Ok(Redirect::to("/admin/languages").into_response());
    }
    let dup = db::query!("SELECT COUNT(*) FROM languages WHERE code = {code}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if dup > 0 {
        session.flash("error", "A language with that code already exists.");
        return Ok(Redirect::to("/admin/languages").into_response());
    }
    let seed_kw = db::query!(
        "SELECT CAST(customer_keywords AS CHAR) FROM languages WHERE is_default = 1 LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_else(|| "{}".to_string());
    db::query!(
        "INSERT INTO languages (name, code, rtl, is_default, customer_keywords, created_at, updated_at) \
         VALUES ({name}, {code}, {rtl}, 0, {seed_kw}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Language added.");
    Ok(Redirect::to("/admin/languages").into_response())
}

pub async fn languages_default(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Language Management").await {
        return Ok(r);
    }
    db::query!("UPDATE languages SET is_default = 0").update().await?;
    db::query!("UPDATE languages SET is_default = 1 WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "Default language updated.");
    Ok(Redirect::to("/admin/languages").into_response())
}

/// `GET /admin/languages/keywords/{id}`
pub async fn languages_keywords_index(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Language Management").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let row = db::query!(
        "SELECT id, name, code, CAST(customer_keywords AS CHAR) AS customer_keywords FROM languages WHERE id = {id} LIMIT 1"
    )
    .select_one_as::<LangKeywordsRow>()
    .await?;
    let Some(lang) = row else {
        session.flash("error", "Language not found.");
        return Ok(Redirect::to("/admin/languages").into_response());
    };
    let map = parse_keywords_map(lang.customer_keywords.as_deref());
    let mut inputs = String::new();
    for (k, v) in &map {
        inputs.push_str(&format!(
            "<div class=\"field\"><label><code>{}</code></label><input name=\"kw[{}]\" value=\"{}\"></div>",
            esc(k),
            esc(k),
            esc(v),
        ));
    }
    if inputs.is_empty() {
        inputs.push_str("<p style=\"color:var(--muted)\">No keywords stored yet. Add one below.</p>");
    }
    let body = format!(
        r#"<div class="card" style="display:flex;justify-content:space-between;align-items:center">
  <div><strong>Language:</strong> {} (<code>{}</code>) — {} keywords</div>
  <a class="btn btn-outline" href="/admin/languages">Back to Languages</a>
</div>
<div class="card">
  <form method="post" action="/admin/languages/keywords/{id}">
    <input type="hidden" name="_token" value="{csrf}">
    <h3>Add New Keyword</h3>
    <div class="form-grid" style="margin-bottom:16px">
      <div class="field"><label>Keyword Key</label><input name="new_key" placeholder="e.g. Portfolio"></div>
      <div class="field"><label>Translation Value</label><input name="new_value" placeholder="Translation"></div>
    </div>
    <h3>Existing Keywords</h3>
    <div class="form-grid">{inputs}</div>
    <button class="btn" type="submit" style="margin-top:12px">Save Keywords</button>
  </form>
</div>"#,
        esc(&lang.name.unwrap_or_default()),
        esc(&lang.code.unwrap_or_default()),
        map.len(),
        id = lang.id,
        csrf = esc(&csrf),
        inputs = inputs,
    );
    let nav = admin_nav_filtered("languages", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Language Keywords",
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

/// `POST /admin/languages/keywords/{id}`
pub async fn languages_keywords_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Language Management").await {
        return Ok(r);
    }
    let row = db::query!(
        "SELECT id, name, code, CAST(customer_keywords AS CHAR) AS customer_keywords FROM languages WHERE id = {id} LIMIT 1"
    )
    .select_one_as::<LangKeywordsRow>()
    .await?;
    let Some(lang) = row else {
        session.flash("error", "Language not found.");
        return Ok(Redirect::to("/admin/languages").into_response());
    };
    let mut current = parse_keywords_map(lang.customer_keywords.as_deref());
    let parsed = request.parse::<Value>().unwrap_or(Value::Null);
    if let Value::Object(map) = &parsed {
        if let Some(Value::Object(kw_obj)) = map.get("kw") {
            for (k, v) in kw_obj {
                if let Some(s) = v.as_str() {
                    current.insert(k.clone(), s.to_string());
                }
            }
        }
        let new_k = map
            .get("new_key")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        let new_v = map
            .get("new_value")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if !new_k.is_empty() {
            current.insert(
                new_k.to_string(),
                if new_v.is_empty() {
                    new_k.to_string()
                } else {
                    new_v.to_string()
                },
            );
        }
    }
    let mut json_map = Map::new();
    for (k, v) in current {
        json_map.insert(k, Value::String(v));
    }
    let json_str = Value::Object(json_map).to_string();
    db::query!(
        "UPDATE languages SET customer_keywords = {json_str}, updated_at = NOW() WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "Language keywords updated.");
    Ok(Redirect::to(&format!("/admin/languages/keywords/{}", id)).into_response())
}

// ---------- Features ----------

pub async fn features_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Home Page").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, title, icon, serial_number FROM features ORDER BY serial_number ASC, id DESC")
        .select_as::<FeatureRow>()
        .await?;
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
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"5\">No features found.</td></tr>");
    }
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
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Title</th><th>Icon</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("features", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Features",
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

pub async fn features_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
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
    db::query!(
        "INSERT INTO features (language_id, icon, title, text, serial_number) VALUES ({lid}, {icon}, {title}, {text}, {serial})"
    )
    .insert()
    .await?;
    session.flash("success", "Feature added.");
    Ok(Redirect::to("/admin/features").into_response())
}

pub async fn features_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    db::query!("DELETE FROM features WHERE id = {id}").delete().await?;
    session.flash("success", "Feature deleted.");
    Ok(Redirect::to("/admin/features").into_response())
}

// ---------- Testimonials ----------

pub async fn testimonials_index(
    session: Session,
    _site: Section<Site>,
) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Home Page").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, name, rank, CAST(comment AS CHAR) AS comment, image, serial_number \
         FROM testimonials ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<TestimonialRow>()
    .await?;

    let mut html = String::new();
    for r in &rows {
        let img_cell = match r.image.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(img) => format!(
                "<img src=\"/assets/front/img/testimonials/{}\" alt=\"\" style=\"height:40px;width:40px;object-fit:cover;border-radius:6px\">",
                esc(img)
            ),
            None => "-".to_string(),
        };
        let nm = r.name.clone().unwrap_or_default();
        let rk = r.rank.clone().unwrap_or_default();
        let cm = r.comment.clone().unwrap_or_default();
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td>\
               <details><summary class=\"btn btn-outline\" style=\"display:inline-block;margin-bottom:4px\">Edit</summary>\
                 <form method=\"post\" action=\"/admin/testimonials/{}/update\" enctype=\"multipart/form-data\" style=\"margin-top:8px;min-width:260px\">\
                   <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                   <div class=\"field\"><label>Name *</label><input name=\"name\" value=\"{}\" required></div>\
                   <div class=\"field\"><label>Rank</label><input name=\"rank\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Order</label><input type=\"number\" name=\"serial_number\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Comment *</label><textarea name=\"comment\" rows=\"2\" required>{}</textarea></div>\
                   <div class=\"field\"><label>Replace Photo</label><input type=\"file\" name=\"image\" accept=\"image/png,image/jpeg,image/webp\"></div>\
                   <button class=\"btn\" type=\"submit\">Save</button>\
                 </form>\
               </details> {}\
             </td></tr>",
            r.id,
            img_cell,
            esc(&nm),
            esc(&rk),
            r.serial_number,
            r.id,
            esc(&csrf),
            esc(&nm),
            esc(&rk),
            r.serial_number,
            esc(&cm),
            delete_btn(&format!("/admin/testimonials/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"6\">No testimonials found.</td></tr>");
    }
    let body = format!(
        r#"<div class="card"><h3>Add Testimonial</h3>
<form method="post" action="/admin/testimonials/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Name *</label><input name="name" required></div>
  <div class="field"><label>Rank / Role</label><input name="rank" placeholder="Product Designer"></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
  <div class="field"><label>Photo (JPG/PNG/WebP)</label><input type="file" name="image" accept="image/png,image/jpeg,image/webp"></div>
</div>
<div class="field"><label>Comment *</label><textarea name="comment" rows="3" required></textarea></div>
<button class="btn" type="submit">Add Testimonial</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Photo</th><th>Name</th><th>Rank</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("testimonials", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Testimonials",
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

pub async fn testimonials_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let input = match request.validate::<TestimonialFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid testimonial submission.");
            return Ok(Redirect::to("/admin/testimonials").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim();
    let rank = input.rank.as_deref().unwrap_or("").trim();
    let comment = input.comment.as_deref().unwrap_or("").trim();
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    if name.is_empty() || comment.is_empty() {
        session.flash("error", "Name and comment are required.");
        return Ok(Redirect::to("/admin/testimonials").into_response());
    }
    let image_name = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/front/img/testimonials",
                "testi",
                true,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(n) => Some(n),
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/testimonials").into_response());
                }
            }
        } else {
            None
        }
    } else {
        None
    };
    db::query!(
        "INSERT INTO testimonials (language_id, image, comment, name, rank, serial_number, created_at, updated_at) \
         VALUES ({lid}, {image_name}, {comment}, {name}, {rank}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Testimonial added.");
    Ok(Redirect::to("/admin/testimonials").into_response())
}

pub async fn testimonials_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    let existing = db::query!("SELECT image FROM testimonials WHERE id = {id} LIMIT 1")
        .select_one_as::<ImageOnlyRow>()
        .await?;
    let Some(existing) = existing else {
        session.flash("error", "Testimonial not found.");
        return Ok(Redirect::to("/admin/testimonials").into_response());
    };
    let input = match request.validate::<TestimonialFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid testimonial submission.");
            return Ok(Redirect::to("/admin/testimonials").into_response());
        }
    };
    let name = input.name.as_deref().unwrap_or("").trim();
    let rank = input.rank.as_deref().unwrap_or("").trim();
    let comment = input.comment.as_deref().unwrap_or("").trim();
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    if name.is_empty() || comment.is_empty() {
        session.flash("error", "Name and comment are required.");
        return Ok(Redirect::to("/admin/testimonials").into_response());
    }
    let new_image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/front/img/testimonials",
                "testi",
                true,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(n) => {
                    if let Some(old) = existing.image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img/testimonials", old).await;
                    }
                    Some(n)
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/testimonials").into_response());
                }
            }
        } else {
            existing.image
        }
    } else {
        existing.image
    };
    db::query!(
        "UPDATE testimonials SET image = {new_image}, comment = {comment}, name = {name}, rank = {rank}, serial_number = {serial}, updated_at = NOW() WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "Testimonial updated.");
    Ok(Redirect::to("/admin/testimonials").into_response())
}

pub async fn testimonials_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    if let Some(old) = db::query!("SELECT image FROM testimonials WHERE id = {id} LIMIT 1")
        .select_one_as::<ImageOnlyRow>()
        .await?
        .and_then(|r| r.image)
    {
        helpers::delete_stored_upload_if_local("assets/front/img/testimonials", &old).await;
    }
    db::query!("DELETE FROM testimonials WHERE id = {id}")
        .delete()
        .await?;
    session.flash("success", "Testimonial deleted.");
    Ok(Redirect::to("/admin/testimonials").into_response())
}

// ---------- Partners ----------

pub async fn partners_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Home Page").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, image, url, serial_number FROM partners ORDER BY serial_number ASC, id DESC")
        .select_as::<PartnerRow>()
        .await?;
    let mut html = String::new();
    for r in &rows {
        let img_str = r.image.clone().unwrap_or_default();
        let img_cell = if img_str.trim().is_empty() {
            "-".to_string()
        } else {
            format!(
                "<img src=\"/assets/front/img/partners/{}\" alt=\"\" style=\"height:36px;object-fit:contain\">",
                esc(&img_str)
            )
        };
        let url_str = r.url.clone().unwrap_or_default();
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td>\
               <details><summary class=\"btn btn-outline\" style=\"display:inline-block;margin-bottom:4px\">Edit</summary>\
                 <form method=\"post\" action=\"/admin/partners/{}/update\" enctype=\"multipart/form-data\" style=\"margin-top:8px;min-width:240px\">\
                   <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                   <div class=\"field\"><label>Partner URL *</label><input type=\"url\" name=\"url\" value=\"{}\" required></div>\
                   <div class=\"field\"><label>Order</label><input type=\"number\" name=\"serial_number\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Replace Logo</label><input type=\"file\" name=\"image\" accept=\"image/png,image/jpeg,image/webp\"></div>\
                   <button class=\"btn\" type=\"submit\">Save</button>\
                 </form>\
               </details> {}\
             </td></tr>",
            r.id,
            img_cell,
            esc(&url_str),
            r.serial_number,
            r.id,
            esc(&csrf),
            esc(&url_str),
            r.serial_number,
            delete_btn(&format!("/admin/partners/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"5\">No partners found.</td></tr>");
    }
    let body = format!(
        r#"<div class="card"><h3>Add Partner</h3>
<form method="post" action="/admin/partners/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Partner URL *</label><input type="url" name="url" placeholder="https://partner.example.com" required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
  <div class="field"><label>Partner Logo * (PNG/JPG/WebP)</label><input type="file" name="image" accept="image/png,image/jpeg,image/webp" required></div>
</div><button class="btn" type="submit">Add Partner</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Logo</th><th>URL</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("partners", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Partners",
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

pub async fn partners_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let input = match request.validate::<PartnerFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid partner submission.");
            return Ok(Redirect::to("/admin/partners").into_response());
        }
    };
    let raw_url = input.url.as_deref().unwrap_or("").trim();
    let safe_url = helpers::safe_http_url(raw_url, false);
    if safe_url == "#" {
        session.flash("error", "Valid http(s) partner URL is required.");
        return Ok(Redirect::to("/admin/partners").into_response());
    }
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    let Some(file) = &input.image else {
        session.flash("error", "Partner logo image is required.");
        return Ok(Redirect::to("/admin/partners").into_response());
    };
    let image_name = match helpers::save_validated_image_upload(
        file,
        "assets/front/img/partners",
        "part",
        true,
        5 * 1024 * 1024,
    )
    .await
    {
        Ok(n) => n,
        Err(msg) => {
            session.flash("error", msg);
            return Ok(Redirect::to("/admin/partners").into_response());
        }
    };
    db::query!(
        "INSERT INTO partners (language_id, image, url, serial_number, created_at, updated_at) \
         VALUES ({lid}, {image_name}, {safe_url}, {serial}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Partner added.");
    Ok(Redirect::to("/admin/partners").into_response())
}

pub async fn partners_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    let existing = db::query!("SELECT image FROM partners WHERE id = {id} LIMIT 1")
        .select_one_as::<ImageOnlyRow>()
        .await?;
    let Some(existing) = existing else {
        session.flash("error", "Partner not found.");
        return Ok(Redirect::to("/admin/partners").into_response());
    };
    let input = match request.validate::<PartnerFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid partner submission.");
            return Ok(Redirect::to("/admin/partners").into_response());
        }
    };
    let raw_url = input.url.as_deref().unwrap_or("").trim();
    let safe_url = helpers::safe_http_url(raw_url, false);
    if safe_url == "#" {
        session.flash("error", "Valid http(s) partner URL is required.");
        return Ok(Redirect::to("/admin/partners").into_response());
    }
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    let new_image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/front/img/partners",
                "part",
                true,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(n) => {
                    if let Some(old) = existing.image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img/partners", old).await;
                    }
                    n
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/partners").into_response());
                }
            }
        } else {
            existing.image.unwrap_or_default()
        }
    } else {
        existing.image.unwrap_or_default()
    };
    db::query!(
        "UPDATE partners SET image = {new_image}, url = {safe_url}, serial_number = {serial}, updated_at = NOW() WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "Partner updated.");
    Ok(Redirect::to("/admin/partners").into_response())
}

pub async fn partners_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    if let Some(old) = db::query!("SELECT image FROM partners WHERE id = {id} LIMIT 1")
        .select_one_as::<ImageOnlyRow>()
        .await?
        .and_then(|r| r.image)
    {
        helpers::delete_stored_upload_if_local("assets/front/img/partners", &old).await;
    }
    db::query!("DELETE FROM partners WHERE id = {id}")
        .delete()
        .await?;
    session.flash("success", "Partner deleted.");
    Ok(Redirect::to("/admin/partners").into_response())
}

// ---------- Work Processes ----------

pub async fn processes_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Home Page").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, title, image, serial_number FROM processes ORDER BY serial_number ASC, id DESC")
        .select_as::<ProcessRow>()
        .await?;
    let mut html = String::new();
    for r in &rows {
        let img_str = r.image.clone().unwrap_or_default();
        let img_cell = if img_str.trim().is_empty() {
            "-".to_string()
        } else {
            format!(
                "<img src=\"/assets/front/img/process/{}\" alt=\"\" style=\"height:36px;object-fit:contain\"> <code>{}</code>",
                esc(&img_str),
                esc(&img_str)
            )
        };
        let ttl = r.title.clone().unwrap_or_default();
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td>\
               <details><summary class=\"btn btn-outline\" style=\"display:inline-block;margin-bottom:4px\">Edit</summary>\
                 <form method=\"post\" action=\"/admin/processes/{}/update\" enctype=\"multipart/form-data\" style=\"margin-top:8px;min-width:240px\">\
                   <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                   <div class=\"field\"><label>Title *</label><input name=\"title\" value=\"{}\" required></div>\
                   <div class=\"field\"><label>Order</label><input type=\"number\" name=\"serial_number\" value=\"{}\"></div>\
                   <div class=\"field\"><label>Replace Image</label><input type=\"file\" name=\"image\" accept=\"image/png,image/jpeg,image/webp\"></div>\
                   <button class=\"btn\" type=\"submit\">Save</button>\
                 </form>\
               </details> {}\
             </td></tr>",
            r.id,
            esc(&ttl),
            img_cell,
            r.serial_number,
            r.id,
            esc(&csrf),
            esc(&ttl),
            r.serial_number,
            delete_btn(&format!("/admin/processes/{}/delete", r.id), &csrf),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"5\">No processes found.</td></tr>");
    }
    let body = format!(
        r#"<div class="card"><h3>Add Process Step</h3>
<form method="post" action="/admin/processes/store" enctype="multipart/form-data"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Title *</label><input name="title" required></div>
  <div class="field"><label>Step Image (PNG/JPG/WebP)</label><input type="file" name="image" accept="image/png,image/jpeg,image/webp"></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Step</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Title</th><th>Image</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("processes", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Work Processes",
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

pub async fn processes_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let input = match request.validate::<ProcessFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid process submission.");
            return Ok(Redirect::to("/admin/processes").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim();
    if title.is_empty() {
        session.flash("error", "Title is required.");
        return Ok(Redirect::to("/admin/processes").into_response());
    }
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    let image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/front/img/process",
                "proc",
                true,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(n) => n,
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/processes").into_response());
                }
            }
        } else {
            input.image_text.as_deref().unwrap_or("").trim().chars().take(40).collect()
        }
    } else {
        input.image_text.as_deref().unwrap_or("").trim().chars().take(40).collect()
    };
    db::query!(
        "INSERT INTO processes (language_id, image, title, serial_number) VALUES ({lid}, {image}, {title}, {serial})"
    )
    .insert()
    .await?;
    session.flash("success", "Process step added.");
    Ok(Redirect::to("/admin/processes").into_response())
}

pub async fn processes_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    let existing = db::query!("SELECT image FROM processes WHERE id = {id} LIMIT 1")
        .select_one_as::<ImageOnlyRow>()
        .await?;
    let Some(existing) = existing else {
        session.flash("error", "Process step not found.");
        return Ok(Redirect::to("/admin/processes").into_response());
    };
    let input = match request.validate::<ProcessFormInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid process submission.");
            return Ok(Redirect::to("/admin/processes").into_response());
        }
    };
    let title = input.title.as_deref().unwrap_or("").trim();
    if title.is_empty() {
        session.flash("error", "Title is required.");
        return Ok(Redirect::to("/admin/processes").into_response());
    }
    let serial: i64 = input
        .serial_number
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1);
    let image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/front/img/process",
                "proc",
                true,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(n) => {
                    if let Some(old) = existing.image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/front/img/process", old).await;
                    }
                    n
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/processes").into_response());
                }
            }
        } else {
            existing.image.unwrap_or_default()
        }
    } else {
        existing.image.unwrap_or_default()
    };
    db::query!("UPDATE processes SET image = {image}, title = {title}, serial_number = {serial} WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "Process step updated.");
    Ok(Redirect::to("/admin/processes").into_response())
}

pub async fn processes_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Home Page").await {
        return Ok(r);
    }
    if let Some(old) = db::query!("SELECT image FROM processes WHERE id = {id} LIMIT 1")
        .select_one_as::<ImageOnlyRow>()
        .await?
        .and_then(|r| r.image)
    {
        helpers::delete_stored_upload_if_local("assets/front/img/process", &old).await;
    }
    db::query!("DELETE FROM processes WHERE id = {id}")
        .delete()
        .await?;
    session.flash("success", "Process step deleted.");
    Ok(Redirect::to("/admin/processes").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_keywords_map_handles_valid_and_empty_json() {
        let m = parse_keywords_map(Some(r#"{"Home":"خانه","Count":5}"#));
        assert_eq!(m.get("Home").map(String::as_str), Some("خانه"));
        assert_eq!(m.get("Count").map(String::as_str), Some("5"));
        assert!(parse_keywords_map(None).is_empty());
        assert!(parse_keywords_map(Some("bad")).is_empty());
    }
}
