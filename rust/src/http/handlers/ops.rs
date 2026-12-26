//! Operational SaaS utilities (SSR):
//! - User QR code & QR Builder: `GET /user/qr-code`, `GET/POST /user/qr-builder`,
//!   `GET /user/qr-builder/{id}/download`, `POST /user/qr-builder/{id}/delete`
//! - Admin Cache Clear: `GET /admin/cache-clear`
//! - Admin Push Notification page: `GET /admin/push-notification`

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use laravel::axum::http::header;
use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::ssr::{
    admin_nav_filtered, esc, panel_brand, render_panel, render_panel_with_impersonation, user_nav,
    PanelPage,
};
use crate::support::{helpers, permissions, rbac};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    username: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct QrRow {
    id: i64,
    name: Option<String>,
    image: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UserQrSettingsRow {
    qr_url: Option<String>,
    qr_color: Option<String>,
    qr_size: i64,
    qr_type: Option<String>,
    qr_text: Option<String>,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!(
        "SELECT id, first_name, last_name, username FROM users WHERE id = {uid} AND status = 1 LIMIT 1"
    )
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

pub fn validate_qr_url(raw: &str) -> Option<String> {
    let safe = helpers::safe_http_url(raw, false);
    if safe == "#" || !(safe.starts_with("http://") || safe.starts_with("https://")) {
        None
    } else {
        Some(safe)
    }
}

async fn render_qr_panel(
    session: &Session,
    site: &Site,
    u: &SessionUserRow,
    active_nav: &str,
) -> laravel::Result<Response> {
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(session).await;
    let csrf = session.token();
    let uname_slug = u.username.clone().unwrap_or_default();
    let default_profile_url = format!("{}/{}", site.base_url(), uname_slug);
    let feature_gate = permissions::require_user_feature(uid, "QR Builder").await;

    let settings = db::query!(
        "SELECT qr_url, qr_color, qr_size, qr_type, qr_text FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .select_one_as::<UserQrSettingsRow>()
    .await?;

    let (cur_url, cur_color, cur_size, cur_type, cur_text) = match settings {
        Some(s) => (
            s.qr_url
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| default_profile_url.clone()),
            helpers::normalize_hex_color(s.qr_color.as_deref().unwrap_or("#111827"), "#111827"),
            s.qr_size.clamp(120, 1024) as u32,
            s.qr_type.unwrap_or_else(|| "default".to_string()),
            s.qr_text.unwrap_or_default(),
        ),
        None => (
            default_profile_url.clone(),
            "#111827".to_string(),
            250u32,
            "default".to_string(),
            String::new(),
        ),
    };

    let preview_svg = helpers::render_qr_svg(&cur_url, &cur_color, 220);

    let rows = db::query!(
        "SELECT id, name, image, url FROM user_qr_codes WHERE user_id = {uid} ORDER BY id DESC"
    )
    .select_as::<QrRow>()
    .await?;

    let mut list_html = String::new();
    for q in &rows {
        let q_url = q
            .url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&default_profile_url);
        let inline_svg = helpers::render_qr_svg(q_url, &cur_color, 84);
        list_html.push_str(&format!(
            "<tr><td>{}</td><td><code>{}</code></td><td><div style=\"display:inline-block;padding:4px;background:#fff;border:1px solid var(--border);border-radius:6px\">{}</div></td>\
             <td><a class=\"btn btn-outline\" href=\"/user/qr-builder/{}/download\">Download SVG</a> \
             <form method=\"post\" action=\"/user/qr-builder/{}/delete\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            esc(&q.name.clone().unwrap_or_default()),
            esc(q_url),
            inline_svg,
            q.id,
            q.id,
            esc(&csrf),
        ));
    }
    if list_html.is_empty() {
        list_html.push_str("<tr><td colspan=\"4\">No saved QR codes yet.</td></tr>");
    }

    let builder_card = match feature_gate {
        Ok(()) => format!(
            r##"<div class="card" style="display:flex;flex-wrap:wrap;gap:20px;align-items:flex-start">
  <div style="flex:1;min-width:280px">
    <h3>QR Code Builder</h3>
    <form method="post" action="/user/qr-builder">
      <input type="hidden" name="_token" value="{csrf}">
      <div class="form-grid">
        <div class="field"><label>Save Name (optional — fills to save a preset)</label><input name="name" placeholder="My Business Card QR"></div>
        <div class="field"><label>Target URL *</label><input type="url" name="qr_url" value="{cur_url}" required></div>
        <div class="field"><label>Foreground Color (Hex)</label><input name="qr_color" value="{cur_color}" placeholder="#111827"></div>
        <div class="field"><label>Size (px, 120-1024)</label><input type="number" min="120" max="1024" name="qr_size" value="{cur_size}"></div>
        <div class="field"><label>Type</label><select name="qr_type"><option value="default"{sel_def}>Default</option><option value="text"{sel_txt}>Text</option></select></div>
        <div class="field"><label>Caption / Text</label><input name="qr_text" value="{cur_text}"></div>
      </div>
      <button class="btn" type="submit">Generate &amp; Save QR</button>
    </form>
  </div>
  <div style="text-align:center;padding:12px;border:1px solid var(--border);border-radius:10px;background:#fff">
    <div style="font-size:12px;color:var(--muted);margin-bottom:8px">Live SVG Preview</div>
    {preview_svg}
  </div>
</div>"##,
            csrf = esc(&csrf),
            cur_url = esc(&cur_url),
            cur_color = esc(&cur_color),
            cur_size = cur_size,
            sel_def = if cur_type != "text" { " selected" } else { "" },
            sel_txt = if cur_type == "text" { " selected" } else { "" },
            cur_text = esc(&cur_text),
            preview_svg = preview_svg,
        ),
        Err(msg) => format!(
            r#"<div class="card"><div class="alert alert-err">{}</div><a class="btn" href="/user/package-extend">Upgrade / Extend Package</a></div>"#,
            esc(&msg)
        ),
    };

    let body = format!(
        r#"{builder_card}
<div class="card"><h3>Saved QR Codes</h3>
<div class="table-wrap"><table><thead><tr><th>Name</th><th>URL</th><th>QR Preview</th><th>Action</th></tr></thead><tbody>{list_html}</tbody></table></div></div>"#
    );
    let nav = user_nav(active_nav, rtl);
    let uname = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    );
    let imp = session.get::<String>("impersonated_username");
    Ok(render_panel_with_impersonation(
        &PanelPage {
            title: "QR Builder",
            brand: &brand,
            user_name: uname.trim(),
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
        imp.as_deref(),
    ))
}

/// `GET /user/qr-code`
pub async fn user_qr_codes(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    render_qr_panel(&session, &site, &u, "qr").await
}

/// `GET /user/qr-builder`
pub async fn user_qr_builder_index(
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    render_qr_panel(&session, &site, &u, "qr-builder").await
}

/// `POST /user/qr-builder`
pub async fn user_qr_builder_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "QR Builder").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/qr-builder").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let raw_url = f.get("qr_url").or_else(|| f.get("url")).map(|s| s.trim()).unwrap_or("");
    let Some(qr_url) = validate_qr_url(raw_url) else {
        session.flash("error", "Please enter a valid http(s) QR target URL.");
        return Ok(Redirect::to("/user/qr-builder").into_response());
    };
    let qr_color_hex = helpers::normalize_hex_color(
        f.get("qr_color").map(|s| s.as_str()).unwrap_or("#111827"),
        "#111827",
    );
    let qr_color_db = qr_color_hex.trim_start_matches('#').to_string();
    let qr_size: i64 = f
        .get("qr_size")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(250)
        .clamp(120, 1024);
    let qr_type = match f.get("qr_type").map(|s| s.trim()) {
        Some("text") => "text",
        _ => "default",
    };
    let qr_text: String = f
        .get("qr_text")
        .map(|s| s.trim())
        .unwrap_or("")
        .chars()
        .take(255)
        .collect();

    let exists = db::query!("SELECT id FROM user_basic_settings WHERE user_id = {uid} LIMIT 1")
        .scalar::<i64>()
        .await?;
    if exists.is_some() {
        db::query!(
            "UPDATE user_basic_settings \
             SET qr_url = {qr_url}, qr_color = {qr_color_db}, qr_size = {qr_size}, qr_type = {qr_type}, qr_text = {qr_text}, updated_at = NOW() \
             WHERE user_id = {uid}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "INSERT INTO user_basic_settings (user_id, qr_url, qr_color, qr_size, qr_type, qr_text, created_at, updated_at) \
             VALUES ({uid}, {qr_url}, {qr_color_db}, {qr_size}, {qr_type}, {qr_text}, NOW(), NOW())"
        )
        .insert()
        .await?;
    }

    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if !name.is_empty() {
        let slug_img = format!("qr_{}.svg", laravel::str::random(12).to_ascii_lowercase());
        db::query!(
            "INSERT INTO user_qr_codes (user_id, name, url, image, created_at, updated_at) \
             VALUES ({uid}, {name}, {qr_url}, {slug_img}, NOW(), NOW())"
        )
        .insert()
        .await?;
    }

    session.flash("success", "QR code generated and saved.");
    Ok(Redirect::to("/user/qr-builder").into_response())
}

