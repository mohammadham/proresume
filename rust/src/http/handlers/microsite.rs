//! Tenant microsite SSR renderer (`/{username}`, `/{username}/vcard/{id}`,
//! `/{username}/cv/{id}`), replacing the Blade `user-front` / `vcard` / `cv`
//! views with ultra-fast, SEO-ready server-rendered HTML straight from Rust.

use laravel::db;
use laravel::http::Response;
use laravel::prelude::*;
use serde::Serialize;

use crate::support::ssr::{esc, html_response};
use crate::support::themes::{cv_template_css, find_theme, profile_theme_css, vcard_template_css};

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
struct MicrositeSeoRow {
    home_meta_keywords: Option<String>,
    home_meta_description: Option<String>,
    about_meta_description: Option<String>,
    testimonial_meta_description: Option<String>,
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
    template: i64,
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

fn social_label(icon: &str) -> &str {
    let low = icon.to_lowercase();
    if low.contains("facebook") { "Facebook" }
    else if low.contains("twitter") || low.contains("fa-x") { "X / Twitter" }
    else if low.contains("instagram") { "Instagram" }
    else if low.contains("linkedin") { "LinkedIn" }
    else if low.contains("github") { "GitHub" }
    else if low.contains("youtube") { "YouTube" }
    else if low.contains("telegram") { "Telegram" }
    else if low.contains("whatsapp") { "WhatsApp" }
    else if low.contains("dribbble") { "Dribbble" }
    else if low.contains("behance") { "Behance" }
    else if low.contains("pinterest") { "Pinterest" }
    else if low.contains("tiktok") { "TikTok" }
    else if low.contains("envelope") || low.contains("mail") { "Email" }
    else { "Link" }
}

/// Escape `</` so JSON-LD strings cannot break out of `<script>` tags.
pub fn safe_json_ld(value: &serde_json::Value) -> String {
    value.to_string().replace("</", "<\\/")
}

/// `GET /{username}` — public tenant profile / microsite (SSR).
pub async fn profile(
    Params(username): Params<String>,
    site: laravel::config::Section<crate::config::site::Site>,
) -> laravel::Result<Response> {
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
         FROM job_experiences WHERE user_id = {uid} ORDER BY serial_number ASC LIMIT 10"
    )
    .select_as::<ExpRow>()
    .await?;
    let socials = db::query!("SELECT icon, url FROM user_socials WHERE user_id = {uid} ORDER BY id ASC")
        .select_as::<SocialRow>()
        .await?;
    let seo = db::query!(
        "SELECT CAST(home_meta_keywords AS CHAR) AS home_meta_keywords, \
                CAST(home_meta_description AS CHAR) AS home_meta_description, \
                CAST(about_meta_description AS CHAR) AS about_meta_description, \
                CAST(testimonial_meta_description AS CHAR) AS testimonial_meta_description \
         FROM user_seos WHERE user_id = {uid} ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<MicrositeSeoRow>()
    .await
    .ok()
    .flatten();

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
            esc(social_label(s.icon.as_deref().unwrap_or("Link"))),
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

    let theme_meta = find_theme(bs.as_ref().and_then(|b| b.theme.as_deref()));
    let theme_css = profile_theme_css(theme_meta.id, &accent);
    let default_desc = format!("{} — Personal website, portfolio, services, CV, and digital vCard.", title);
    let meta_desc = seo
        .as_ref()
        .and_then(|s| s.home_meta_description.as_deref())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&default_desc);
    let meta_kw = seo
        .as_ref()
        .and_then(|s| s.home_meta_keywords.as_deref())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("");
    let geo_desc = seo
        .as_ref()
        .and_then(|s| s.about_meta_description.as_deref())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(meta_desc);
    let faq_pairs = crate::http::handlers::user_seo::parse_faq_lines(
        seo.as_ref()
            .and_then(|s| s.testimonial_meta_description.as_deref())
            .unwrap_or(""),
    );
    let faq_html = if faq_pairs.is_empty() {
        String::new()
    } else {
        let mut h = String::from("<h2>FAQ</h2><div class=\"grid\">");
        for (q, a) in &faq_pairs {
            h.push_str(&format!("<div class=\"card\"><h3>{}</h3><p>{}</p></div>", esc(q), esc(a)));
        }
        h.push_str("</div>");
        h
    };
    let inner = format!(
        r#"<div class="page">
<header class="hero">
  {photo_html}
  <div>
    <h1>{name}</h1>
    <p>{loc}</p>
    <div>{social_html}</div>
    <nav class="nav-sub">
      <a href="/{uname}/services">Services</a>
      <a href="/{uname}/portfolios">Portfolio</a>
      <a href="/{uname}/blogs">Blogs</a>
      <a href="/{uname}/contact">Contact</a>
    </nav>
  </div>
</header>
<div>
<main class="wrap">
  {skills_sec}
  {services_sec}
  {exp_sec}
  {pf_sec}
  {faq_sec}
</main>
<footer>Powered by <a href="/">ProResume</a> · {theme_label} · <a href="/{uname}/llms.txt">llms.txt</a>{badges_html}</footer>
</div>
</div>"#,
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
        faq_sec = faq_html,
        theme_label = esc(theme_meta.label),
        badges_html = badges_html,
    );
    let base = site.base_url();
    let canonical = format!("{}/{}", base, username);
    let mut graph = vec![serde_json::json!({
        "@type": "Person",
        "name": full_name,
        "description": geo_desc,
        "url": canonical,
    })];
    if !faq_pairs.is_empty() {
        let entities: Vec<serde_json::Value> = faq_pairs
            .iter()
            .map(|(q, a)| {
                serde_json::json!({
                    "@type": "Question",
                    "name": q,
                    "acceptedAnswer": { "@type": "Answer", "text": a }
                })
            })
            .collect();
        graph.push(serde_json::json!({
            "@type": "FAQPage",
            "mainEntity": entities,
        }));
    }
    let person_ld = safe_json_ld(&serde_json::json!({
        "@context": "https://schema.org",
        "@graph": graph,
    }));
    let kw_tag = if meta_kw.is_empty() {
        String::new()
    } else {
        format!("<meta name=\"keywords\" content=\"{}\">\n", esc(meta_kw))
    };
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<meta name="description" content="{meta_desc}">
{kw_tag}<meta property="og:type" content="profile">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{meta_desc}">
<meta property="og:url" content="{canonical}">
<meta name="twitter:card" content="summary">
<meta name="twitter:title" content="{title}">
<meta name="twitter:description" content="{meta_desc}">
<link rel="canonical" href="{canonical}">
<link rel="alternate" type="text/plain" href="{canonical}/llms.txt" title="LLM Summary">
<script type="application/ld+json">{person_ld}</script>
<style>{theme_css}</style></head><body>{inner}</body></html>"#,
        title = esc(title),
        meta_desc = esc(meta_desc),
        kw_tag = kw_tag,
        canonical = esc(&canonical),
        person_ld = person_ld,
        theme_css = theme_css,
        inner = inner,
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
        "SELECT id, COALESCE(template, 1) AS template, name, occupation, company, email, phone, address, website_url, CAST(introduction AS CHAR) AS introduction, profile_image, base_color \
         FROM user_vcards WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<VcardRow>()
    .await?;
    let Some(c) = card else {
        return Err(laravel::abort(404));
    };
    let accent = color_css(c.base_color.as_deref());
    let vc_css = vcard_template_css(c.template, &accent);
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{name}</title>
<style>{vc_css}</style></head><body><div class="vcard">
<div class="top"><h1>{name}</h1><p>{occ} · {comp}</p></div>
<div class="body">
  <p>{intro}</p>
  <div class="row"><strong>Email</strong><span>{email}</span></div>
  <div class="row"><strong>Phone</strong><span>{phone}</span></div>
  <div class="row"><strong>Address</strong><span>{addr}</span></div>
  <div class="row"><strong>Website</strong><span>{web}</span></div>
</div></div></body></html>"#,
        name = esc(&c.name.clone().unwrap_or_default()),
        vc_css = vc_css,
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
    let cv_css = cv_template_css(cv.template, &accent);
    let title = esc(&cv.cv_name.clone().or_else(|| cv.name.clone()).unwrap_or_else(|| "CV".to_string()));
    let name = esc(&cv.name.clone().unwrap_or_default());
    let occ = esc(&cv.occupation.clone().unwrap_or_default());
    let bio = esc(&cv.bio.clone().unwrap_or_default());
    let html = if cv.template == 2 {
        format!(
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title><style>{cv_css}</style></head>
<body><article class="sheet"><aside class="side"><h1>{name}</h1><p>{occ}</p></aside><main class="main"><h2>Profile</h2><p>{bio}</p></main></article></body></html>"#
        )
    } else {
        format!(
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title><style>{cv_css}</style></head>
<body><article class="sheet"><h1>{name}</h1><p><strong>{occ}</strong></p><hr><p>{bio}</p></article></body></html>"#
        )
    };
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
    let _ = db::query!(
        "INSERT INTO user_contact_messages (user_id, fullname, email, subject, message, created_at, updated_at) \
         VALUES ({uid}, {fullname}, {email}, {subject}, {message}, NOW(), NOW())"
    )
    .insert()
    .await;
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

    #[test]
    fn safe_json_ld_escapes_closing_script_tag() {
        let v = serde_json::json!({ "bio": "</script><script>alert(1)</script>" });
        let s = safe_json_ld(&v);
        assert!(!s.contains("</script>"));
        assert!(s.contains("<\\/script>"));
    }
}
