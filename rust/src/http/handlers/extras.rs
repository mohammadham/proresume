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
use crate::http::handlers::microsite::is_reserved_slug;
use crate::support::jalali::contains_persian;
use crate::support::ssr::{
    admin_nav, esc, html_response, panel_brand, render_panel, user_nav, PanelPage,
};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    username: Option<String>,
    status: i64,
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
    name: Option<String>,
    content: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PortfolioItem {
    title: Option<String>,
    image: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct MicrositeSettingsRow {
    base_color: Option<String>,
    appointment_enabled: i64,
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

async fn require_admin(session: &Session, site: &Site) -> Result<AdminSessionRow, Response> {
    let Some(aid) = session.get::<i64>("admin_id") else {
        return Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, username, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>()
        .await
        .ok()
        .flatten();
    match row {
        Some(a) if a.status == 1 => Ok(a),
        _ => {
            session.forget("admin_id");
            Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response())
        }
    }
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
    let _ = db::query!("DELETE FROM user_contact_messages WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await;
    session.flash("success", "Message deleted.");
    Ok(Redirect::to("/user/messages").into_response())
}

// ---------- Admin Email Templates ----------

pub async fn admin_mail_templates(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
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
    let nav = admin_nav("mail", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "قالب‌های ایمیل" } else { "Email Templates" },
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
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
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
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

pub async fn admin_offline_gateways(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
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
    let nav = admin_nav("offline", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "پرداخت آفلاین" } else { "Offline Gateways" },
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

pub async fn admin_offline_gateways_toggle(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("UPDATE offline_gateways SET status = IF(status = 1, 0, 1) WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "Offline gateway status toggled.");
    Ok(Redirect::to("/admin/offline-gateways").into_response())
}

// ---------- Admin Useful Links ----------

pub async fn admin_ulinks_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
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
    let nav = admin_nav("ulinks", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "لینک‌های مفید" } else { "Useful Links" },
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

pub async fn admin_ulinks_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let lid = default_lang_id().await;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let url = f.get("url").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() || url.is_empty() {
        session.flash("error", "Name and URL are required.");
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
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM ulinks WHERE id = {id}").delete().await?;
    session.flash("success", "Useful link deleted.");
    Ok(Redirect::to("/admin/ulinks").into_response())
}

// ---------- Tenant Microsite Services & Portfolios ----------

async fn tenant_id_by_username(username: &str) -> laravel::Result<Option<i64>> {
    if is_reserved_slug(username) {
        return Ok(None);
    }
    db::query!("SELECT id FROM users WHERE username = {username} AND status = 1 AND online_status = 1 LIMIT 1")
        .scalar::<i64>()
        .await
}

async fn tenant_subpage_meta(uid: i64) -> (String, bool, bool) {
    let bs = db::query!(
        "SELECT base_color, COALESCE(appointment_enabled, 1) AS appointment_enabled \
         FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .select_one_as::<MicrositeSettingsRow>()
    .await
    .ok()
    .flatten();
    let accent_raw = bs
        .as_ref()
        .and_then(|r| r.base_color.as_deref())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("0f766e");
    let accent = if accent_raw.starts_with('#') {
        esc(accent_raw)
    } else {
        format!("#{}", esc(accent_raw))
    };
    let appt_enabled = bs.map(|r| r.appointment_enabled != 0).unwrap_or(true);
    let slot_cnt = db::query!("SELECT COUNT(*) FROM user_time_slots WHERE user_id = {uid}")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    let lang_rtl = db::query!(
        "SELECT rtl FROM user_languages WHERE user_id = {uid} ORDER BY is_default DESC, id ASC LIMIT 1"
    )
    .scalar::<i64>()
    .await
    .ok()
    .flatten()
    .unwrap_or(0)
        == 1;
    (accent, appt_enabled && slot_cnt > 0, lang_rtl)
}

fn subpage_nav(uname: &str, active: &str, rtl: bool, show_appt: bool) -> String {
    let (home, srv, pf, blg, cnt, apt) = if rtl {
        ("پروفایل", "خدمات", "نمونه‌کارها", "وبلاگ", "تماس", "رزرو نوبت")
    } else {
        ("Profile", "Services", "Portfolio", "Blogs", "Contact", "Book Appointment")
    };
    let u = esc(uname);
    let mut out = format!(
        "<nav class=\"subnav\">\
         <a href=\"/{u}\">{home}</a>\
         <a href=\"/{u}/services\"{sa}>{srv}</a>\
         <a href=\"/{u}/portfolios\"{pa}>{pf}</a>\
         <a href=\"/{u}/blogs\">{blg}</a>\
         <a href=\"/{u}/contact\">{cnt}</a>",
        sa = if active == "services" { " class=\"active\"" } else { "" },
        pa = if active == "portfolios" { " class=\"active\"" } else { "" },
    );
    if show_appt {
        out.push_str(&format!("<a href=\"/{u}/appointment\" class=\"cta\">{apt}</a>"));
    }
    out.push_str("</nav>");
    out
}

pub async fn microsite_services(Params(username): Params<String>) -> laravel::Result<Response> {
    let Some(uid) = tenant_id_by_username(&username).await? else {
        return Err(laravel::abort(404));
    };
    let (accent, show_appt, lang_rtl) = tenant_subpage_meta(uid).await;
    let rows = db::query!(
        "SELECT name, CAST(content AS CHAR) AS content FROM user_services WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<ServiceItem>()
    .await?;
    let has_fa = rows.iter().any(|s| {
        contains_persian(s.name.as_deref().unwrap_or(""))
            || contains_persian(s.content.as_deref().unwrap_or(""))
    });
    let rtl = lang_rtl || has_fa;
    let mut cards = String::new();
    for s in &rows {
        cards.push_str(&format!(
            "<div class=\"card\"><h3>{}</h3><p>{}</p></div>",
            esc(&s.name.clone().unwrap_or_default()),
            esc(&s.content.clone().unwrap_or_default()),
        ));
    }
    if cards.is_empty() {
        let empty = if rtl { "هنوز خدمتی ثبت نشده است." } else { "No services listed yet." };
        cards.push_str(&format!("<div class=\"card\"><p>{empty}</p></div>"));
    }
    let title = if rtl { "خدمات" } else { "Services" };
    let nav = subpage_nav(&username, "services", rtl, show_appt);
    let html = format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{u} — {title}</title>
<link href="https://fonts.googleapis.com/css2?family=Vazirmatn:wght@400;600;700;800&display=swap" rel="stylesheet">
<style>:root{{--accent:{accent}}}*{{box-sizing:border-box}}body{{margin:0;font-family:'Vazirmatn',system-ui,sans-serif;background:#f8fafc;color:#0f172a;line-height:1.7}}.wrap{{max-width:980px;margin:0 auto;padding:28px 20px}}.subnav{{display:flex;flex-wrap:wrap;gap:8px;margin-bottom:22px}}.subnav a{{padding:7px 14px;border-radius:999px;border:1px solid #cbd5e1;background:#fff;color:#0f172a;text-decoration:none;font-size:13px;font-weight:600}}.subnav a.active,.subnav a.cta{{background:var(--accent);color:#fff;border-color:var(--accent)}}.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}}.card{{background:#fff;border:1px solid #e2e8f0;border-radius:14px;padding:18px;box-shadow:0 4px 14px rgba(15,23,42,.04)}}h1{{margin:0 0 18px}}h3{{margin:0 0 8px;color:var(--accent)}}</style></head>
<body><main class="wrap">{nav}<h1>{title}</h1><div class="grid">{cards}</div></main></body></html>"#,
        lang = if rtl { "fa" } else { "en" },
        dir = if rtl { "rtl" } else { "ltr" },
        u = esc(&username),
    );
    Ok(html_response(html))
}

pub async fn microsite_portfolios(Params(username): Params<String>) -> laravel::Result<Response> {
    let Some(uid) = tenant_id_by_username(&username).await? else {
        return Err(laravel::abort(404));
    };
    let (accent, show_appt, lang_rtl) = tenant_subpage_meta(uid).await;
    let rows = db::query!(
        "SELECT title, image FROM user_portfolios WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC"
    )
    .select_as::<PortfolioItem>()
    .await?;
    let has_fa = rows
        .iter()
        .any(|p| contains_persian(p.title.as_deref().unwrap_or("")));
    let rtl = lang_rtl || has_fa;
    let mut cards = String::new();
    for p in &rows {
        let img = p.image.as_deref().unwrap_or("");
        let tag = if img.is_empty() {
            String::new()
        } else {
            format!(
                "<img src=\"/assets/front/img/user/portfolios/{}\" alt=\"{}\">",
                esc(img),
                esc(&p.title.clone().unwrap_or_default())
            )
        };
        cards.push_str(&format!(
            "<div class=\"card\">{}<h3>{}</h3></div>",
            tag,
            esc(&p.title.clone().unwrap_or_default()),
        ));
    }
    if cards.is_empty() {
        let empty = if rtl { "هنوز نمونه‌کاری ثبت نشده است." } else { "No portfolio items yet." };
        cards.push_str(&format!("<div class=\"card\"><p>{empty}</p></div>"));
    }
    let title = if rtl { "نمونه‌کارها" } else { "Portfolios" };
    let nav = subpage_nav(&username, "portfolios", rtl, show_appt);
    let html = format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{u} — {title}</title>
<link href="https://fonts.googleapis.com/css2?family=Vazirmatn:wght@400;600;700;800&display=swap" rel="stylesheet">
<style>:root{{--accent:{accent}}}*{{box-sizing:border-box}}body{{margin:0;font-family:'Vazirmatn',system-ui,sans-serif;background:#f8fafc;color:#0f172a;line-height:1.7}}.wrap{{max-width:980px;margin:0 auto;padding:28px 20px}}.subnav{{display:flex;flex-wrap:wrap;gap:8px;margin-bottom:22px}}.subnav a{{padding:7px 14px;border-radius:999px;border:1px solid #cbd5e1;background:#fff;color:#0f172a;text-decoration:none;font-size:13px;font-weight:600}}.subnav a.active,.subnav a.cta{{background:var(--accent);color:#fff;border-color:var(--accent)}}.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}}.card{{background:#fff;border:1px solid #e2e8f0;border-radius:14px;padding:18px;box-shadow:0 4px 14px rgba(15,23,42,.04)}}.card img{{width:100%;height:175px;object-fit:cover;border-radius:10px;margin-bottom:10px}}h1{{margin:0 0 18px}}h3{{margin:0}}</style></head>
<body><main class="wrap">{nav}<h1>{title}</h1><div class="grid">{cards}</div></main></body></html>"#,
        lang = if rtl { "fa" } else { "en" },
        dir = if rtl { "rtl" } else { "ltr" },
        u = esc(&username),
    );
    Ok(html_response(html))
}
