//! User Panel Visual Theme Picker (20 profile themes across Iranian trending
//! categories + Classic/General) and validated profile photo upload endpoint.

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::http::handlers::user_panel::render_user_panel;
use crate::support::helpers;
use crate::support::ssr::{esc, panel_brand, user_nav, PanelPage};
use crate::support::themes::{
    category_meta, normalize_theme_id, theme_preview_svg, PROFILE_THEMES, THEME_CATEGORIES,
};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, first_name, last_name, username FROM users WHERE id = {uid} AND status = 1 LIMIT 1")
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

/// `GET /user/themes` — categorized visual picker for all 20 profile themes.
pub async fn themes_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let current = db::query!(
        "SELECT theme FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let active_id = normalize_theme_id(current.as_deref());

    let mut filter_tabs = format!(
        "<button type=\"button\" class=\"btn\" data-cat-btn=\"all\" onclick=\"filterThemes('all', this)\">{}</button>",
        if rtl { "همه قالب‌ها" } else { "All Themes" }
    );
    for cat in THEME_CATEGORIES {
        let lbl = if rtl { cat.name_fa } else { cat.name_en };
        filter_tabs.push_str(&format!(
            "<button type=\"button\" class=\"btn btn-outline\" data-cat-btn=\"{slug}\" onclick=\"filterThemes('{slug}', this)\">{lbl}</button>",
            slug = esc(cat.slug),
            lbl = esc(lbl),
        ));
    }

    let mut cards = String::new();
    for t in PROFILE_THEMES {
        let is_active = t.id == active_id;
        let border = if is_active { "2px solid var(--base)" } else { "1px solid var(--border)" };
        let badge = if is_active {
            format!(
                "<span class=\"badge badge-ok\">{}</span>",
                if rtl { "فعال" } else { "Active" }
            )
        } else {
            String::new()
        };
        let cat = category_meta(t.category);
        let cat_label = if rtl { cat.name_fa } else { cat.name_en };
        let title = if rtl { t.name_fa } else { t.label };
        let mode = match (t.is_dark, rtl) {
            (true, true) => "تیره",
            (false, true) => "روشن",
            (true, false) => "Dark",
            (false, false) => "Light",
        };
        let preview_svg = theme_preview_svg(t);
        let preview_lbl = if rtl { "پیش‌نمایش" } else { "Sample" };
        cards.push_str(&format!(
            r#"<label class="card theme-card" data-category="{cat_slug}" style="cursor:pointer;border:{border};display:flex;flex-direction:column;gap:8px;margin-bottom:0">
  {preview_svg}
  <div style="display:flex;align-items:center;justify-content:space-between;gap:8px">
    <span style="display:flex;align-items:center;gap:6px;font-weight:700;font-size:13.5px">
      <input type="radio" name="theme" value="{id}"{checked}> {title}
    </span>
    {badge}
  </div>
  <div style="display:flex;flex-wrap:wrap;gap:6px;align-items:center;justify-content:space-between">
    <span class="badge" style="background:#f1f5f9;color:#334155">{cat_label}</span>
    <span style="font-size:12px;color:var(--muted)">{mode} · <a href="/preview/theme/{id}" target="_blank" style="color:var(--base);text-decoration:none;font-weight:600">{preview_lbl} ↗</a></span>
  </div>
  <small style="color:var(--muted);line-height:1.5">{desc}</small>
</label>"#,
            cat_slug = esc(t.category),
            border = border,
            preview_svg = preview_svg,
            id = esc(t.id),
            checked = if is_active { " checked" } else { "" },
            title = esc(title),
            badge = badge,
            cat_label = esc(cat_label),
            mode = esc(mode),
            preview_lbl = esc(preview_lbl),
            desc = esc(t.description_fa),
        ));
    }

    let uname = u.username.clone().unwrap_or_default();
    let active_lbl = if rtl { "قالب فعال فعلی:" } else { "Active Theme:" };
    let preview_site_lbl = if rtl { "مشاهده سایت من" } else { "Preview My Site" };
    let save_lbl = if rtl { "ذخیره قالب انتخاب‌شده" } else { "Save Active Theme" };
    let hint = if rtl {
        "از میان ۲۰ قالب استاندارد و تخصصی مشاغل ایرانی (پزشکی، زیبایی، مربیان، فنی، فروشگاهی و خدمات) انتخاب کنید."
    } else {
        "Choose from 20 themes including 6 Persian/RTL-ready trending Iranian industry layouts."
    };

    let body = format!(
        r#"<div class="card" style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:12px">
  <div><strong>{active_lbl}</strong> <code>{active_id}</code> — {hint}</div>
  <a class="btn btn-outline" href="/{uname}" target="_blank">{preview_site_lbl}</a>
</div>
<div class="card" style="display:flex;flex-wrap:wrap;gap:8px;align-items:center">
  {filter_tabs}
</div>
<form method="post" action="/user/themes/update">
  <input type="hidden" name="_token" value="{csrf}">
  <div style="display:grid;grid-template-columns:repeat(auto-fill,minmax(245px,1fr));gap:16px;margin-bottom:20px">
    {cards}
  </div>
  <button class="btn" type="submit">{save_lbl}</button>
</form>
<script>
function filterThemes(cat, btn) {{
  document.querySelectorAll('[data-cat-btn]').forEach(function(b) {{
    b.className = b === btn ? 'btn' : 'btn btn-outline';
  }});
  document.querySelectorAll('.theme-card').forEach(function(c) {{
    c.style.display = (cat === 'all' || c.getAttribute('data-category') === cat) ? 'flex' : 'none';
  }});
}}
</script>"#,
        active_lbl = esc(active_lbl),
        active_id = esc(active_id),
        hint = esc(hint),
        uname = esc(&uname),
        preview_site_lbl = esc(preview_site_lbl),
        filter_tabs = filter_tabs,
        csrf = esc(&csrf),
        cards = cards,
        save_lbl = esc(save_lbl),
    );
    let nav = user_nav("themes", rtl);
    let display = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    );
    let page_title = if rtl { "قالب‌های سایت شخصی" } else { "Microsite Themes" };
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: page_title,
            brand: &brand,
            user_name: display.trim(),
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
    let existing = db::query!("SELECT id FROM user_basic_settings WHERE user_id = {uid} LIMIT 1")
        .scalar::<i64>()
        .await?;
    if existing.is_some() {
        db::query!("UPDATE user_basic_settings SET theme = {theme}, updated_at = NOW() WHERE user_id = {uid}")
            .update()
            .await?;
    } else {
        db::query!(
            "INSERT INTO user_basic_settings (user_id, theme, created_at, updated_at) VALUES ({uid}, {theme}, NOW(), NOW())"
        )
        .insert()
        .await?;
    }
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
    let filename = match helpers::save_validated_image_upload(
        &photo,
        "assets/front/img/user",
        "uph",
        false,
        5 * 1024 * 1024,
    )
    .await
    {
        Ok(f) => f,
        Err(msg) => {
            session.flash("error", msg);
            return Ok(Redirect::to("/user/profile").into_response());
        }
    };
    let old_photo = db::query!("SELECT photo FROM users WHERE id = {uid} LIMIT 1")
        .scalar::<String>()
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    db::query!("UPDATE users SET photo = {filename}, updated_at = NOW() WHERE id = {uid}")
        .update()
        .await?;
    if !old_photo.is_empty() && old_photo != filename {
        helpers::delete_stored_upload_if_local("assets/front/img/user", &old_photo).await;
    }
    session.flash("success", "Profile photo uploaded successfully.");
    Ok(Redirect::to("/user/profile").into_response())
}
