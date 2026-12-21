//! Per-microsite editable SEO, GEO (Generative Engine Optimization), and AEO
//! (Answer Engine Optimization) reusing the existing `user_seos` table:
//! - `GET /user/seo`
//! - `POST /user/seo/update`
//! - `GET /{username}/llms.txt`
//!
//! Zero-migration column mapping for GEO/AEO:
//! - `about_meta_description`: AI / GEO summary for `llms.txt` and `Person.description`
//! - `testimonial_meta_description`: AEO FAQ entries (`Question | Answer`, one per line)

use std::collections::HashMap;

use laravel::axum::http::header;
use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::http::handlers::microsite::is_reserved_slug;
use crate::support::ssr::{esc, render_panel, NavItem, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    username: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BrandRow {
    website_title: Option<String>,
    base_color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, db::FromRow)]
pub struct UserSeoRow {
    pub home_meta_keywords: Option<String>,
    pub home_meta_description: Option<String>,
    pub services_meta_keywords: Option<String>,
    pub services_meta_description: Option<String>,
    pub blogs_meta_keywords: Option<String>,
    pub blogs_meta_description: Option<String>,
    pub portfolios_meta_keywords: Option<String>,
    pub portfolios_meta_description: Option<String>,
    pub about_meta_keywords: Option<String>,
    pub about_meta_description: Option<String>,
    pub experience_meta_keywords: Option<String>,
    pub experience_meta_description: Option<String>,
    pub testimonial_meta_keywords: Option<String>,
    pub testimonial_meta_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TenantRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
    city: Option<String>,
    country: Option<String>,
    online_status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SkillNameRow {
    title: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ServiceNameRow {
    name: Option<String>,
}

pub fn parse_faq_lines(raw: &str) -> Vec<(String, String)> {
    raw.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let (q, a) = trimmed.split_once('|')?;
            let q = q.trim();
            let a = a.trim();
            if q.is_empty() || a.is_empty() {
                return None;
            }
            Some((q.to_string(), a.to_string()))
        })
        .collect()
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!(
        "SELECT id, username, first_name, last_name FROM users WHERE id = {uid} LIMIT 1"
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

async fn panel_brand(session: &Session) -> (String, String, bool) {
    let b = db::query!("SELECT website_title, base_color FROM basic_settings ORDER BY id ASC LIMIT 1")
        .select_one_as::<BrandRow>()
        .await
        .ok()
        .flatten();
    let rtl = match session.get::<String>("lang") {
        Some(code) => db::query!("SELECT rtl FROM languages WHERE code = {code} LIMIT 1")
            .scalar::<i64>()
            .await
            .ok()
            .flatten()
            .unwrap_or(0) == 1,
        None => db::query!("SELECT rtl FROM languages WHERE is_default = 1 LIMIT 1")
            .scalar::<i64>()
            .await
            .ok()
            .flatten()
            .unwrap_or(0) == 1,
    };
    match b {
        Some(b) => (
            b.website_title.unwrap_or_else(|| "ProResume".to_string()),
            b.base_color.unwrap_or_else(|| "0f766e".to_string()),
            rtl,
        ),
        None => ("ProResume".to_string(), "0f766e".to_string(), rtl),
    }
}

fn seo_nav() -> Vec<NavItem<'static>> {
    vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: false },
        NavItem { label: "Edit Profile", href: "/user/profile", active: false },
        NavItem { label: "Site Settings", href: "/user/basic-settings", active: false },
        NavItem { label: "Themes (12+)", href: "/user/themes", active: false },
        NavItem { label: "SEO / GEO / AEO", href: "/user/seo", active: true },
        NavItem { label: "Skills", href: "/user/skills", active: false },
        NavItem { label: "Services", href: "/user/services", active: false },
        NavItem { label: "Portfolios", href: "/user/portfolios", active: false },
        NavItem { label: "Blogs", href: "/user/blogs", active: false },
        NavItem { label: "vCards", href: "/user/vcards", active: false },
        NavItem { label: "CV Builder", href: "/user/cvs", active: false },
        NavItem { label: "Watermark & Enamad", href: "/user/watermark-enamad", active: false },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ]
}