/// `GET /user/qr-builder/{id}/download`
pub async fn user_qr_builder_download(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "QR Builder").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/qr-builder").into_response());
    }
    let qr = db::query!(
        "SELECT id, name, image, url FROM user_qr_codes WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<QrRow>()
    .await?;
    let Some(qr) = qr else {
        return Err(laravel::abort(404));
    };
    let settings = db::query!(
        "SELECT qr_url, qr_color, qr_size, qr_type, qr_text FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .select_one_as::<UserQrSettingsRow>()
    .await?;
    let color = settings
        .as_ref()
        .and_then(|s| s.qr_color.as_deref())
        .unwrap_or("#111827");
    let size = settings
        .as_ref()
        .map(|s| s.qr_size.clamp(120, 1024) as u32)
        .unwrap_or(280);
    let url = qr.url.unwrap_or_default();
    let svg = helpers::render_qr_svg(&url, color, size);
    let disposition = format!("attachment; filename=\"qr-{}.svg\"", qr.id);
    Ok((
        [
            (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        svg,
    )
        .into_response())
}

/// `POST /user/qr-builder/{id}/delete`
pub async fn user_qr_builder_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "QR Builder").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/qr-builder").into_response());
    }
    db::query!("DELETE FROM user_qr_codes WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await?;
    session.flash("success", "QR code deleted.");
    Ok(Redirect::to("/user/qr-builder").into_response())
}

async fn purge_stale_files(rel_dir: &str, max_age: Duration) -> usize {
    let dir = helpers::public_upload_dir(rel_dir);
    let Ok(mut entries) = tokio::fs::read_dir(&dir).await else {
        return 0;
    };
    let now = SystemTime::now();
    let mut removed = 0usize;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(meta) = entry.metadata().await else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(modified) = meta.modified() else {
            continue;
        };
        if let Ok(age) = now.duration_since(modified) {
            if age >= max_age && tokio::fs::remove_file(entry.path()).await.is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

/// `GET /admin/cache-clear`
pub async fn admin_cache_clear(
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Settings").await {
        return Ok(r);
    }
    let cleaned = purge_stale_files("assets/front/invoices", Duration::from_secs(3600)).await;
    session.flash(
        "success",
        format!(
            "Application cache cleared ({} stale temporary invoice file(s) removed).",
            cleaned
        ),
    );
    Ok(Redirect::to(&format!("{}/admin/dashboard", site.base_url())).into_response())
}

/// `GET /admin/push-notification`
pub async fn admin_push_page(
    session: Session,
    _site: Section<Site>,
) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Push Notification").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let guests = db::query!("SELECT COUNT(*) FROM guests")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let subs = db::query!("SELECT COUNT(*) FROM push_subscriptions")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let body = format!(
        "<div class=\"grid\">\
           <div class=\"card\"><div class=\"stat-label\">Guests</div><div class=\"stat-val\">{}</div></div>\
           <div class=\"card\"><div class=\"stat-label\">Push Subscriptions</div><div class=\"stat-val\">{}</div></div>\
         </div>\
         <div class=\"card\"><p>Subscription intake (<code>POST /push</code>) is active. Web Push VAPID delivery worker can be attached to this subscriber list.</p></div>",
        guests, subs,
    );
    let nav = admin_nav_filtered("push", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Push Notification",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_qr_url_blocks_unsafe_schemes() {
        assert_eq!(
            validate_qr_url("https://proresume.ir/ali"),
            Some("https://proresume.ir/ali".to_string())
        );
        assert_eq!(validate_qr_url("javascript:alert(1)"), None);
        assert_eq!(validate_qr_url("/relative/only"), None);
        assert_eq!(validate_qr_url(""), None);
    }
}
