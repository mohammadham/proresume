//! Additional SaaS modules (SSR, zero Node/React dependency):
//! - User Contact Messages inbox: `GET /user/messages`, `POST /user/messages/{id}/delete`
//! - Admin Email Templates editor: `GET /admin/mail-templates`, `POST /admin/mail-templates/{id}/update`
//! - Admin Offline Gateways list/toggle: `GET /admin/offline-gateways`, `POST /admin/offline-gateways/{id}/toggle`
//! - Admin Useful Links CRUD: `GET /admin/ulinks`, `POST /admin/ulinks/store`, `POST /admin/ulinks/{id}/delete`
//! - Tenant Microsite subpages: `GET /{username}/services`, `GET /{username}/portfolios`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::http::handlers::microsite::{
    format_rich_text_paragraphs, is_reserved_slug, public_asset_exists, render_subnav,
    render_subpage_doc, resolve_absolute_user_image, strip_html_tags,
};
use crate::support::jalali::contains_persian;
use crate::support::ssr::{
    admin_nav_filtered, esc, html_response, panel_brand, render_panel, user_nav, PanelPage,
};
use crate::support::{helpers, permissions, rbac};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ContactMsgRow {
    id: i64,
    fullname: Option<String>,
    email: Option<String>,
    subject: Option<String>,
    message: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct MailTplRow {
    id: i64,
    email_type: Option<String>,
    email_subject: Option<String>,
    email_body: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct OfflineGwRow {
    id: i64,
    name: Option<String>,
    status: i64,
    is_receipt: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UlinkRow {
    id: i64,
    name: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ServiceItem {
    id: i64,
    name: Option<String>,
    slug: Option<String>,
    image: Option<String>,
    content: Option<String>,
    meta_keywords: Option<String>,
    meta_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PortfolioItem {
    id: i64,
    title: Option<String>,
    slug: Option<String>,
    image: Option<String>,
    content: Option<String>,
    meta_keywords: Option<String>,
    meta_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PortfolioSliderRow {
    image: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TenantPhotoRow {
    photo: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct MicrositeSettingsRow {
    base_color: Option<String>,
    appointment_enabled: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UserDefaultLangRow {
    id: i64,
    rtl: i64,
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

async fn admin_username(aid: i64) -> String {
    db::query!("SELECT username FROM admins WHERE id = {aid} LIMIT 1")
        .scalar::<String>()
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "Admin".to_string())
}

async fn default_lang_id() -> i64 {
    db::query!("SELECT id FROM languages WHERE is_default = 1 LIMIT 1")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
}

// ---------- User Contact Messages Inbox ----------

pub async fn user_messages_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, fullname, email, subject, CAST(message AS CHAR) AS message \
         FROM user_contact_messages WHERE user_id = {uid} ORDER BY id DESC LIMIT 100"
    )
    .select_as::<ContactMsgRow>()
    .await
    .unwrap_or_default();

    let del_lbl = if rtl { "حذف" } else { "Delete" };
    let mut html = String::new();
    for m in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/user/messages/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">{}</button></form></td></tr>",
            esc(&m.fullname.clone().unwrap_or_default()),
            esc(&m.email.clone().unwrap_or_default()),
            esc(&m.subject.clone().unwrap_or_default()),
            esc(&m.message.clone().unwrap_or_default()),
            m.id,
            esc(&csrf),
            esc(del_lbl),
        ));
    }
    if html.is_empty() {
        let empty = if rtl { "صندوق پیام‌ها خالی است." } else { "Inbox is empty." };
        html.push_str(&format!("<tr><td colspan=\"5\">{empty}</td></tr>"));
    }
    let (th_from, th_email, th_subj, th_msg, th_act) = if rtl {
        ("فرستنده", "ایمیل", "موضوع", "متن پیام", "عملیات")
    } else {
        ("From", "Email", "Subject", "Message", "Action")
    };
    let body = format!(
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>{th_from}</th><th>{th_email}</th><th>{th_subj}</th><th>{th_msg}</th><th>{th_act}</th></tr></thead><tbody>{html}</tbody></table></div></div>"
    );
    let nav = user_nav("messages", rtl);
    let uname = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    );
    Ok(render_panel(&PanelPage {
        title: if rtl { "پیام‌های دریافتی" } else { "Messages" },
        brand: &brand,
        user_name: uname.trim(),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn user_messages_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let deleted = db::query!("DELETE FROM user_contact_messages WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await
        .unwrap_or(0);
    if deleted > 0 {
        session.flash("success", "Message deleted.");
    } else {
        session.flash("error", "Message not found.");
    }
    Ok(Redirect::to("/user/messages").into_response())
}

// ---------- Admin Email Templates ----------

pub async fn admin_mail_templates(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let aid = match rbac::require_admin_perm(&session, "Settings").await {
        Ok(id) => id,
        Err(r) => return Ok(r),
    };
    let perms = rbac::admin_permissions_set(aid).await;
    let admin_name = admin_username(aid).await;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, email_type, email_subject, CAST(email_body AS CHAR) AS email_body FROM email_templates ORDER BY id ASC"
    )
    .select_as::<MailTplRow>()
    .await?;
    let mut cards = String::new();
    for t in &rows {
        cards.push_str(&format!(
            r#"<div class="card"><h3>{etype}</h3>
<form method="post" action="/admin/mail-templates/{id}/update"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Subject</label><input name="email_subject" value="{subj}" required></div>
  <div class="field"><label>Body (HTML)</label><textarea name="email_body" rows="4" required>{body}</textarea></div>
  <button class="btn" type="submit">Save Template</button>
</form></div>"#,
            etype = esc(&t.email_type.clone().unwrap_or_default()),
            id = t.id,
            csrf = esc(&csrf),
            subj = esc(&t.email_subject.clone().unwrap_or_default()),
            body = esc(&t.email_body.clone().unwrap_or_default()),
        ));
    }
    let nav = admin_nav_filtered("mail", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: if rtl { "قالب‌های ایمیل" } else { "Email Templates" },
        brand: &brand,
        user_name: &admin_name,
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &cards,
    }))
}

pub async fn admin_mail_templates_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Settings").await {
        return Ok(r);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let subj = f.get("email_subject").map(|s| s.trim()).unwrap_or("");
    let body = f.get("email_body").map(|s| s.trim()).unwrap_or("");
    if subj.is_empty() || body.is_empty() {
        session.flash("error", "Subject and body are required.");
        return Ok(Redirect::to("/admin/mail-templates").into_response());
    }
    db::query!("UPDATE email_templates SET email_subject = {subj}, email_body = {body} WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "Email template updated.");
    Ok(Redirect::to("/admin/mail-templates").into_response())
}

// ---------- Admin Offline Gateways ----------

pub async fn admin_offline_gateways(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let aid = match rbac::require_admin_perm(&session, "Payment Gateways").await {
        Ok(id) => id,
        Err(r) => return Ok(r),
    };
    let perms = rbac::admin_permissions_set(aid).await;
    let admin_name = admin_username(aid).await;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, status, is_receipt FROM offline_gateways ORDER BY id ASC")
        .select_as::<OfflineGwRow>()
        .await?;
    let mut html = String::new();
    for g in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/offline-gateways/{}/toggle\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Toggle</button></form></td></tr>",
            g.id,
            esc(&g.name.clone().unwrap_or_default()),
            if g.is_receipt == 1 { "Required" } else { "Optional" },
            if g.status == 1 { "<span class=\"badge badge-ok\">Enabled</span>" } else { "<span class=\"badge badge-warn\">Disabled</span>" },
            g.id,
            esc(&csrf),
        ));
    }
    let body = format!(
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>#</th><th>Name</th><th>Receipt</th><th>Status</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div></div>",
        html
    );
    let nav = admin_nav_filtered("offline", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: if rtl { "پرداخت آفلاین" } else { "Offline Gateways" },
        brand: &brand,
        user_name: &admin_name,
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn admin_offline_gateways_toggle(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Payment Gateways").await {
        return Ok(r);
    }
    db::query!("UPDATE offline_gateways SET status = IF(status = 1, 0, 1) WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "Offline gateway status toggled.");
    Ok(Redirect::to("/admin/offline-gateways").into_response())
}

// ---------- Admin Useful Links ----------

pub async fn admin_ulinks_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let aid = match rbac::require_admin_perm(&session, "Footer").await {
        Ok(id) => id,
        Err(r) => return Ok(r),
    };
    let perms = rbac::admin_permissions_set(aid).await;
    let admin_name = admin_username(aid).await;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, name, url FROM ulinks ORDER BY id DESC LIMIT 100")
        .select_as::<UlinkRow>()
        .await?;
    let mut html = String::new();
    for u in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/ulinks/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            u.id,
            esc(&u.name.clone().unwrap_or_default()),
            esc(&u.url.clone().unwrap_or_default()),
            u.id,
            esc(&csrf),
        ));
    }
    let body = format!(
        r#"<div class="card"><h3>Add Useful Link</h3>
<form method="post" action="/admin/ulinks/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Label *</label><input name="name" required></div>
  <div class="field"><label>URL *</label><input type="url" name="url" required></div>
</div><button class="btn" type="submit">Add Link</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Label</th><th>URL</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("ulinks", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: if rtl { "لینک‌های مفید" } else { "Useful Links" },
        brand: &brand,
        user_name: &admin_name,
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

pub async fn admin_ulinks_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Footer").await {
        return Ok(r);
    }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let raw_url = f.get("url").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() || raw_url.is_empty() {
        session.flash("error", "Name and URL are required.");
        return Ok(Redirect::to("/admin/ulinks").into_response());
    }
    let url = helpers::safe_http_url(raw_url, false);
    if url == "#" {
        session.flash("error", "Please enter a valid http(s) or relative URL.");
        return Ok(Redirect::to("/admin/ulinks").into_response());
    }
    db::query!("INSERT INTO ulinks (language_id, name, url) VALUES ({lid}, {name}, {url})")
        .insert()
        .await?;
    session.flash("success", "Useful link added.");
    Ok(Redirect::to("/admin/ulinks").into_response())
}