pub async fn index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(r) => return Ok(r),
    };
    let uid = user.id;
    let uname = user.username.clone().unwrap_or_default();
    let row = db::query!(
        "SELECT CAST(home_meta_keywords AS CHAR) AS home_meta_keywords, \
                CAST(home_meta_description AS CHAR) AS home_meta_description, \
                CAST(services_meta_keywords AS CHAR) AS services_meta_keywords, \
                CAST(services_meta_description AS CHAR) AS services_meta_description, \
                CAST(blogs_meta_keywords AS CHAR) AS blogs_meta_keywords, \
                CAST(blogs_meta_description AS CHAR) AS blogs_meta_description, \
                CAST(portfolios_meta_keywords AS CHAR) AS portfolios_meta_keywords, \
                CAST(portfolios_meta_description AS CHAR) AS portfolios_meta_description, \
                CAST(about_meta_keywords AS CHAR) AS about_meta_keywords, \
                CAST(about_meta_description AS CHAR) AS about_meta_description, \
                CAST(experience_meta_keywords AS CHAR) AS experience_meta_keywords, \
                CAST(experience_meta_description AS CHAR) AS experience_meta_description, \
                CAST(testimonial_meta_keywords AS CHAR) AS testimonial_meta_keywords, \
                CAST(testimonial_meta_description AS CHAR) AS testimonial_meta_description \
         FROM user_seos WHERE user_id = {uid} ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<UserSeoRow>()
    .await?
    .unwrap_or_default();

    let (brand, accent, rtl) = panel_brand(&session).await;
    let csrf = esc(&session.token());
    let flash_ok = session.get::<String>("success");
    let flash_err = session.get::<String>("error");
    session.forget("success");
    session.forget("error");

    let field_val = |v: &Option<String>| esc(v.as_deref().unwrap_or(""));
    let body = format!(
        r#"<div class="card">
  <h2>SEO / GEO / AEO</h2>
  <p class="muted">Edit search engine meta tags (SEO), AI crawler summary (GEO — served at <a href="/{uname}/llms.txt" target="_blank">/{uname}/llms.txt</a>), and structured Q&amp;A schema (AEO — JSON-LD <code>FAQPage</code>) for your microsite.</p>
  <form method="POST" action="/user/seo/update">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="grid">
      <div class="field"><label>Home Meta Keywords (SEO)</label><input name="home_meta_keywords" value="{hk}"></div>
      <div class="field"><label>Home Meta Description (SEO)</label><textarea name="home_meta_description" rows="2">{hd}</textarea></div>
      <div class="field"><label>Services Meta Keywords</label><input name="services_meta_keywords" value="{sk}"></div>
      <div class="field"><label>Services Meta Description</label><textarea name="services_meta_description" rows="2">{sd}</textarea></div>
      <div class="field"><label>Portfolios Meta Keywords</label><input name="portfolios_meta_keywords" value="{pk}"></div>
      <div class="field"><label>Portfolios Meta Description</label><textarea name="portfolios_meta_description" rows="2">{pd}</textarea></div>
      <div class="field"><label>Blogs Meta Keywords</label><input name="blogs_meta_keywords" value="{bk}"></div>
      <div class="field"><label>Blogs Meta Description</label><textarea name="blogs_meta_description" rows="2">{bd}</textarea></div>
    </div>
    <hr style="margin:20px 0;border:none;border-top:1px solid #e2e8f0">
    <div class="field">
      <label>GEO AI Summary (served in /{uname}/llms.txt &amp; Person.description)</label>
      <textarea name="about_meta_description" rows="3" placeholder="Concise factual summary of who you are, what you offer, and your target audience.">{geo}</textarea>
    </div>
    <div class="field">
      <label>AEO FAQ Entries (one per line: Question | Answer — generates JSON-LD FAQPage)</label>
      <textarea name="testimonial_meta_description" rows="5" placeholder="What services do you offer? | Web development and consulting.&#10;How can I book a call? | Use the contact page.">{aeo}</textarea>
    </div>
    <div style="margin-top:16px">
      <button class="btn" type="submit">Save SEO / GEO / AEO</button>
      <a class="btn btn-outline" href="/{uname}" target="_blank" style="margin-inline-start:8px">Preview Microsite</a>
    </div>
  </form>
</div>"#,
        uname = esc(&uname),
        csrf = csrf,
        hk = field_val(&row.home_meta_keywords),
        hd = field_val(&row.home_meta_description),
        sk = field_val(&row.services_meta_keywords),
        sd = field_val(&row.services_meta_description),
        pk = field_val(&row.portfolios_meta_keywords),
        pd = field_val(&row.portfolios_meta_description),
        bk = field_val(&row.blogs_meta_keywords),
        bd = field_val(&row.blogs_meta_description),
        geo = field_val(&row.about_meta_description),
        aeo = field_val(&row.testimonial_meta_description),
    );

    Ok(render_panel(&PanelPage {
        title: "SEO / GEO / AEO",
        brand: &brand,
        user_name: &uname,
        base_color: &accent,
        rtl,
        csrf: &csrf,
        flash_success: flash_ok.as_deref(),
        flash_error: flash_err.as_deref(),
        nav: &seo_nav(),
        body: &body,
    }))
}

