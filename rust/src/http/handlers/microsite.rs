//! Tenant microsite SSR renderer (`/{username}`, `/{username}/vcard/{id}`,
//! `/{username}/cv/{id}`), replacing the Blade `user-front` / `vcard` / `cv`
//! views with ultra-fast, SEO-ready server-rendered HTML straight from Rust.

use laravel::db;
use laravel::http::Response;
use laravel::prelude::*;
use serde::Serialize;

use crate::support::ssr::{esc, html_response};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TenantUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    city: Option<String>,
    country: Option<String>,
    photo: Option<String>,
    status: i64,
    online_status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TenantBsRow {
    theme: Option<String>,
    base_color: Option<String>,
    website_title: Option<String>,
    watermark_status: i64,
    watermark_text: Option<String>,
    watermark_url: Option<String>,
    enamad_status: i64,
    enamad_site_id: Option<String>,
    enamad_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SkillRow {
    title: Option<String>,
    percentage: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ServiceRow {
    name: Option<String>,
    content: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PortfolioRow {
    title: Option<String>,
    image: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SocialRow {
    icon: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ExpRow {
    company_name: Option<String>,
    designation: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    is_continue: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardRow {
    id: i64,
    name: Option<String>,
    occupation: Option<String>,
    company: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    address: Option<String>,
    website_url: Option<String>,
    introduction: Option<String>,
    profile_image: Option<String>,
    base_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CvRow {
    id: i64,
    name: Option<String>,
    occupation: Option<String>,
    template: i64,
    base_color: Option<String>,
    cv_name: Option<String>,
    bio: Option<String>,
}

pub fn is_reserved_slug(slug: &str) -> bool {
    matches!(
        slug,
        "admin"
            | "user"
            | "api"
            | "assets"
            | "react"
            | "login"
            | "logout"
            | "forgot"
            | "password"
            | "pricing"
            | "blogs"
            | "blog"
            | "contact"
            | "faqs"
            | "templates"
            | "website-templates"
            | "cv-templates"
            | "vcards"
            | "users"
            | "p"
            | "registration"
            | "register"
            | "success"
            | "membership"
            | "enamad"
            | "push"
            | "subscribe"
            | "coupon"
            | "payment"
            | "changelanguage"
            | "subcheck"
            | "check-payment"
            | "check"
            | "zarinpal"
            | "zibal"
            | "idpay"
            | "nextpay"
            | "payir"
            | "mellat"
    )
}

async fn load_tenant(username: &str) -> laravel::Result<Option<TenantUserRow>> {
    if is_reserved_slug(username) {
        return Ok(None);
    }
    db::query!(
        "SELECT id, first_name, last_name, username, email, phone, city, country, photo, status, online_status \
         FROM users WHERE username = {username} AND status = 1 LIMIT 1"
    )
    .select_one_as::<TenantUserRow>()
    .await
}

fn color_css(raw: Option<&str>) -> String {
    let c = raw.map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("007bff");
    if c.starts_with('#') { esc(c) } else { format!("#{}", esc(c)) }
}

/// `GET /{username}` — public tenant profile / microsite (SSR).
pub async fn profile(Params(username): Params<String>) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    if u.online_status == 0 {
        return Err(laravel::abort(404));
    }
    let uid = u.id;
    let bs = db::query!(
        "SELECT theme, base_color, website_title, \
                COALESCE(watermark_status, 0) AS watermark_status, watermark_text, watermark_url, \
                COALESCE(enamad_status, 0) AS enamad_status, enamad_site_id, enamad_code \
         FROM user_basic_settings WHERE user_id = {uid} LIMIT 1"
    )
    .select_one_as::<TenantBsRow>()
    .await?;
    let skills = db::query!("SELECT title, percentage FROM user_skills WHERE user_id = {uid} ORDER BY serial_number ASC LIMIT 20")
        .select_as::<SkillRow>()
        .await?;
    let services = db::query!("SELECT name, CAST(content AS CHAR) AS content FROM user_services WHERE user_id = {uid} ORDER BY serial_number ASC LIMIT 12")
        .select_as::<ServiceRow>()
        .await?;
    let portfolios = db::query!("SELECT title, image FROM user_portfolios WHERE user_id = {uid} ORDER BY serial_number ASC LIMIT 12")
        .select_as::<PortfolioRow>()
        .await?;
    let exps = db::query!(
        "SELECT company_name, designation, CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, is_continue \
         FROM user_job_experiences WHERE user_id = {uid} ORDER BY serial_number ASC LIMIT 10"
    )
    .select_as::<ExpRow>()
    .await?;
    let socials = db::query!("SELECT icon, url FROM user_socials WHERE user_id = {uid} ORDER BY id ASC")
        .select_as::<SocialRow>()
        .await?;

    let full_name = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    let full_name = full_name.trim();
    let title = bs
        .as_ref()
        .and_then(|b| b.website_title.as_deref())
        .filter(|s| !s.is_empty())
        .unwrap_or(full_name);
    let accent = color_css(bs.as_ref().and_then(|b| b.base_color.as_deref()));

    let mut skill_html = String::new();
    for s in &skills {
        let pct = s.percentage.clamp(0, 100);
        skill_html.push_str(&format!(
            "<div class=\"skill\"><div class=\"skill-top\"><span>{}</span><span>{}%</span></div><div class=\"bar\"><div style=\"width:{}%\"></div></div></div>",
            esc(&s.title.clone().unwrap_or_default()),
            pct,
            pct,
        ));
    }

    let mut srv_html = String::new();
    for s in &services {
        srv_html.push_str(&format!(
            "<div class=\"card\"><h3>{}</h3><p>{}</p></div>",
            esc(&s.name.clone().unwrap_or_default()),
            esc(&s.content.clone().unwrap_or_default()),
        ));
    }

    let mut pf_html = String::new();
    for p in &portfolios {
        let img = p.image.as_deref().unwrap_or("");
        let img_tag = if img.is_empty() {
            String::new()
        } else {
            format!("<img src=\"/assets/front/img/user/portfolios/{}\" alt=\"{}\">", esc(img), esc(&p.title.clone().unwrap_or_default()))
        };
        pf_html.push_str(&format!(
            "<div class=\"card pf\">{}<h3>{}</h3></div>",
            img_tag,
            esc(&p.title.clone().unwrap_or_default()),
        ));
    }

    let mut exp_html = String::new();
    for e in &exps {
        let end = if e.is_continue == 1 {
            "Present".to_string()
        } else {
            e.end_date.clone().unwrap_or_default()
        };
        exp_html.push_str(&format!(
            "<div class=\"card\"><strong>{}</strong> · {}<div class=\"muted\">{} — {}</div></div>",
            esc(&e.designation.clone().unwrap_or_default()),
            esc(&e.company_name.clone().unwrap_or_default()),
            esc(&e.start_date.clone().unwrap_or_default()),
            esc(&end),
        ));
    }

    let mut social_html = String::new();
    for s in &socials {
        social_html.push_str(&format!(
            "<a class=\"soc\" href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>",
            esc(&s.url.clone().unwrap_or_else(|| "#".to_string())),
            esc(&s.icon.clone().unwrap_or_else(|| "Link".to_string())),
        ));
    }

    let photo_html = match u.photo.as_deref().filter(|s| !s.is_empty()) {
        Some(ph) => format!("<img class=\"avatar\" src=\"/assets/front/img/user/{}\" alt=\"{}\">", esc(ph), esc(full_name)),
        None => String::new(),
    };

    let mut badges_html = String::new();
    if let Some(b) = &bs {
        if b.watermark_status == 1 {
            let wm_txt = b.watermark_text.as_deref().filter(|s| !s.is_empty()).unwrap_or("Powered by ProResume");
            let wm_url = b.watermark_url.as_deref().filter(|s| !s.is_empty()).unwrap_or("/");
            badges_html.push_str(&format!(
                "<a class=\"wm-badge\" href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>",
                esc(wm_url),
                esc(wm_txt),
            ));
        }
        if b.enamad_status == 1 {
            let sid = b.enamad_site_id.as_deref().unwrap_or("");
            let code = b.enamad_code.as_deref().unwrap_or("");
            if !sid.is_empty() && !code.is_empty() {
                badges_html.push_str(&format!(
                    "<div style=\"margin-top:12px\"><a referrerpolicy=\"origin\" target=\"_blank\" href=\"https://trustseal.enamad.ir/?id={}&amp;Code={}\"><img referrerpolicy=\"origin\" src=\"https://trustseal.enamad.ir/logo.aspx?id={}&amp;Code={}\" alt=\"Enamad\" style=\"max-height:72px\"></a></div>",
                    esc(sid), esc(code), esc(sid), esc(code),
                ));
            }
        }
    }

    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<style>
:root{{--accent:{accent};--bg:#f8fafc;--card:#fff;--text:#0f172a;--muted:#64748b;--border:#e2e8f0}}
*{{box-sizing:border-box}}body{{margin:0;font-family:system-ui,-apple-system,sans-serif;background:var(--bg);color:var(--text);line-height:1.6}}
.hero{{background:linear-gradient(135deg,var(--accent),#0f172a);color:#fff;padding:56px 20px;text-align:center}}
.avatar{{width:112px;height:112px;border-radius:50%;object-fit:cover;border:4px solid rgba(255,255,255,.35);margin-bottom:14px}}
.wrap{{max-width:1040px;margin:0 auto;padding:32px 20px}}
.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}}
.card{{background:var(--card);border:1px solid var(--border);border-radius:12px;padding:18px}}
.pf img{{width:100%;height:170px;object-fit:cover;border-radius:8px;margin-bottom:10px}}
.skill{{margin-bottom:12px}}.skill-top{{display:flex;justify-content:space-between;font-size:14px;margin-bottom:4px}}
.bar{{height:8px;background:#e2e8f0;border-radius:99px;overflow:hidden}}.bar div{{height:100%;background:var(--accent)}}
.soc{{display:inline-block;color:#fff;background:rgba(255,255,255,.15);padding:6px 12px;border-radius:99px;margin:4px;text-decoration:none;font-size:13px}}
.nav-sub{{margin-top:16px;display:flex;flex-wrap:wrap;justify-content:center;gap:8px}}
.nav-sub a{{color:#fff;border:1px solid rgba(255,255,255,.4);padding:6px 14px;border-radius:99px;text-decoration:none;font-size:13px}}
.wm-badge{{position:fixed;bottom:16px;right:16px;background:var(--accent);color:#fff;padding:8px 14px;border-radius:999px;font-size:12px;font-weight:600;text-decoration:none;box-shadow:0 6px 18px rgba(0,0,0,.18);z-index:50}}
.muted{{color:var(--muted);font-size:13px}}h2{{margin-top:34px;border-bottom:2px solid var(--accent);display:inline-block;padding-bottom:4px}}
footer{{text-align:center;color:var(--muted);padding:30px 20px;font-size:13px}}
</style></head><body>
<header class="hero">
  {photo_html}
  <h1>{name}</h1>
  <p>{loc}</p>
  <div>{social_html}</div>
  <nav class="nav-sub">
    <a href="/{uname}/services">Services</a>
    <a href="/{uname}/portfolios">Portfolio</a>
    <a href="/{uname}/blogs">Blogs</a>
    <a href="/{uname}/contact">Contact</a>
  </nav>
</header>
<main class="wrap">
  {skills_sec}
  {services_sec}
  {exp_sec}
  {pf_sec}
</main>
<footer>Powered by <a href="/">ProResume</a>{badges_html}</footer>
</body></html>"#,
        title = esc(title),
        accent = accent,
        photo_html = photo_html,
        name = esc(full_name),
        uname = esc(&username),
        loc = esc(&format!(
            "{} {}",
            u.city.as_deref().unwrap_or(""),
            u.country.as_deref().unwrap_or("")
        ).trim()),
        social_html = social_html,
        skills_sec = if skill_html.is_empty() { String::new() } else { format!("<h2>Skills</h2><div class=\"card\">{}</div>", skill_html) },
        services_sec = if srv_html.is_empty() { String::new() } else { format!("<h2>Services</h2><div class=\"grid\">{}</div>", srv_html) },
        exp_sec = if exp_html.is_empty() { String::new() } else { format!("<h2>Experience</h2><div class=\"grid\">{}</div>", exp_html) },
        pf_sec = if pf_html.is_empty() { String::new() } else { format!("<h2>Portfolio</h2><div class=\"grid\">{}</div>", pf_html) },
        badges_html = badges_html,
    );
    Ok(html_response(html))
}

/// `GET /{username}/vcard/{id}` — public digital business card (SSR).
pub async fn vcard(Params((username, id)): Params<(String, i64)>) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let card = db::query!(
        "SELECT id, name, occupation, company, email, phone, address, website_url, CAST(introduction AS CHAR) AS introduction, profile_image, base_color \
         FROM user_vcards WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<VcardRow>()
    .await?;
    let Some(c) = card else {
        return Err(laravel::abort(404));
    };
    let accent = color_css(c.base_color.as_deref());
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{name}</title>
<style>
body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#f1f5f9;font-family:system-ui,sans-serif;padding:20px}}
.vcard{{background:#fff;border-radius:18px;max-width:420px;width:100%;overflow:hidden;box-shadow:0 20px 50px rgba(0,0,0,.12)}}
.top{{background:{accent};color:#fff;padding:30px 22px;text-align:center}}
.body{{padding:22px}}.row{{padding:10px 0;border-bottom:1px solid #e2e8f0;font-size:14px}}
</style></head><body><div class="vcard">
<div class="top"><h1>{name}</h1><p>{occ} · {comp}</p></div>
<div class="body">
  <p>{intro}</p>
  <div class="row"><strong>Email:</strong> {email}</div>
  <div class="row"><strong>Phone:</strong> {phone}</div>
  <div class="row"><strong>Address:</strong> {addr}</div>
  <div class="row"><strong>Website:</strong> {web}</div>
</div></div></body></html>"#,
        name = esc(&c.name.clone().unwrap_or_default()),
        accent = accent,
        occ = esc(&c.occupation.clone().unwrap_or_default()),
        comp = esc(&c.company.clone().unwrap_or_default()),
        intro = esc(&c.introduction.clone().unwrap_or_default()),
        email = esc(&c.email.clone().unwrap_or_default()),
        phone = esc(&c.phone.clone().unwrap_or_default()),
        addr = esc(&c.address.clone().unwrap_or_default()),
        web = esc(&c.website_url.clone().unwrap_or_default()),
    );
    Ok(html_response(html))
}

/// `GET /{username}/cv/{id}` — public printable CV / resume (SSR).
pub async fn cv(Params((username, id)): Params<(String, i64)>) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let row = db::query!(
        "SELECT id, name, occupation, template, base_color, cv_name, CAST(bio AS CHAR) AS bio \
         FROM user_cvs WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<CvRow>()
    .await?;
    let Some(cv) = row else {
        return Err(laravel::abort(404));
    };
    let accent = color_css(cv.base_color.as_deref());
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<style>
body{{margin:0;background:#e2e8f0;font-family:system-ui,sans-serif;padding:24px}}
.sheet{{max-width:820px;margin:0 auto;background:#fff;padding:44px;border-top:6px solid {accent};box-shadow:0 10px 30px rgba(0,0,0,.08)}}
h1{{margin:0 0 4px;color:{accent}}}
</style></head><body><article class="sheet">
<h1>{name}</h1><p><strong>{occ}</strong></p><hr><p>{bio}</p>
</article></body></html>"#,
        title = esc(&cv.cv_name.clone().or_else(|| cv.name.clone()).unwrap_or_else(|| "CV".to_string())),
        accent = accent,
        name = esc(&cv.name.clone().unwrap_or_default()),
        occ = esc(&cv.occupation.clone().unwrap_or_default()),
        bio = esc(&cv.bio.clone().unwrap_or_default()),
    );
    Ok(html_response(html))
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TenantBlogRow {
    id: i64,
    title: Option<String>,
    content: Option<String>,
}

/// `GET /{username}/blogs` — tenant blog listing (SSR).
pub async fn blogs(Params(username): Params<String>) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let rows = db::query!(
        "SELECT id, title, CAST(content AS CHAR) AS content FROM user_blogs WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC LIMIT 50"
    )
    .select_as::<TenantBlogRow>()
    .await?;
    let mut cards = String::new();
    for b in &rows {
        let excerpt: String = b.content.clone().unwrap_or_default().chars().take(240).collect();
        cards.push_str(&format!(
            "<article class=\"card\"><h3>{}</h3><p>{}</p></article>",
            esc(&b.title.clone().unwrap_or_default()),
            esc(&excerpt),
        ));
    }
    if cards.is_empty() {
        cards.push_str("<p>No blog posts published yet.</p>");
    }
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{uname} — Blogs</title>
<style>body{{margin:0;font-family:system-ui,sans-serif;background:#f8fafc;color:#0f172a}}.wrap{{max-width:860px;margin:0 auto;padding:32px 20px}}.card{{background:#fff;border:1px solid #e2e8f0;border-radius:12px;padding:18px;margin-bottom:14px}}a{{color:#007bff;text-decoration:none}}</style></head>
<body><main class="wrap"><p><a href="/{uname}">&larr; Back to profile</a></p><h1>Blogs</h1>{cards}</main></body></html>"#,
        uname = esc(&username),
    );
    Ok(html_response(html))
}

/// `GET /{username}/contact` — tenant contact form (SSR).
pub async fn contact_form(
    session: Session,
    Params(username): Params<String>,
) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    let csrf = session.token();
    let flash_ok = session.get::<String>("success").unwrap_or_default();
    let flash_err = session.get::<String>("error").unwrap_or_default();
    let mut alert = String::new();
    if !flash_ok.is_empty() {
        alert.push_str(&format!("<div class=\"ok\">{}</div>", esc(&flash_ok)));
    }
    if !flash_err.is_empty() {
        alert.push_str(&format!("<div class=\"err\">{}</div>", esc(&flash_err)));
    }
    let name = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Contact {name}</title>
<style>body{{margin:0;font-family:system-ui,sans-serif;background:#f8fafc}}.wrap{{max-width:600px;margin:40px auto;padding:28px;background:#fff;border:1px solid #e2e8f0;border-radius:12px}}input,textarea{{width:100%;padding:10px;border:1px solid #cbd5e1;border-radius:8px;margin:6px 0 14px;box-sizing:border-box;font:inherit}}button{{background:#007bff;color:#fff;border:0;padding:11px 22px;border-radius:8px;font-weight:600;cursor:pointer}}.ok{{background:#dcfce7;color:#166534;padding:10px;border-radius:8px;margin-bottom:12px}}.err{{background:#fee2e2;color:#991b1b;padding:10px;border-radius:8px;margin-bottom:12px}}</style></head>
<body><main class="wrap"><p><a href="/{uname}">&larr; Back to profile</a></p><h1>Contact {name}</h1>{alert}
<form method="post" action="/{uname}/contact">
<input type="hidden" name="_token" value="{csrf}">
<label>Your Name *</label><input name="fullname" required>
<label>Email *</label><input type="email" name="email" required>
<label>Subject *</label><input name="subject" required>
<label>Message *</label><textarea name="message" rows="5" required></textarea>
<button type="submit">Send Message</button>
</form></main></body></html>"#,
        name = esc(name.trim()),
        uname = esc(&username),
        csrf = esc(&csrf),
    );
    Ok(html_response(html))
}

/// `POST /{username}/contact` — stores message in `user_contact_messages`.
pub async fn contact_submit(
    session: Session,
    Params(username): Params<String>,
    request: laravel::http::Request,
) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let f = request
        .parse::<std::collections::HashMap<String, String>>()
        .unwrap_or_default();
    let fullname = f.get("fullname").map(|s| s.trim()).unwrap_or("");
    let email = f.get("email").map(|s| s.trim()).unwrap_or("");
    let subject = f.get("subject").map(|s| s.trim()).unwrap_or("");
    let message = f.get("message").map(|s| s.trim()).unwrap_or("");
    if fullname.is_empty() || email.is_empty() || subject.is_empty() || message.is_empty() {
        session.flash("error", "All fields are required.");
        return Ok(laravel::http::Redirect::to(&format!("/{}/contact", username)).into_response());
    }
    db::query!(
        "INSERT INTO user_contact_messages (user_id, fullname, email, subject, message, created_at, updated_at) \
         VALUES ({uid}, {fullname}, {email}, {subject}, {message}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Message sent successfully!");
    Ok(laravel::http::Redirect::to(&format!("/{}/contact", username)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_slugs_never_shadow_system_routes() {
        assert!(is_reserved_slug("admin"));
        assert!(is_reserved_slug("user"));
        assert!(is_reserved_slug("api"));
        assert!(is_reserved_slug("login"));
        assert!(is_reserved_slug("zarinpal"));
        assert!(!is_reserved_slug("john_doe"));
        assert!(!is_reserved_slug("ali-rezaei"));
    }
}