pub async fn admin_ulinks_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Footer").await {
        return Ok(r);
    }
    db::query!("DELETE FROM ulinks WHERE id = {id}").delete().await?;
    session.flash("success", "Useful link deleted.");
    Ok(Redirect::to("/admin/ulinks").into_response())
}

// ---------- Tenant Microsite Services & Portfolios ----------

async fn tenant_id_by_username(username: &str) -> laravel::Result<Option<i64>> {
    if is_reserved_slug(username) {
        return Ok(None);
    }
    let uid_opt = db::query!("SELECT id FROM users WHERE username = {username} AND status = 1 AND online_status = 1 LIMIT 1")
        .scalar::<i64>()
        .await?;
    let Some(uid) = uid_opt else {
        return Ok(None);
    };
    if permissions::active_membership_id(uid).await.is_none() {
        return Ok(None);
    }
    Ok(Some(uid))
}

async fn tenant_default_lang(uid: i64) -> Option<(i64, bool)> {
    db::query!(
        "SELECT id, COALESCE(rtl, 0) AS rtl FROM user_languages WHERE user_id = {uid} ORDER BY is_default DESC, id ASC LIMIT 1"
    )
    .select_one_as::<UserDefaultLangRow>()
    .await
    .ok()
    .flatten()
    .map(|r| (r.id, r.rtl == 1))
}