pub async fn update(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(r) => return Ok(r),
    };
    let uid = user.id;
    let form: HashMap<String, String> = request.parse().unwrap_or_default();
    let get = |k: &str| form.get(k).map(|s| s.trim().to_string()).unwrap_or_default();

    let hk = get("home_meta_keywords");
    let hd = get("home_meta_description");
    let sk = get("services_meta_keywords");
    let sd = get("services_meta_description");
    let pk = get("portfolios_meta_keywords");
    let pd = get("portfolios_meta_description");
    let bk = get("blogs_meta_keywords");
    let bd = get("blogs_meta_description");
    let geo = get("about_meta_description");
    let aeo = get("testimonial_meta_description");

    let existing = db::query!("SELECT id FROM user_seos WHERE user_id = {uid} ORDER BY id ASC LIMIT 1")
        .scalar::<i64>()
        .await?;

    if let Some(id) = existing {
        db::query!(
            "UPDATE user_seos SET \
                home_meta_keywords = {hk}, home_meta_description = {hd}, \
                services_meta_keywords = {sk}, services_meta_description = {sd}, \
                portfolios_meta_keywords = {pk}, portfolios_meta_description = {pd}, \
                blogs_meta_keywords = {bk}, blogs_meta_description = {bd}, \
                about_meta_description = {geo}, testimonial_meta_description = {aeo} \
             WHERE id = {id} AND user_id = {uid}"
        )
        .update()
        .await?;
    } else {
        let lang_id = db::query!("SELECT id FROM user_languages WHERE user_id = {uid} ORDER BY is_default DESC, id ASC LIMIT 1")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        db::query!(
            "INSERT INTO user_seos (user_id, language_id, home_meta_keywords, home_meta_description, services_meta_keywords, services_meta_description, portfolios_meta_keywords, portfolios_meta_description, blogs_meta_keywords, blogs_meta_description, about_meta_description, testimonial_meta_description) \
             VALUES ({uid}, {lang_id}, {hk}, {hd}, {sk}, {sd}, {pk}, {pd}, {bk}, {bd}, {geo}, {aeo})"
        )
        .insert()
        .await?;
    }

    session.put("success", "SEO / GEO / AEO settings updated.");
    Ok(Redirect::to(&format!("{}/user/seo", site.base_url())).into_response())
}

