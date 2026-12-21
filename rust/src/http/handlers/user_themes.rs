//! User Panel Visual Theme Picker (all 12 profile themes + light/dark)
//! and validated image upload endpoint for user profile photos.

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::ssr::{esc, render_panel, NavItem, PanelPage};
use crate::support::themes::{normalize_theme_id, PROFILE_THEMES};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BrandRow {
    website_title: Option<String>,
    base_color: Option<String>,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, first_name, last_name, username FROM users WHERE id = {uid} LIMIT 1")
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

async fn brand_info() -> (String, String) {
    let b = db::query!("SELECT website_title, base_color FROM basic_settings ORDER BY id ASC LIMIT 1")
        .select_one_as::<BrandRow>()
        .await
        .ok()
        .flatten();
    match b {
        Some(r) => (
            r.website_title.unwrap_or_else(|| "ProResume".to_string()),
            r.base_color.unwrap_or_else(|| "007bff".to_string()),
        ),
        None => ("ProResume".to_string(), "007bff".to_string()),
    }
}

/// `GET /user/themes` — visual picker for all 12 themes + light/dark.
pub async fn themes_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let current = db::query!("SELECT theme FROM user_basic_settings WHERE user_id = {uid} LIMIT 1")
        .scalar::<String>()
        .await?;
    let active_id = normalize_theme_id(current.as_deref());

    let mut cards = String::new();
    for t in PROFILE_THEMES {
        let is_active = t.id == active_id;
        let border = if is_active { "2px solid var(--base)" } else { "1px solid var(--border)" };
        let badge = if is_active {
            "<span class=\"badge badge-ok\">Active</span>"
        } else {
            ""
        };
        cards.push_str(&format!(
            r#"<label class="card" style="cursor:pointer;border:{border};display:flex;flex-direction:column;gap:8px;margin-bottom:0">
  <img src="/assets/front/img/user/themes/{img}" alt="{label}" style="width:100%;height:140px;object-fit:cover;border-radius:8px;background:#e2e8f0">
  <div style="display:flex;align-items:center;justify-content:space-between;gap:8px">
    <span style="display:flex;align-items:center;gap:6px;font-weight:600;font-size:13px">
      <input type="radio" name="theme" value="{id}"{checked}> {label}
    </span>
    {badge}
  </div>
  <small style="color:var(--muted)">Layout: {layout} · {mode}</small>
</label>"#,
            border = border,
            img = esc(t.preview_img),
            label = esc(t.label),
            id = esc(t.id),
            checked = if is_active { " checked" } else { "" },
            badge = badge,
            layout = esc(t.layout_kind),
            mode = if t.is_dark { "Dark" } else { "Light" },
        ));
    }

    let uname = u.username.clone().unwrap_or_default();
    let body = format!(
        r#"<div class="card" style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:12px">
  <div><strong>Active Theme:</strong> {active_id} — Choose from all 12 themes plus Light/Dark Classic.</div>
  <a class="btn btn-outline" href="/{uname}" target="_blank">Preview My Site</a>
</div>
<form method="post" action="/user/themes/update">
  <input type="hidden" name="_token" value="{csrf}">
  <div style="display:grid;grid-template-columns:repeat(auto-fill,minmax(230px,1fr));gap:16px;margin-bottom:20px">
    {cards}
  </div>
  <button class="btn" type="submit">Save Active Theme</button>
</form>"#,
        active_id = esc(active_id),
        uname = esc(&uname),
        csrf = esc(&csrf),
        cards = cards,
    );
    let nav = vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: false },
        NavItem { label: "Themes (12+)", href: "/user/themes", active: true },
        NavItem { label: "Site Settings", href: "/user/basic-settings", active: false },
        NavItem { label: "vCards", href: "/user/vcards", active: false },
        NavItem { label: "CV Builder", href: "/user/cvs", active: false },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ];
    let display = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    Ok(render_panel(&PanelPage {
        title: "Microsite Themes", brand: &brand, user_name: display.trim(), rtl: false,
        base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

/// `POST /user/themes/update` — persists selected theme in `user_basic_settings`.
pub async fn themes_update(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let theme = normalize_theme_id(f.get("theme").map(|s| s.as_str()));
    db::query!("UPDATE user_basic_settings SET theme = {theme}, updated_at = NOW() WHERE user_id = {uid}")
        .update()
        .await?;
    session.flash("success", format!("Theme updated to {}.", theme));
    Ok(Redirect::to("/user/themes").into_response())
}

// ---------------------------------------------------------------------------
// Validated Profile Photo Upload
// ---------------------------------------------------------------------------

#[laravel::input]
#[validate(anyone)]
pub struct PhotoUploadInput {
    pub photo: Option<UploadedFile>,
}

/// `POST /user/profile/photo` — securely stores validated image under `public/assets/front/img/user/`.
pub async fn upload_photo(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let input = match request.validate::<PhotoUploadInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Please upload a valid image (JPG, PNG, GIF, or WebP up to 5MB).");
            return Ok(Redirect::to("/user/profile").into_response());
        }
    };
    let Some(photo) = input.photo else {
        session.flash("error", "No image file selected.");
        return Ok(Redirect::to("/user/profile").into_response());
    };
    let ct = photo.content_type().unwrap_or("");
    if !matches!(ct, "image/jpeg" | "image/png" | "image/gif" | "image/webp")
        || photo.size() > 5 * 1024 * 1024
    {
        session.flash("error", "Only JPG, PNG, GIF, or WebP images up to 5MB are allowed.");
        return Ok(Redirect::to("/user/profile").into_response());
    }
    let ext = photo.extension().unwrap_or("png");
    let filename = format!("{}_{}.{}", uid, laravel::str::random(12), ext);
    let dir = std::path::Path::new("../public/assets/front/img/user");
    let _ = tokio::fs::create_dir_all(dir).await;
    let dest = dir.join(&filename);
    let bytes = match photo.bytes().await {
        Ok(b) => b,
        Err(err) => {
            tracing::warn!(error = %err, "failed reading uploaded photo bytes");
            session.flash("error", "Could not read uploaded image.");
            return Ok(Redirect::to("/user/profile").into_response());
        }
    };
    if let Err(err) = tokio::fs::write(&dest, &bytes).await {
        tracing::warn!(error = %err, "failed saving user photo");
        session.flash("error", "Could not save uploaded image.");
        return Ok(Redirect::to("/user/profile").into_response());
    }
    db::query!("UPDATE users SET photo = {filename}, updated_at = NOW() WHERE id = {uid}")
        .update()
        .await?;
    session.flash("success", "Profile photo uploaded successfully.");
    Ok(Redirect::to("/user/profile").into_response())
}