async fn tenant_subpage_meta(uid: i64) -> (String, bool, bool, Option<String>) {
    let bs = db::query!(
        "SELECT base_color, COALESCE(appointment_enabled, 1) AS appointment_enabled \
         FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .select_one_as::<MicrositeSettingsRow>()
    .await
    .ok()
    .flatten();
    let accent = helpers::normalize_hex_color(
        bs.as_ref().and_then(|r| r.base_color.as_deref()).unwrap_or(""),
        "#0f766e",
    );
    let appt_enabled = bs.map(|r| r.appointment_enabled != 0).unwrap_or(true);
    let slot_cnt = db::query!("SELECT COUNT(*) FROM user_time_slots WHERE user_id = {uid}")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    let lang_rtl = tenant_default_lang(uid).await.map(|(_, r)| r).unwrap_or(false);
    let photo = db::query!("SELECT photo FROM users WHERE id = {uid} LIMIT 1")
        .select_one_as::<TenantPhotoRow>()
        .await
        .ok()
        .flatten()
        .and_then(|r| r.photo);
    (accent, appt_enabled && slot_cnt > 0, lang_rtl, photo)
}

pub async fn microsite_services(
    Params(username): Params<String>,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let Some(uid) = tenant_id_by_username(&username).await? else {
        return Err(laravel::abort(404));
    };
    let feats = permissions::package_permissions(uid).await.unwrap_or_default();
    if !permissions::has_feature(&feats, "Service") {
        return Err(laravel::abort(404));
    }
    let (accent, show_appt, lang_rtl, photo) = tenant_subpage_meta(uid).await;
    let default_lang = tenant_default_lang(uid).await;
    let rows = if let Some((lid, _)) = default_lang {
        db::query!(
            "SELECT id, name, slug, image, CAST(content AS CHAR) AS content, \
                    CAST(meta_keywords AS CHAR) AS meta_keywords, CAST(meta_description AS CHAR) AS meta_description \
             FROM user_services WHERE user_id = {uid} AND lang_id = {lid} ORDER BY serial_number ASC, id DESC"
        )
        .select_as::<ServiceItem>()
        .await?
    } else {
        db::query!(
            "SELECT id, name, slug, image, CAST(content AS CHAR) AS content, \
                    CAST(meta_keywords AS CHAR) AS meta_keywords, CAST(meta_description AS CHAR) AS meta_description \
             FROM user_services WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
        )
        .select_as::<ServiceItem>()
        .await?
    };
    let has_fa = rows.iter().any(|s| {
        contains_persian(s.name.as_deref().unwrap_or(""))
            || contains_persian(s.content.as_deref().unwrap_or(""))
    });
    let rtl = lang_rtl || has_fa;
    let mut cards = String::new();
    for s in &rows {
        let name = s.name.as_deref().unwrap_or("");
        let slug = s.slug.as_deref().filter(|v| !v.is_empty()).unwrap_or("service");
        let clean = strip_html_tags(s.content.as_deref().unwrap_or(""));
        let excerpt: String = clean.chars().take(200).collect();
        let img_tag = match s.image.as_deref().map(str::trim).filter(|v| !v.is_empty() && !v.contains("..") && !v.contains('\\')) {
            Some(img) => {
                let rel = format!("assets/front/img/user/services/{}", img);
                if public_asset_exists(&rel) {
                    format!("<img src=\"/{}\" alt=\"{}\">", esc(&rel), esc(name))
                } else {
                    String::new()
                }
            }
            None => String::new(),
        };
        let href = format!("/{}/service/{}/{}", esc(&username), esc(slug), s.id);
        cards.push_str(&format!(
            "<div class=\"card\">{}<h3><a href=\"{}\" style=\"color:inherit;text-decoration:none\">{}</a></h3><p>{}</p><a class=\"btn-link\" href=\"{}\">{}</a></div>",
            img_tag,
            href,
            esc(name),
            esc(&excerpt),
            href,
            if rtl { "جزئیات خدمت" } else { "View Details" },
        ));
    }
    if cards.is_empty() {
        let empty = if rtl { "هنوز خدمتی ثبت نشده است." } else { "No services listed yet." };
        cards.push_str(&format!("<div class=\"card\"><p>{empty}</p></div>"));
    }
    let title = if rtl { "خدمات" } else { "Services" };
    let nav = render_subnav(&username, "services", rtl, &feats, show_appt);
    let base = site.base_url();
    let canonical = format!("{}/{}/services", base, username);
    let og_image = resolve_absolute_user_image(&base, photo.as_deref(), "assets/front/img/user");
    let body = format!("<h1>{}</h1><div class=\"grid\">{}</div>", esc(title), cards);
    Ok(html_response(render_subpage_doc(
        &format!("{} — {}", username, title),
        &accent,
        rtl,
        &canonical,
        og_image.as_deref(),
        None,
        None,
        &nav,
        &body,
    )))
}

/// `GET /{username}/service/{slug}/{id}` — full service detail page (SSR).
pub async fn microsite_service_detail(
    Params((username, _slug, id)): Params<(String, String, i64)>,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let Some(uid) = tenant_id_by_username(&username).await? else {
        return Err(laravel::abort(404));
    };
    let feats = permissions::package_permissions(uid).await.unwrap_or_default();
    if !permissions::has_feature(&feats, "Service") {
        return Err(laravel::abort(404));
    }
    let row = db::query!(
        "SELECT id, name, slug, image, CAST(content AS CHAR) AS content, \
                CAST(meta_keywords AS CHAR) AS meta_keywords, CAST(meta_description AS CHAR) AS meta_description \
         FROM user_services WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<ServiceItem>()
    .await?;
    let Some(s) = row else {
        return Err(laravel::abort(404));
    };
    let (accent, show_appt, lang_rtl, photo) = tenant_subpage_meta(uid).await;
    let name = s.name.as_deref().unwrap_or("");
    let content = s.content.as_deref().unwrap_or("");
    let rtl = lang_rtl || contains_persian(name) || contains_persian(content);
    let slug = s.slug.as_deref().filter(|v| !v.is_empty()).unwrap_or("service");
    let base = site.base_url();
    let canonical = format!("{}/{}/service/{}/{}", base, username, slug, s.id);
    let og_image = resolve_absolute_user_image(&base, s.image.as_deref(), "assets/front/img/user/services")
        .or_else(|| resolve_absolute_user_image(&base, photo.as_deref(), "assets/front/img/user"));
    let img_tag = match s.image.as_deref().map(str::trim).filter(|v| !v.is_empty() && !v.contains("..") && !v.contains('\\')) {
        Some(img) => {
            let rel = format!("assets/front/img/user/services/{}", img);
            if public_asset_exists(&rel) {
                format!("<img src=\"/{}\" alt=\"{}\">", esc(&rel), esc(name))
            } else {
                String::new()
            }
        }
        None => String::new(),
    };
    let body = format!(
        "<article class=\"card article\"><h1>{}</h1>{}<div>{}</div><p style=\"margin-top:20px\"><a class=\"btn-link\" href=\"/{}/services\">{}</a></p></article>",
        esc(name),
        img_tag,
        format_rich_text_paragraphs(content),
        esc(&username),
        if rtl { "← بازگشت به خدمات" } else { "← Back to Services" },
    );
    let nav = render_subnav(&username, "services", rtl, &feats, show_appt);
    Ok(html_response(render_subpage_doc(
        name,
        &accent,
        rtl,
        &canonical,
        og_image.as_deref(),
        s.meta_description.as_deref(),
        s.meta_keywords.as_deref(),
        &nav,
        &body,
    )))
}

pub async fn microsite_portfolios(
    Params(username): Params<String>,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let Some(uid) = tenant_id_by_username(&username).await? else {
        return Err(laravel::abort(404));
    };
    let feats = permissions::package_permissions(uid).await.unwrap_or_default();
    if !permissions::has_feature(&feats, "Portfolio") {
        return Err(laravel::abort(404));
    }
    let (accent, show_appt, lang_rtl, photo) = tenant_subpage_meta(uid).await;
    let default_lang = tenant_default_lang(uid).await;
    let rows = if let Some((lid, _)) = default_lang {
        db::query!(
            "SELECT id, title, slug, image, CAST(content AS CHAR) AS content, \
                    CAST(meta_keywords AS CHAR) AS meta_keywords, CAST(meta_description AS CHAR) AS meta_description \
             FROM user_portfolios WHERE user_id = {uid} AND language_id = {lid} ORDER BY serial_number ASC, id DESC"
        )
        .select_as::<PortfolioItem>()
        .await?
    } else {
        db::query!(
            "SELECT id, title, slug, image, CAST(content AS CHAR) AS content, \
                    CAST(meta_keywords AS CHAR) AS meta_keywords, CAST(meta_description AS CHAR) AS meta_description \
             FROM user_portfolios WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
        )
        .select_as::<PortfolioItem>()
        .await?
    };
    let has_fa = rows
        .iter()
        .any(|p| contains_persian(p.title.as_deref().unwrap_or("")));
    let rtl = lang_rtl || has_fa;
    let mut cards = String::new();
    for p in &rows {
        let title = p.title.as_deref().unwrap_or("");
        let slug = p.slug.as_deref().filter(|v| !v.is_empty()).unwrap_or("portfolio");
        let tag = match p.image.as_deref().map(str::trim).filter(|v| !v.is_empty() && !v.contains("..") && !v.contains('\\')) {
            Some(img) => {
                let rel = format!("assets/front/img/user/portfolios/{}", img);
                if public_asset_exists(&rel) {
                    format!("<img src=\"/{}\" alt=\"{}\">", esc(&rel), esc(title))
                } else {
                    String::new()
                }
            }
            None => String::new(),
        };
        let href = format!("/{}/portfolio/{}/{}", esc(&username), esc(slug), p.id);
        cards.push_str(&format!(
            "<div class=\"card\">{}<h3><a href=\"{}\" style=\"color:inherit;text-decoration:none\">{}</a></h3><a class=\"btn-link\" href=\"{}\">{}</a></div>",
            tag,
            href,
            esc(title),
            href,
            if rtl { "مشاهده نمونه‌کار" } else { "View Project" },
        ));
    }
    if cards.is_empty() {
        let empty = if rtl { "هنوز نمونه‌کاری ثبت نشده است." } else { "No portfolio items yet." };
        cards.push_str(&format!("<div class=\"card\"><p>{empty}</p></div>"));
    }
    let title = if rtl { "نمونه‌کارها" } else { "Portfolios" };
    let nav = render_subnav(&username, "portfolios", rtl, &feats, show_appt);
    let base = site.base_url();
    let canonical = format!("{}/{}/portfolios", base, username);
    let og_image = resolve_absolute_user_image(&base, photo.as_deref(), "assets/front/img/user");
    let body = format!("<h1>{}</h1><div class=\"grid\">{}</div>", esc(title), cards);
    Ok(html_response(render_subpage_doc(
        &format!("{} — {}", username, title),
        &accent,
        rtl,
        &canonical,
        og_image.as_deref(),
        None,
        None,
        &nav,
        &body,
    )))
}

/// `GET /{username}/portfolio/{slug}/{id}` — full portfolio project detail page (SSR).
pub async fn microsite_portfolio_detail(
    Params((username, _slug, id)): Params<(String, String, i64)>,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let Some(uid) = tenant_id_by_username(&username).await? else {
        return Err(laravel::abort(404));
    };
    let feats = permissions::package_permissions(uid).await.unwrap_or_default();
    if !permissions::has_feature(&feats, "Portfolio") {
        return Err(laravel::abort(404));
    }
    let row = db::query!(
        "SELECT id, title, slug, image, CAST(content AS CHAR) AS content, \
                CAST(meta_keywords AS CHAR) AS meta_keywords, CAST(meta_description AS CHAR) AS meta_description \
         FROM user_portfolios WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<PortfolioItem>()
    .await?;
    let Some(p) = row else {
        return Err(laravel::abort(404));
    };
    let slider = db::query!(
        "SELECT image FROM user_portfolio_images WHERE user_portfolio_id = {id} AND user_id = {uid} ORDER BY id ASC LIMIT 20"
    )
    .select_as::<PortfolioSliderRow>()
    .await
    .unwrap_or_default();

    let (accent, show_appt, lang_rtl, photo) = tenant_subpage_meta(uid).await;
    let title = p.title.as_deref().unwrap_or("");
    let content = p.content.as_deref().unwrap_or("");
    let rtl = lang_rtl || contains_persian(title) || contains_persian(content);
    let slug = p.slug.as_deref().filter(|v| !v.is_empty()).unwrap_or("portfolio");
    let base = site.base_url();
    let canonical = format!("{}/{}/portfolio/{}/{}", base, username, slug, p.id);
    let og_image = resolve_absolute_user_image(&base, p.image.as_deref(), "assets/front/img/user/portfolios")
        .or_else(|| resolve_absolute_user_image(&base, photo.as_deref(), "assets/front/img/user"));

    let img_tag = match p.image.as_deref().map(str::trim).filter(|v| !v.is_empty() && !v.contains("..") && !v.contains('\\')) {
        Some(img) => {
            let rel = format!("assets/front/img/user/portfolios/{}", img);
            if public_asset_exists(&rel) {
                format!("<img src=\"/{}\" alt=\"{}\">", esc(&rel), esc(title))
            } else {
                String::new()
            }
        }
        None => String::new(),
    };
    let mut slider_html = String::new();
    for s in slider {
        if let Some(img) = s.image.as_deref().map(str::trim).filter(|v| !v.is_empty() && !v.contains("..") && !v.contains('\\')) {
            let rel = format!("assets/front/img/user/portfolios/{}", img);
            if public_asset_exists(&rel) {
                slider_html.push_str(&format!("<img src=\"/{}\" alt=\"{}\" style=\"max-height:240px\">", esc(&rel), esc(title)));
            }
        }
    }
    let gallery_wrap = if slider_html.is_empty() {
        String::new()
    } else {
        format!("<div class=\"grid\" style=\"margin-top:16px\">{}</div>", slider_html)
    };
    let body = format!(
        "<article class=\"card article\"><h1>{}</h1>{}<div>{}</div>{gallery_wrap}<p style=\"margin-top:20px\"><a class=\"btn-link\" href=\"/{}/portfolios\">{}</a></p></article>",
        esc(title),
        img_tag,
        format_rich_text_paragraphs(content),
        esc(&username),
        if rtl { "← بازگشت به نمونه‌کارها" } else { "← Back to Portfolios" },
    );
    let nav = render_subnav(&username, "portfolios", rtl, &feats, show_appt);
    Ok(html_response(render_subpage_doc(
        title,
        &accent,
        rtl,
        &canonical,
        og_image.as_deref(),
        p.meta_description.as_deref(),
        p.meta_keywords.as_deref(),
        &nav,
        &body,
    )))
}