/// `GET /{username}/llms.txt` — per-microsite GEO summary for AI crawlers.
pub async fn microsite_llms_txt(
    Params(username): Params<String>,
    site: Section<Site>,
) -> laravel::Result<Response> {
    if is_reserved_slug(&username) {
        return Err(laravel::abort(404));
    }
    let Some(u) = db::query!(
        "SELECT id, first_name, last_name, username, city, country, online_status \
         FROM users WHERE username = {username} AND status = 1 LIMIT 1"
    )
    .select_one_as::<TenantRow>()
    .await?
    else {
        return Err(laravel::abort(404));
    };
    if u.online_status == 0 {
        return Err(laravel::abort(404));
    }
    let uid = u.id;
    let base = site.base_url();
    let full_name = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    );
    let full_name = full_name.trim();
    let seo = db::query!(
        "SELECT CAST(home_meta_keywords AS CHAR) AS home_meta_keywords, \
                CAST(home_meta_description AS CHAR) AS home_meta_description, \
                CAST(services_meta_keywords AS CHAR) AS services_meta_keywords, \
                CAST(services_meta_description AS CHAR) AS services_meta_description, \
                CAST(blogs_meta_keywords AS CHAR) AS blogs_meta_keywords, \
                CAST(blogs_meta_description AS CHAR) AS blogs_meta_description, \
                CAST(portfolios_meta_keywords AS CHAR) AS portfolios_meta_keywords, \
                CAST(portfolios_meta_description AS CHAR) AS portfolios_meta_description, \
                CAST(about_meta_keywords AS CHAR) AS about_meta_keywords, \
                CAST(about_meta_description AS CHAR) AS about_meta_description, \
                CAST(experience_meta_keywords AS CHAR) AS experience_meta_keywords, \
                CAST(experience_meta_description AS CHAR) AS experience_meta_description, \
                CAST(testimonial_meta_keywords AS CHAR) AS testimonial_meta_keywords, \
                CAST(testimonial_meta_description AS CHAR) AS testimonial_meta_description \
         FROM user_seos WHERE user_id = {uid} ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<UserSeoRow>()
    .await?
    .unwrap_or_default();

    let skills = db::query!("SELECT title FROM user_skills WHERE user_id = {uid} ORDER BY serial_number ASC LIMIT 20")
        .select_as::<SkillNameRow>()
        .await
        .unwrap_or_default();
    let services = db::query!("SELECT name FROM user_services WHERE user_id = {uid} ORDER BY serial_number ASC LIMIT 20")
        .select_as::<ServiceNameRow>()
        .await
        .unwrap_or_default();

    let summary = seo
        .about_meta_description
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| seo.home_meta_description.as_deref().filter(|s| !s.trim().is_empty()))
        .unwrap_or("Personal portfolio, services, resume/CV, and contact microsite.");

    let mut out = format!("# {}\n\n> {}\n\n", full_name, summary.trim());
    out.push_str(&format!("- Profile: {}/{}\n", base, username));
    out.push_str(&format!("- Services: {}/{}/services\n", base, username));
    out.push_str(&format!("- Portfolio: {}/{}/portfolios\n", base, username));
    out.push_str(&format!("- Blogs: {}/{}/blogs\n", base, username));
    out.push_str(&format!("- Contact: {}/{}/contact\n\n", base, username));

    if !skills.is_empty() {
        out.push_str("## Skills\n");
        for s in skills {
            if let Some(t) = s.title.filter(|v| !v.trim().is_empty()) {
                out.push_str(&format!("- {}\n", t.trim()));
            }
        }
        out.push('\n');
    }
    if !services.is_empty() {
        out.push_str("## Services\n");
        for s in services {
            if let Some(n) = s.name.filter(|v| !v.trim().is_empty()) {
                out.push_str(&format!("- {}\n", n.trim()));
            }
        }
        out.push('\n');
    }
    let faqs = parse_faq_lines(seo.testimonial_meta_description.as_deref().unwrap_or(""));
    if !faqs.is_empty() {
        out.push_str("## FAQ\n");
        for (q, a) in faqs {
            out.push_str(&format!("### {}\n{}\n\n", q, a));
        }
    }

    Ok((
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        out,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aeo_faq_lines() {
        let raw = "What do you build? | Rust & React apps\n\nInvalid line\nWhere? | Tehran";
        let got = parse_faq_lines(raw);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], ("What do you build?".to_string(), "Rust & React apps".to_string()));
        assert_eq!(got[1], ("Where?".to_string(), "Tehran".to_string()));
    }
}
