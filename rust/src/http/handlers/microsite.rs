//! Tenant microsite SSR renderer (`/{username}`, `/{username}/vcard/{id}`,
//! `/{username}/vcard/{id}/vcf`, `/{username}/cv/{id}`, `/{username}/blogs`,
//! `/{username}/contact`, plus unauthenticated `/preview/*` sample renderers).

use laravel::axum::http::header;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::support::helpers;
use crate::support::jalali::{contains_persian, normalize_digits};
use crate::support::ssr::{esc, html_response};
use crate::support::themes::{
    cv_template_css, find_cv_template, find_theme, find_vcard_template, profile_theme_css,
    vcard_template_css,
};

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
    appointment_enabled: i64,
    clinic_address: Option<String>,
    appointment_notes: Option<String>,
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
struct TestimonialRow {
    name: Option<String>,
    occupation: Option<String>,
    content: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardRow {
    id: i64,
    template: i64,
    direction: i64,
    name: Option<String>,
    occupation: Option<String>,
    company: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    address: Option<String>,
    website_url: Option<String>,
    introduction: Option<String>,
    about: Option<String>,
    information: Option<String>,
    profile_image: Option<String>,
    cover_image: Option<String>,
    base_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardServiceRow {
    title: Option<String>,
    short_details: Option<String>,
    external_link_status: i64,
    external_link: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardProjectRow {
    title: Option<String>,
    short_details: Option<String>,
    external_link_status: i64,
    external_link: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct VcardTestiRow {
    name: Option<String>,
    rating: i64,
    comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CvRow {
    id: i64,
    user_id: i64,
    cv_name: Option<String>,
    direction: i64,
    image: Option<String>,
    name: Option<String>,
    occupation: Option<String>,
    base_color: Option<String>,
    cv_information: Option<String>,
    contact_title: Option<String>,
    template: i64,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CvSectionRow {
    name: Option<String>,
    icon: Option<String>,
    column: i64,
    order: i64,
    content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CvSectionEntry {
    pub left_border: String,
    pub duration: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
}

#[derive(Debug, Clone)]
struct VcardInfoItem {
    label: String,
    value: String,
    color: String,
    is_link: bool,
}

#[derive(Debug, Clone)]
struct CvInfoItem {
    color: String,
    content: String,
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
            | "sw.js"
            | "balepay"
            | "card-to-card"
            | "nowpayments"
            | "preview"
    )
}

async fn load_tenant(username: &str) -> laravel::Result<Option<TenantUserRow>> {
    if is_reserved_slug(username) {
        return Ok(None);
    }
    db::query!(
        "SELECT id, first_name, last_name, username, email, phone, city, country, photo, status, online_status \
         FROM users WHERE username = {username} AND status = 1 AND online_status = 1 LIMIT 1"
    )
    .select_one_as::<TenantUserRow>()
    .await
}

async fn load_tenant_bs(uid: i64) -> Option<TenantBsRow> {
    db::query!(
        "SELECT theme, base_color, website_title, \
                COALESCE(watermark_status, 0) AS watermark_status, watermark_text, watermark_url, \
                COALESCE(enamad_status, 0) AS enamad_status, enamad_site_id, enamad_code, \
                COALESCE(appointment_enabled, 1) AS appointment_enabled, clinic_address, \
                CAST(appointment_notes AS CHAR) AS appointment_notes \
         FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .select_one_as::<TenantBsRow>()
    .await
    .ok()
    .flatten()
}

#[derive(Debug, Clone, db::FromRow)]
struct UserLangRow {
    id: i64,
    rtl: i64,
}

async fn user_default_lang(uid: i64) -> Option<(i64, bool)> {
    let row = db::query!(
        "SELECT id, COALESCE(rtl, 0) AS rtl FROM user_languages WHERE user_id = {uid} ORDER BY is_default DESC, id ASC LIMIT 1"
    )
    .select_one_as::<UserLangRow>()
    .await
    .ok()
    .flatten();
    row.map(|r| (r.id, r.rtl == 1))
}

async fn user_default_rtl(uid: i64) -> bool {
    user_default_lang(uid).await.map(|(_, r)| r).unwrap_or(false)
}

fn public_asset_exists(rel: &str) -> bool {
    let trimmed = rel
        .trim()
        .split('?')
        .next()
        .unwrap_or("")
        .trim_start_matches('/');
    if trimmed.is_empty() {
        return false;
    }
    std::path::Path::new("public").join(trimmed).exists()
        || std::path::Path::new("../public").join(trimmed).exists()
        || std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../public"))
            .join(trimmed)
            .exists()
}

async fn tenant_has_slots(uid: i64) -> bool {
    db::query!("SELECT COUNT(*) FROM user_time_slots WHERE user_id = {uid}")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
        > 0
}

fn color_css(raw: Option<&str>, fallback: &str) -> String {
    let c = raw
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback);
    if c.starts_with('#') {
        esc(c)
    } else {
        format!("#{}", esc(c))
    }
}

fn initials_of(name: &str) -> String {
    let chars: Vec<char> = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect();
    if chars.is_empty() {
        "P".to_string()
    } else {
        chars.into_iter().collect()
    }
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

/// Strip HTML tags and decode common entities safely for blog excerpts.
pub fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&zwnj;", "\u{200c}");
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Escape `</` so JSON-LD strings cannot break out of `<script>` tags.
pub fn safe_json_ld(value: &serde_json::Value) -> String {
    value.to_string().replace("</", "<\\/")
}

fn parse_vcard_information(raw: Option<&str>) -> Vec<VcardInfoItem> {
    let Some(txt) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(txt) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|v| {
            let label = v.get("label").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let value = v.get("value").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if label.is_empty() && value.is_empty() {
                return None;
            }
            let color = v.get("color").and_then(|x| x.as_str()).unwrap_or("0f766e").trim().to_string();
            let link_flag = match v.get("link") {
                Some(Value::Number(n)) => n.as_i64().unwrap_or(0) == 1,
                Some(Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
                Some(Value::Bool(b)) => *b,
                _ => value.starts_with("http://") || value.starts_with("https://"),
            };
            Some(VcardInfoItem {
                label: if label.is_empty() { "Link".to_string() } else { label },
                value,
                color: if color.is_empty() { "0f766e".to_string() } else { color },
                is_link: link_flag,
            })
        })
        .collect()
}

fn parse_cv_information(raw: Option<&str>) -> Vec<CvInfoItem> {
    let Some(txt) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(txt) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|v| {
            let content = v
                .get("content")
                .or_else(|| v.get("value"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if content.is_empty() {
                return None;
            }
            let color = v
                .get("color")
                .and_then(|x| x.as_str())
                .unwrap_or("0f766e")
                .trim()
                .to_string();
            Some(CvInfoItem { color, content })
        })
        .collect()
}

/// Parses PHP-seeded JSON arrays (`[{"left_border":"0"|"1","duration":...,"title":...,"subtitle":...,"description":...}]`)
/// OR falls back cleanly to plain-text sections.
pub fn parse_cv_section_entries(raw: Option<&str>) -> Vec<CvSectionEntry> {
    let Some(txt) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Vec::new();
    };
    if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(txt) {
        let parsed: Vec<CvSectionEntry> = arr
            .into_iter()
            .filter_map(|v| {
                let lb = match v.get("left_border") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => "0".to_string(),
                };
                let duration = v.get("duration").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                let subtitle = v.get("subtitle").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                let description = v.get("description").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                if duration.is_empty() && title.is_empty() && subtitle.is_empty() && description.is_empty() {
                    return None;
                }
                Some(CvSectionEntry {
                    left_border: lb,
                    duration,
                    title,
                    subtitle,
                    description,
                })
            })
            .collect();
        if !parsed.is_empty() {
            return parsed;
        }
    }
    vec![CvSectionEntry {
        left_border: "0".to_string(),
        duration: String::new(),
        title: String::new(),
        subtitle: String::new(),
        description: strip_html_tags(txt),
    }]
}

fn wa_href(phone: &str) -> String {
    let ascii = normalize_digits(phone);
    let mut digits: String = ascii.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.starts_with("00") {
        digits = digits[2..].to_string();
    } else if digits.starts_with('0') && digits.len() == 11 {
        digits = format!("98{}", &digits[1..]);
    }
    format!("https://wa.me/{}", digits)
}

fn vcf_escape(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "")
        .replace(';', "\\;")
        .replace(',', "\\,")
}

pub fn build_vcf_payload(
    name: &str,
    occupation: &str,
    company: &str,
    phone: &str,
    email: &str,
    address: &str,
    website_url: &str,
    note: &str,
) -> String {
    let mut lines = vec![
        "BEGIN:VCARD".to_string(),
        "VERSION:3.0".to_string(),
        format!("FN:{}", vcf_escape(name)),
    ];
    if !occupation.is_empty() {
        lines.push(format!("TITLE:{}", vcf_escape(occupation)));
    }
    if !company.is_empty() {
        lines.push(format!("ORG:{}", vcf_escape(company)));
    }
    if !phone.is_empty() {
        lines.push(format!("TEL;TYPE=CELL,VOICE:{}", normalize_digits(phone)));
    }
    if !email.is_empty() {
        lines.push(format!("EMAIL;TYPE=INTERNET:{}", vcf_escape(email)));
    }
    if !address.is_empty() {
        lines.push(format!("ADR;TYPE=WORK:;;{};;;;", vcf_escape(address)));
    }
    if !website_url.is_empty() {
        lines.push(format!("URL:{}", website_url.trim()));
    }
    if !note.is_empty() {
        lines.push(format!("NOTE:{}", vcf_escape(note)));
    }
    lines.push("END:VCARD".to_string());
    lines.join("\r\n")
}

const FONT_HEAD: &str = r#"<link rel="preconnect" href="https://fonts.googleapis.com"><link rel="preconnect" href="https://fonts.gstatic.com" crossorigin><link href="https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;600;700;800&family=Vazirmatn:wght@400;500;600;700;800&display=swap" rel="stylesheet">"#;

struct ProfileRenderData<'a> {
    username: &'a str,
    full_name: &'a str,
    site_title: &'a str,
    loc: &'a str,
    photo_url: Option<&'a str>,
    theme_id: &'a str,
    accent: &'a str,
    rtl: bool,
    show_appointment: bool,
    clinic_address: Option<&'a str>,
    appointment_notes: Option<&'a str>,
    skills: &'a [(String, i64)],
    services: &'a [(String, String)],
    portfolios: &'a [(String, Option<String>)],
    exps: &'a [(String, String, String, String)],
    testimonials: &'a [(String, String, String)],
    socials: &'a [(String, String)],
    faqs: &'a [(String, String)],
    meta_desc: &'a str,
    meta_kw: &'a str,
    geo_desc: &'a str,
    canonical: &'a str,
    badges_html: &'a str,
}

fn render_profile_html(d: &ProfileRenderData<'_>) -> String {
    let theme_meta = find_theme(Some(d.theme_id));
    let theme_css = profile_theme_css(theme_meta.id, d.accent);
    let rtl = d.rtl;

    let mut skill_html = String::new();
    for (title, pct_raw) in d.skills {
        let pct = (*pct_raw).clamp(0, 100);
        skill_html.push_str(&format!(
            "<div class=\"skill\"><div class=\"skill-top\"><span>{}</span><span>{}%</span></div><div class=\"bar\"><div style=\"width:{}%\"></div></div></div>",
            esc(title),
            pct,
            pct,
        ));
    }

    let mut srv_html = String::new();
    for (name, content) in d.services {
        srv_html.push_str(&format!(
            "<div class=\"card\"><h3>{}</h3><p>{}</p></div>",
            esc(name),
            esc(content),
        ));
    }

    let mut pf_html = String::new();
    for (title, img_opt) in d.portfolios {
        let img_tag = match img_opt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(src) if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("data:") => {
                format!("<img src=\"{}\" alt=\"{}\">", esc(src), esc(title))
            }
            Some(src) if src.starts_with('/') => {
                if public_asset_exists(src) {
                    format!("<img src=\"{}\" alt=\"{}\">", esc(src), esc(title))
                } else {
                    String::new()
                }
            }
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
        pf_html.push_str(&format!(
            "<div class=\"card pf\">{}<h3>{}</h3></div>",
            img_tag,
            esc(title),
        ));
    }

    let mut exp_html = String::new();
    for (desig, comp, start, end) in d.exps {
        exp_html.push_str(&format!(
            "<div class=\"card\"><strong>{}</strong> · {}<div class=\"muted\">{} — {}</div></div>",
            esc(desig),
            esc(comp),
            esc(start),
            esc(end),
        ));
    }

    let mut testi_html = String::new();
    for (name, occ, content) in d.testimonials {
        testi_html.push_str(&format!(
            "<div class=\"card\"><p style=\"margin:0 0 10px\">«{}»</p><strong>{}</strong><div class=\"muted\">{}</div></div>",
            esc(content),
            esc(name),
            esc(occ),
        ));
    }

    let mut social_html = String::new();
    for (icon, url) in d.socials {
        social_html.push_str(&format!(
            "<a class=\"soc\" href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>",
            esc(url),
            esc(social_label(icon)),
        ));
    }

    let photo_initials = initials_of(d.full_name);
    let photo_fallback = format!(
        "<div class=\"avatar-fallback\" aria-hidden=\"true\">{}</div>",
        esc(&photo_initials)
    );
    let photo_onerror = "var d=document.createElement('div');d.className='avatar-fallback';d.setAttribute('aria-hidden','true');d.textContent=this.getAttribute('data-initials')||'P';this.replaceWith(d)";
    let photo_html = match d.photo_url.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ph) if ph.starts_with("http://") || ph.starts_with("https://") || ph.starts_with("data:") => {
            format!(
                "<img class=\"avatar\" src=\"{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                esc(ph),
                esc(d.full_name),
                esc(&photo_initials),
                photo_onerror
            )
        }
        Some(ph) if ph.starts_with('/') => {
            if public_asset_exists(ph) {
                format!(
                    "<img class=\"avatar\" src=\"{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                    esc(ph),
                    esc(d.full_name),
                    esc(&photo_initials),
                    photo_onerror
                )
            } else {
                photo_fallback
            }
        }
        Some(ph) => {
            let rel = format!("assets/front/img/user/{}", ph);
            if public_asset_exists(&rel) {
                format!(
                    "<img class=\"avatar\" src=\"/{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                    esc(&rel),
                    esc(d.full_name),
                    esc(&photo_initials),
                    photo_onerror
                )
            } else {
                photo_fallback
            }
        }
        None => photo_fallback,
    };

    let (lbl_services, lbl_portfolio, lbl_blogs, lbl_contact, lbl_appt, lbl_skills, lbl_exp, lbl_testi, lbl_faq) =
        if rtl {
            ("خدمات", "نمونه‌کارها", "وبلاگ", "تماس با من", "رزرو نوبت آنلاین", "مهارت‌ها", "سوابق و تجربیات", "نظرات مراجعین و مشتریان", "سوالات متداول")
        } else {
            ("Services", "Portfolio", "Blogs", "Contact", "Book Appointment", "Skills", "Experience", "Testimonials", "FAQ")
        };

    let industry_pills = match theme_meta.id {
        "dr-clinic" => if rtl {
            "<div class=\"pill-row\"><span class=\"pill\">نوبت‌دهی آنلاین</span><span class=\"pill\">پذیرش بیماران</span><span class=\"pill\">مشاوره تخصصی</span></div>"
        } else {
            "<div class=\"pill-row\"><span class=\"pill\">Online Booking</span><span class=\"pill\">Verified Clinic</span></div>"
        },
        "beauty-studio" => if rtl {
            "<div class=\"pill-row\"><span class=\"pill\">زیبایی و مراقبت</span><span class=\"pill\">رزرو وقت فوری</span><span class=\"pill\">نمونه‌کارهای واقعی</span></div>"
        } else {
            "<div class=\"pill-row\"><span class=\"pill\">Beauty Studio</span><span class=\"pill\">Instant Booking</span></div>"
        },
        "coach-mentor" => if rtl {
            "<div class=\"pill-row\"><span class=\"pill\">جلسات فردی و آنلاین</span><span class=\"pill\">مشاوره تخصصی</span></div>"
        } else {
            "<div class=\"pill-row\"><span class=\"pill\">1:1 Coaching</span><span class=\"pill\">Online Sessions</span></div>"
        },
        "tech-bento" => if rtl {
            "<div class=\"pill-row\"><span class=\"pill\">مهندسی نرم‌افزار</span><span class=\"pill\">آماده همکاری پروژه‌ای</span></div>"
        } else {
            "<div class=\"pill-row\"><span class=\"pill\">Full-Stack</span><span class=\"pill\">Open to Work</span></div>"
        },
        "bio-shop" => if rtl {
            "<div class=\"pill-row\"><span class=\"pill\">سفارش مستقیم</span><span class=\"pill\">پاسخگویی سریع</span></div>"
        } else {
            "<div class=\"pill-row\"><span class=\"pill\">Direct Order</span><span class=\"pill\">Bio-Link</span></div>"
        },
        "pro-services" => if rtl {
            "<div class=\"pill-row\"><span class=\"pill\">خدمات تخصصی</span><span class=\"pill\">تضمین کیفیت</span></div>"
        } else {
            "<div class=\"pill-row\"><span class=\"pill\">Trusted Services</span><span class=\"pill\">Direct Consultation</span></div>"
        },
        _ => "",
    };

    let appt_cta = if d.show_appointment {
        format!(
            "<div style=\"margin-top:14px\"><a class=\"cta-primary\" href=\"/{u}/appointment\">{lbl}</a></div>",
            u = esc(d.username),
            lbl = esc(lbl_appt),
        )
    } else {
        String::new()
    };

    let clinic_bar = match (d.clinic_address.filter(|s| !s.trim().is_empty()), d.appointment_notes.filter(|s| !s.trim().is_empty())) {
        (Some(addr), Some(notes)) => format!(
            "<div class=\"card\" style=\"margin-bottom:20px\"><strong>{}</strong> {}<div class=\"muted\" style=\"margin-top:4px\">{}</div></div>",
            if rtl { "نشانی:" } else { "Address:" },
            esc(addr),
            esc(notes)
        ),
        (Some(addr), None) => format!(
            "<div class=\"card\" style=\"margin-bottom:20px\"><strong>{}</strong> {}</div>",
            if rtl { "نشانی:" } else { "Address:" },
            esc(addr)
        ),
        (None, Some(notes)) => format!(
            "<div class=\"card\" style=\"margin-bottom:20px\"><div class=\"muted\">{}</div></div>",
            esc(notes)
        ),
        (None, None) => String::new(),
    };

    let appt_nav = if d.show_appointment {
        format!("<a href=\"/{}/appointment\">{}</a>", esc(d.username), esc(lbl_appt))
    } else {
        String::new()
    };

    let faq_html = if d.faqs.is_empty() {
        String::new()
    } else {
        let mut h = format!("<h2>{}</h2><div class=\"grid\">", esc(lbl_faq));
        for (q, a) in d.faqs {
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
    {industry_pills}
    <div>{social_html}</div>
    {appt_cta}
    <nav class="nav-sub">
      <a href="/{uname}/services">{lbl_services}</a>
      <a href="/{uname}/portfolios">{lbl_portfolio}</a>
      <a href="/{uname}/blogs">{lbl_blogs}</a>
      <a href="/{uname}/contact">{lbl_contact}</a>
      {appt_nav}
    </nav>
  </div>
</header>
<div>
<main class="wrap">
  {clinic_bar}
  {skills_sec}
  {services_sec}
  {exp_sec}
  {pf_sec}
  {testi_sec}
  {faq_sec}
</main>
<footer>Powered by <a href="/">ProResume</a> · {theme_label} · <a href="/{uname}/llms.txt">llms.txt</a>{badges_html}</footer>
</div>
</div>"#,
        photo_html = photo_html,
        name = esc(d.full_name),
        loc = esc(d.loc),
        industry_pills = industry_pills,
        social_html = social_html,
        appt_cta = appt_cta,
        uname = esc(d.username),
        lbl_services = esc(lbl_services),
        lbl_portfolio = esc(lbl_portfolio),
        lbl_blogs = esc(lbl_blogs),
        lbl_contact = esc(lbl_contact),
        appt_nav = appt_nav,
        clinic_bar = clinic_bar,
        skills_sec = if skill_html.is_empty() { String::new() } else { format!("<h2>{}</h2><div class=\"card\">{}</div>", esc(lbl_skills), skill_html) },
        services_sec = if srv_html.is_empty() { String::new() } else { format!("<h2>{}</h2><div class=\"grid\">{}</div>", esc(lbl_services), srv_html) },
        exp_sec = if exp_html.is_empty() { String::new() } else { format!("<h2>{}</h2><div class=\"grid\">{}</div>", esc(lbl_exp), exp_html) },
        pf_sec = if pf_html.is_empty() { String::new() } else { format!("<h2>{}</h2><div class=\"grid\">{}</div>", esc(lbl_portfolio), pf_html) },
        testi_sec = if testi_html.is_empty() { String::new() } else { format!("<h2>{}</h2><div class=\"grid\">{}</div>", esc(lbl_testi), testi_html) },
        faq_sec = faq_html,
        theme_label = esc(if rtl { theme_meta.name_fa } else { theme_meta.label }),
        badges_html = d.badges_html,
    );

    let mut graph = vec![serde_json::json!({
        "@type": "Person",
        "name": d.full_name,
        "description": d.geo_desc,
        "url": d.canonical,
    })];
    if !d.faqs.is_empty() {
        let entities: Vec<serde_json::Value> = d
            .faqs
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
    let kw_tag = if d.meta_kw.is_empty() {
        String::new()
    } else {
        format!("<meta name=\"keywords\" content=\"{}\">\n", esc(d.meta_kw))
    };

    format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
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
{FONT_HEAD}
<script type="application/ld+json">{person_ld}</script>
<style>{theme_css}</style></head><body>{inner}</body></html>"#,
        lang = if rtl { "fa" } else { "en" },
        dir = if rtl { "rtl" } else { "ltr" },
        title = esc(d.site_title),
        meta_desc = esc(d.meta_desc),
        kw_tag = kw_tag,
        canonical = esc(d.canonical),
        person_ld = person_ld,
        theme_css = theme_css,
        inner = inner,
    )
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
    let bs = load_tenant_bs(uid).await;
    let default_lang = user_default_lang(uid).await;
    let (skills, services, portfolios, exps, testimonials, seo) = if let Some((lid, _)) = default_lang {
        let skills = db::query!(
            "SELECT title, percentage FROM user_skills WHERE user_id = {uid} AND language_id = {lid} ORDER BY serial_number ASC LIMIT 20"
        )
        .select_as::<SkillRow>()
        .await?;
        let services = db::query!(
            "SELECT name, CAST(content AS CHAR) AS content FROM user_services WHERE user_id = {uid} AND lang_id = {lid} ORDER BY serial_number ASC LIMIT 12"
        )
        .select_as::<ServiceRow>()
        .await?;
        let portfolios = db::query!(
            "SELECT title, image FROM user_portfolios WHERE user_id = {uid} AND language_id = {lid} ORDER BY serial_number ASC LIMIT 12"
        )
        .select_as::<PortfolioRow>()
        .await?;
        let exps = db::query!(
            "SELECT company_name, designation, CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, is_continue \
             FROM job_experiences WHERE user_id = {uid} AND lang_id = {lid} ORDER BY serial_number ASC LIMIT 10"
        )
        .select_as::<ExpRow>()
        .await?;
        let testimonials = db::query!(
            "SELECT name, occupation, CAST(content AS CHAR) AS content FROM user_testimonials WHERE user_id = {uid} AND lang_id = {lid} ORDER BY serial_number ASC LIMIT 8"
        )
        .select_as::<TestimonialRow>()
        .await
        .unwrap_or_default();
        let seo = db::query!(
            "SELECT CAST(home_meta_keywords AS CHAR) AS home_meta_keywords, \
                    CAST(home_meta_description AS CHAR) AS home_meta_description, \
                    CAST(about_meta_description AS CHAR) AS about_meta_description, \
                    CAST(testimonial_meta_description AS CHAR) AS testimonial_meta_description \
             FROM user_seos WHERE user_id = {uid} AND language_id = {lid} ORDER BY id ASC LIMIT 1"
        )
        .select_one_as::<MicrositeSeoRow>()
        .await
        .ok()
        .flatten();
        (skills, services, portfolios, exps, testimonials, seo)
    } else {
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
        let testimonials = db::query!(
            "SELECT name, occupation, CAST(content AS CHAR) AS content FROM user_testimonials WHERE user_id = {uid} ORDER BY serial_number ASC LIMIT 8"
        )
        .select_as::<TestimonialRow>()
        .await
        .unwrap_or_default();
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
        (skills, services, portfolios, exps, testimonials, seo)
    };

    let socials = db::query!("SELECT icon, url FROM user_socials WHERE user_id = {uid} ORDER BY id ASC")
        .select_as::<SocialRow>()
        .await?;

    let full_name = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    );
    let full_name = full_name.trim();
    let site_title = bs
        .as_ref()
        .and_then(|b| b.website_title.as_deref())
        .filter(|s| !s.is_empty())
        .unwrap_or(full_name);

    let theme_meta = find_theme(bs.as_ref().and_then(|b| b.theme.as_deref()));
    let accent = color_css(
        bs.as_ref().and_then(|b| b.base_color.as_deref()),
        theme_meta.accent_default,
    );

    let lang_rtl = default_lang.map(|(_, r)| r).unwrap_or(false);
    let has_persian = contains_persian(full_name)
        || contains_persian(site_title)
        || services.iter().any(|s| contains_persian(s.name.as_deref().unwrap_or("")))
        || skills.iter().any(|s| contains_persian(s.title.as_deref().unwrap_or("")));
    let rtl = lang_rtl || has_persian;

    let appt_enabled = bs.as_ref().map(|b| b.appointment_enabled != 0).unwrap_or(true);
    let show_appointment = appt_enabled && (tenant_has_slots(uid).await || matches!(theme_meta.id, "dr-clinic" | "beauty-studio" | "coach-mentor" | "pro-services"));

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

    let default_desc = format!("{} — Personal website, portfolio, services, CV, and digital vCard.", site_title);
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

    let loc = format!(
        "{} {}",
        u.city.as_deref().unwrap_or(""),
        u.country.as_deref().unwrap_or("")
    );

    let skills_v: Vec<(String, i64)> = skills
        .into_iter()
        .map(|s| (s.title.unwrap_or_default(), s.percentage))
        .collect();
    let services_v: Vec<(String, String)> = services
        .into_iter()
        .map(|s| (s.name.unwrap_or_default(), strip_html_tags(&s.content.unwrap_or_default())))
        .collect();
    let portfolios_v: Vec<(String, Option<String>)> = portfolios
        .into_iter()
        .map(|p| (p.title.unwrap_or_default(), p.image))
        .collect();
    let exps_v: Vec<(String, String, String, String)> = exps
        .into_iter()
        .map(|e| {
            let end = if e.is_continue == 1 {
                if rtl { "اکنون".to_string() } else { "Present".to_string() }
            } else {
                e.end_date.unwrap_or_default()
            };
            (
                e.designation.unwrap_or_default(),
                e.company_name.unwrap_or_default(),
                e.start_date.unwrap_or_default(),
                end,
            )
        })
        .collect();
    let testi_v: Vec<(String, String, String)> = testimonials
        .into_iter()
        .map(|t| (t.name.unwrap_or_default(), t.occupation.unwrap_or_default(), strip_html_tags(&t.content.unwrap_or_default())))
        .collect();
    let socials_v: Vec<(String, String)> = socials
        .into_iter()
        .map(|s| (s.icon.unwrap_or_else(|| "Link".to_string()), s.url.unwrap_or_else(|| "#".to_string())))
        .collect();

    let canonical = format!("{}/{}", site.base_url(), username);
    let html = render_profile_html(&ProfileRenderData {
        username: &username,
        full_name,
        site_title,
        loc: loc.trim(),
        photo_url: u.photo.as_deref(),
        theme_id: theme_meta.id,
        accent: &accent,
        rtl,
        show_appointment,
        clinic_address: bs.as_ref().and_then(|b| b.clinic_address.as_deref()),
        appointment_notes: bs.as_ref().and_then(|b| b.appointment_notes.as_deref()),
        skills: &skills_v,
        services: &services_v,
        portfolios: &portfolios_v,
        exps: &exps_v,
        testimonials: &testi_v,
        socials: &socials_v,
        faqs: &faq_pairs,
        meta_desc,
        meta_kw,
        geo_desc,
        canonical: &canonical,
        badges_html: &badges_html,
    });
    Ok(html_response(html))
}

struct VcardRenderInput<'a> {
    template: i64,
    rtl: bool,
    accent: &'a str,
    name: &'a str,
    occupation: &'a str,
    company: &'a str,
    email: &'a str,
    phone: &'a str,
    address: &'a str,
    website_url: &'a str,
    introduction: &'a str,
    about: &'a str,
    profile_image_url: Option<&'a str>,
    cover_image_url: Option<&'a str>,
    vcf_href: &'a str,
    appointment_href: Option<&'a str>,
    info_items: &'a [VcardInfoItem],
    services: &'a [(String, String, Option<String>)],
    projects: &'a [(String, String, Option<String>)],
    testimonials: &'a [(String, i64, String)],
}

fn render_vcard_html(v: &VcardRenderInput<'_>) -> String {
    let vc_css = vcard_template_css(v.template, v.accent);
    let rtl = v.rtl;
    let cover_style = match v.cover_image_url.map(str::trim).filter(|s| !s.is_empty()) {
        Some(src) if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("data:") => {
            format!(" style=\"background-image:linear-gradient(rgba(15,23,42,.55),rgba(15,23,42,.72)),url('{}')\"", esc(src))
        }
        Some(src) if src.starts_with('/') => {
            if public_asset_exists(src) {
                format!(" style=\"background-image:linear-gradient(rgba(15,23,42,.55),rgba(15,23,42,.72)),url('{}')\"", esc(src))
            } else {
                String::new()
            }
        }
        Some(img) => {
            let rel = format!("assets/front/img/user/vcards/{}", img);
            if public_asset_exists(&rel) {
                format!(
                    " style=\"background-image:linear-gradient(rgba(15,23,42,.55),rgba(15,23,42,.72)),url('/{}')\"",
                    esc(&rel)
                )
            } else {
                String::new()
            }
        }
        None => String::new(),
    };
    let vc_initials = initials_of(v.name);
    let vc_initials_div = format!(
        "<div class=\"vc-initials\" aria-hidden=\"true\">{}</div>",
        esc(&vc_initials)
    );
    let vc_onerror = "var d=document.createElement('div');d.className='vc-initials';d.setAttribute('aria-hidden','true');d.textContent=this.getAttribute('data-initials')||'P';this.replaceWith(d)";
    let avatar_html = match v.profile_image_url.map(str::trim).filter(|s| !s.is_empty()) {
        Some(src) if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("data:") => {
            format!(
                "<img class=\"vc-avatar\" src=\"{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                esc(src),
                esc(v.name),
                esc(&vc_initials),
                vc_onerror
            )
        }
        Some(src) if src.starts_with('/') => {
            if public_asset_exists(src) {
                format!(
                    "<img class=\"vc-avatar\" src=\"{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                    esc(src),
                    esc(v.name),
                    esc(&vc_initials),
                    vc_onerror
                )
            } else {
                vc_initials_div
            }
        }
        Some(img) => {
            let rel = format!("assets/front/img/user/vcards/{}", img);
            if public_asset_exists(&rel) {
                format!(
                    "<img class=\"vc-avatar\" src=\"/{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                    esc(&rel),
                    esc(v.name),
                    esc(&vc_initials),
                    vc_onerror
                )
            } else {
                vc_initials_div
            }
        }
        None => vc_initials_div,
    };

    let (lbl_call, lbl_wa, lbl_mail, lbl_save, lbl_share, lbl_qr, lbl_appt, lbl_copied) = if rtl {
        ("تماس", "واتساپ", "ایمیل", "ذخیره مخاطب", "اشتراک‌گذاری", "کد QR", "رزرو نوبت آنلاین", "لینک کارت کپی شد!")
    } else {
        ("Call", "WhatsApp", "Email", "Save .vcf", "Share", "QR Code", "Book Appointment", "Link copied!")
    };

    let mut actions = String::new();
    if let Some(href) = v.appointment_href {
        actions.push_str(&format!(
            "<a class=\"act act-primary\" href=\"{}\">{}</a>",
            esc(href),
            esc(lbl_appt)
        ));
    }
    if !v.phone.is_empty() {
        actions.push_str(&format!(
            "<a class=\"act\" href=\"tel:{}\">{}</a>",
            esc(&normalize_digits(v.phone)),
            esc(lbl_call)
        ));
        actions.push_str(&format!(
            "<a class=\"act\" href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>",
            esc(&wa_href(v.phone)),
            esc(lbl_wa)
        ));
    }
    if !v.email.is_empty() {
        actions.push_str(&format!(
            "<a class=\"act\" href=\"mailto:{}\">{}</a>",
            esc(v.email),
            esc(lbl_mail)
        ));
    }
    actions.push_str(&format!(
        "<a class=\"act\" href=\"{}\">{}</a>",
        esc(v.vcf_href),
        esc(lbl_save)
    ));
    actions.push_str(&format!(
        "<button type=\"button\" class=\"act\" onclick=\"shareCard()\">{}</button>",
        esc(lbl_share)
    ));
    actions.push_str(&format!(
        "<button type=\"button\" class=\"act\" onclick=\"openQr()\">{}</button>",
        esc(lbl_qr)
    ));

    let mut rows = String::new();
    let add_row = |buf: &mut String, lbl: &str, val: &str, href: Option<&str>| {
        if val.is_empty() {
            return;
        }
        let right = match href {
            Some(h) => format!("<a href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a>", esc(h), esc(val)),
            None => format!("<span>{}</span>", esc(val)),
        };
        buf.push_str(&format!("<div class=\"row\"><strong>{}</strong>{}</div>", esc(lbl), right));
    };
    add_row(&mut rows, if rtl { "تلفن" } else { "Phone" }, v.phone, Some(&format!("tel:{}", normalize_digits(v.phone))));
    add_row(&mut rows, if rtl { "ایمیل" } else { "Email" }, v.email, Some(&format!("mailto:{}", v.email)));
    add_row(&mut rows, if rtl { "نشانی" } else { "Address" }, v.address, None);
    let web_href = if v.website_url.starts_with("http") {
        v.website_url.to_string()
    } else if !v.website_url.is_empty() {
        format!("https://{}", v.website_url)
    } else {
        String::new()
    };
    add_row(&mut rows, if rtl { "وب‌سایت" } else { "Website" }, v.website_url, if web_href.is_empty() { None } else { Some(&web_href) });

    let mut info_html = String::new();
    if !v.info_items.is_empty() {
        info_html.push_str("<div class=\"info-links\">");
        for item in v.info_items {
            let dot_col = if item.color.starts_with('#') { esc(&item.color) } else { format!("#{}", esc(&item.color)) };
            if item.is_link && !item.value.is_empty() {
                let href = if item.value.starts_with("http") || item.value.starts_with("mailto:") || item.value.starts_with("tel:") {
                    item.value.clone()
                } else {
                    format!("https://{}", item.value)
                };
                info_html.push_str(&format!(
                    "<a class=\"info-link\" href=\"{}\" target=\"_blank\" rel=\"noopener\"><span><i class=\"info-dot\" style=\"background:{}\"></i>{}</span><span>↗</span></a>",
                    esc(&href), dot_col, esc(&item.label)
                ));
            } else {
                info_html.push_str(&format!(
                    "<div class=\"info-link\"><span><i class=\"info-dot\" style=\"background:{}\"></i>{}</span><span style=\"color:var(--muted)\">{}</span></div>",
                    dot_col, esc(&item.label), esc(&item.value)
                ));
            }
        }
        info_html.push_str("</div>");
    }

    let mut srv_html = String::new();
    if !v.services.is_empty() {
        srv_html.push_str(&format!("<div class=\"sec-title\">{}</div>", if rtl { "خدمات" } else { "Services" }));
        for (title, details, link) in v.services {
            let link_html = match link.as_deref().filter(|s| !s.is_empty()) {
                Some(u) => format!(" <a href=\"{}\" target=\"_blank\" rel=\"noopener\" style=\"color:var(--accent);font-size:12px\">↗</a>", esc(u)),
                None => String::new(),
            };
            srv_html.push_str(&format!(
                "<div class=\"mini-card\"><h4>{}{}</h4><p>{}</p></div>",
                esc(title),
                link_html,
                esc(&strip_html_tags(details))
            ));
        }
    }

    let mut prj_html = String::new();
    if !v.projects.is_empty() {
        prj_html.push_str(&format!("<div class=\"sec-title\">{}</div>", if rtl { "پروژه‌ها و نمونه‌کارها" } else { "Projects" }));
        for (title, details, link) in v.projects {
            let link_html = match link.as_deref().filter(|s| !s.is_empty()) {
                Some(u) => format!(" <a href=\"{}\" target=\"_blank\" rel=\"noopener\" style=\"color:var(--accent);font-size:12px\">↗</a>", esc(u)),
                None => String::new(),
            };
            prj_html.push_str(&format!(
                "<div class=\"mini-card\"><h4>{}{}</h4><p>{}</p></div>",
                esc(title),
                link_html,
                esc(&strip_html_tags(details))
            ));
        }
    }

    let mut testi_html = String::new();
    if !v.testimonials.is_empty() {
        testi_html.push_str(&format!("<div class=\"sec-title\">{}</div>", if rtl { "نظرات مشتریان" } else { "Testimonials" }));
        for (author, rating, comment) in v.testimonials {
            let stars = "★".repeat((*rating).clamp(1, 5) as usize);
            testi_html.push_str(&format!(
                "<div class=\"mini-card\"><h4>{} <span style=\"color:#f59e0b\">{}</span></h4><p>{}</p></div>",
                esc(author),
                stars,
                esc(&strip_html_tags(comment))
            ));
        }
    }

    let subline = if !v.occupation.is_empty() && !v.company.is_empty() {
        format!("{} · {}", v.occupation, v.company)
    } else if !v.occupation.is_empty() {
        v.occupation.to_string()
    } else {
        v.company.to_string()
    };

    let clean_intro = strip_html_tags(v.introduction);
    let clean_about = strip_html_tags(v.about);
    let about_block = if !clean_about.is_empty() && clean_about != clean_intro {
        format!(
            "<div class=\"sec-title\">{}</div><p class=\"intro\">{}</p>",
            if rtl { "درباره" } else { "About" },
            esc(&clean_about)
        )
    } else {
        String::new()
    };

    let qr_title = if rtl { "اشتراک‌گذاری سریع کارت ویزیت" } else { "Share Digital vCard" };
    let qr_close = if rtl { "بستن" } else { "Close" };
    let qr_copy = if rtl { "کپی لینک کارت" } else { "Copy Card Link" };

    format!(
        r##"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{name}</title>
{FONT_HEAD}
<style>{vc_css}</style></head><body>
<div class="vcard">
  <div class="cover"{cover_style}>
    {avatar_html}
    <h1>{name}</h1>
    <p>{subline}</p>
  </div>
  <div class="actions">{actions}</div>
  <div class="body">
    {intro_p}
    {rows}
    {about_block}
    {info_html}
    {srv_html}
    {prj_html}
    {testi_html}
  </div>
</div>
<div class="modal-backdrop" id="qrModal" onclick="if(event.target===this)closeQr()">
  <div class="modal-box">
    <h3 style="margin:0 0 10px">{qr_title}</h3>
    <svg id="qrSvg" viewBox="0 0 120 120" width="160" height="160" style="border:1px solid #e2e8f0;border-radius:12px;padding:8px;background:#fff"></svg>
    <p id="qrUrlText" style="font-size:11.5px;color:#64748b;word-break:break-all;margin:10px 0"></p>
    <div style="display:flex;gap:8px;justify-content:center">
      <button type="button" class="act" style="padding:8px 14px;background:var(--accent);color:#fff" onclick="copyCardUrl()">{qr_copy}</button>
      <button type="button" class="act" style="padding:8px 14px" onclick="closeQr()">{qr_close}</button>
    </div>
  </div>
</div>
<div class="toast" id="vcToast">{lbl_copied}</div>
<script>
function showToast() {{
  var t = document.getElementById('vcToast');
  t.style.display = 'block';
  setTimeout(function() {{ t.style.display = 'none'; }}, 2200);
}}
function copyCardUrl() {{
  if (navigator.clipboard && navigator.clipboard.writeText) {{
    navigator.clipboard.writeText(window.location.href).then(showToast).catch(showToast);
  }} else {{
    showToast();
  }}
}}
function shareCard() {{
  if (navigator.share) {{
    navigator.share({{ title: document.title, url: window.location.href }}).catch(copyCardUrl);
  }} else {{
    copyCardUrl();
  }}
}}
function openQr() {{
  var u = window.location.href;
  document.getElementById('qrUrlText').textContent = u;
  var svg = document.getElementById('qrSvg');
  var h = 0;
  for (var i = 0; i < u.length; i++) {{ h = ((h << 5) - h + u.charCodeAt(i)) | 0; }}
  var cells = '<rect width="120" height="120" fill="#fff"/>';
  var markers = [[4,4],[84,4],[4,84]];
  markers.forEach(function(m) {{
    cells += '<rect x="'+m[0]+'" y="'+m[1]+'" width="32" height="32" fill="#0f172a"/><rect x="'+(m[0]+5)+'" y="'+(m[1]+5)+'" width="22" height="22" fill="#fff"/><rect x="'+(m[0]+10)+'" y="'+(m[1]+10)+'" width="12" height="12" fill="#0f172a"/>';
  }});
  for (var r = 0; r < 11; r++) {{
    for (var c = 0; c < 11; c++) {{
      if ((r < 4 && c < 4) || (r < 4 && c > 6) || (r > 6 && c < 4)) continue;
      h = (h * 1664525 + 1013904223) | 0;
      if ((h & 1) === 0) {{
        cells += '<rect x="'+(6 + c*10)+'" y="'+(6 + r*10)+'" width="8" height="8" rx="1.5" fill="#0f172a"/>';
      }}
    }}
  }}
  svg.innerHTML = cells;
  document.getElementById('qrModal').classList.add('open');
}}
function closeQr() {{ document.getElementById('qrModal').classList.remove('open'); }}
</script>
</body></html>"##,
        lang = if rtl { "fa" } else { "en" },
        dir = if rtl { "rtl" } else { "ltr" },
        name = esc(v.name),
        vc_css = vc_css,
        cover_style = cover_style,
        avatar_html = avatar_html,
        subline = esc(&subline),
        actions = actions,
        intro_p = if clean_intro.is_empty() { String::new() } else { format!("<p class=\"intro\">{}</p>", esc(&clean_intro)) },
        rows = rows,
        about_block = about_block,
        info_html = info_html,
        srv_html = srv_html,
        prj_html = prj_html,
        testi_html = testi_html,
        qr_title = esc(qr_title),
        qr_copy = esc(qr_copy),
        qr_close = esc(qr_close),
        lbl_copied = esc(lbl_copied),
    )
}

/// `GET /{username}/vcard/{id}` — public digital business card (SSR, templates 1..=16).
pub async fn vcard(Params((username, id)): Params<(String, i64)>) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let card = db::query!(
        "SELECT id, COALESCE(template, 1) AS template, COALESCE(direction, 1) AS direction, \
                name, occupation, company, email, phone, address, website_url, \
                CAST(introduction AS CHAR) AS introduction, CAST(about AS CHAR) AS about, \
                CAST(information AS CHAR) AS information, profile_image, cover_image, base_color \
         FROM user_vcards WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<VcardRow>()
    .await?;
    let Some(c) = card else {
        return Err(laravel::abort(404));
    };

    let services = db::query!(
        "SELECT title, CAST(short_details AS CHAR) AS short_details, external_link_status, external_link \
         FROM user_vcard_services WHERE user_vcard_id = {id} ORDER BY serial_number ASC, id ASC LIMIT 20"
    )
    .select_as::<VcardServiceRow>()
    .await
    .unwrap_or_default();
    let projects = db::query!(
        "SELECT title, CAST(short_details AS CHAR) AS short_details, external_link_status, external_link \
         FROM user_vcard_projects WHERE user_vcard_id = {id} ORDER BY serial_number ASC, id ASC LIMIT 20"
    )
    .select_as::<VcardProjectRow>()
    .await
    .unwrap_or_default();
    let testimonials = db::query!(
        "SELECT name, rating, CAST(comment AS CHAR) AS comment \
         FROM user_vcard_testimonials WHERE user_vcard_id = {id} ORDER BY serial_number ASC, id ASC LIMIT 12"
    )
    .select_as::<VcardTestiRow>()
    .await
    .unwrap_or_default();

    let bs = load_tenant_bs(uid).await;
    let appt_enabled = bs.as_ref().map(|b| b.appointment_enabled != 0).unwrap_or(true);
    let show_appt = appt_enabled && tenant_has_slots(uid).await;
    let appt_href = if show_appt {
        Some(format!("/{}/appointment", username))
    } else {
        None
    };

    let tpl_meta = find_vcard_template(c.template);
    let accent = color_css(c.base_color.as_deref(), tpl_meta.accent_default);
    let name = c.name.clone().unwrap_or_default();
    let occ = c.occupation.clone().unwrap_or_default();
    let comp = c.company.clone().unwrap_or_default();
    let intro = c.introduction.clone().unwrap_or_default();
    let about = c.about.clone().unwrap_or_default();

    let rtl = c.direction == 2
        || user_default_rtl(uid).await
        || contains_persian(&name)
        || contains_persian(&occ)
        || contains_persian(&intro);

    let info_items = parse_vcard_information(c.information.as_deref());
    let srv_list: Vec<(String, String, Option<String>)> = services
        .into_iter()
        .map(|s| {
            let link = if s.external_link_status == 1 { s.external_link } else { None };
            (s.title.unwrap_or_default(), s.short_details.unwrap_or_default(), link)
        })
        .collect();
    let prj_list: Vec<(String, String, Option<String>)> = projects
        .into_iter()
        .map(|p| {
            let link = if p.external_link_status == 1 { p.external_link } else { None };
            (p.title.unwrap_or_default(), p.short_details.unwrap_or_default(), link)
        })
        .collect();
    let testi_list: Vec<(String, i64, String)> = testimonials
        .into_iter()
        .map(|t| (t.name.unwrap_or_default(), t.rating, t.comment.unwrap_or_default()))
        .collect();

    let resolved_avatar: Option<String> = match c.profile_image.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => Some(p.to_string()),
        None => u.photo.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|p| {
            if p.starts_with("http://") || p.starts_with("https://") || p.starts_with('/') || p.starts_with("data:") {
                p.to_string()
            } else {
                format!("/assets/front/img/user/{}", p)
            }
        }),
    };
    let vcf_href = format!("/{}/vcard/{}/vcf", username, c.id);
    let html = render_vcard_html(&VcardRenderInput {
        template: c.template,
        rtl,
        accent: &accent,
        name: &name,
        occupation: &occ,
        company: &comp,
        email: c.email.as_deref().unwrap_or(""),
        phone: c.phone.as_deref().unwrap_or(""),
        address: c.address.as_deref().unwrap_or(""),
        website_url: c.website_url.as_deref().unwrap_or(""),
        introduction: &intro,
        about: &about,
        profile_image_url: resolved_avatar.as_deref(),
        cover_image_url: c.cover_image.as_deref(),
        vcf_href: &vcf_href,
        appointment_href: appt_href.as_deref(),
        info_items: &info_items,
        services: &srv_list,
        projects: &prj_list,
        testimonials: &testi_list,
    });
    Ok(html_response(html))
}

/// `GET /{username}/vcard/{id}/vcf` — downloadable `.vcf` contact card.
#[allow(dead_code)]
pub async fn vcard_vcf(Params((username, id)): Params<(String, i64)>) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let card = db::query!(
        "SELECT id, COALESCE(template, 1) AS template, COALESCE(direction, 1) AS direction, \
                name, occupation, company, email, phone, address, website_url, \
                CAST(introduction AS CHAR) AS introduction, CAST(about AS CHAR) AS about, \
                CAST(information AS CHAR) AS information, profile_image, cover_image, base_color \
         FROM user_vcards WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<VcardRow>()
    .await?;
    let Some(c) = card else {
        return Err(laravel::abort(404));
    };
    let payload = build_vcf_payload(
        c.name.as_deref().unwrap_or(&username),
        c.occupation.as_deref().unwrap_or(""),
        c.company.as_deref().unwrap_or(""),
        c.phone.as_deref().unwrap_or(""),
        c.email.as_deref().unwrap_or(""),
        c.address.as_deref().unwrap_or(""),
        c.website_url.as_deref().unwrap_or(""),
        c.introduction.as_deref().unwrap_or(""),
    );
    let safe_file: String = username
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .collect();
    let fname = if safe_file.is_empty() {
        format!("contact-{id}.vcf")
    } else {
        format!("{safe_file}-{id}.vcf")
    };
    Ok((
        [
            (header::CONTENT_TYPE, "text/vcard; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{fname}\""),
            ),
        ],
        payload,
    )
        .into_response())
}

struct CvRenderInput<'a> {
    template: i64,
    rtl: bool,
    accent: &'a str,
    title: &'a str,
    name: &'a str,
    occupation: &'a str,
    contact_title: &'a str,
    image_url: Option<&'a str>,
    back_href: Option<&'a str>,
    contacts: &'a [CvInfoItem],
    col1_sections: &'a [(String, Vec<CvSectionEntry>)],
    col2_sections: &'a [(String, Vec<CvSectionEntry>)],
}

fn render_cv_html(c: &CvRenderInput<'_>) -> String {
    let cv_css = cv_template_css(c.template, c.accent);
    let rtl = c.rtl;

    let cv_initials = initials_of(c.name);
    let cv_initials_div = format!(
        "<div class=\"cv-initials\" aria-hidden=\"true\">{}</div>",
        esc(&cv_initials)
    );
    let cv_onerror = "var d=document.createElement('div');d.className='cv-initials';d.setAttribute('aria-hidden','true');d.textContent=this.getAttribute('data-initials')||'P';this.replaceWith(d)";
    let avatar_html = match c.image_url.map(str::trim).filter(|s| !s.is_empty()) {
        Some(src) if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("data:") => {
            format!(
                "<img class=\"cv-avatar\" src=\"{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                esc(src),
                esc(c.name),
                esc(&cv_initials),
                cv_onerror
            )
        }
        Some(src) if src.starts_with('/') => {
            if public_asset_exists(src) {
                format!(
                    "<img class=\"cv-avatar\" src=\"{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                    esc(src),
                    esc(c.name),
                    esc(&cv_initials),
                    cv_onerror
                )
            } else {
                cv_initials_div
            }
        }
        Some(img) => {
            let rel = format!("assets/front/img/user/cv/{}", img);
            if public_asset_exists(&rel) {
                format!(
                    "<img class=\"cv-avatar\" src=\"/{}\" alt=\"{}\" data-initials=\"{}\" onerror=\"{}\">",
                    esc(&rel),
                    esc(c.name),
                    esc(&cv_initials),
                    cv_onerror
                )
            } else {
                cv_initials_div
            }
        }
        None => cv_initials_div,
    };

    let mut contacts_html = String::new();
    if !c.contacts.is_empty() {
        contacts_html.push_str(&format!("<h3>{}</h3>", esc(c.contact_title)));
        for item in c.contacts {
            let dot = if item.color.starts_with('#') {
                esc(&item.color)
            } else {
                format!("#{}", esc(&item.color))
            };
            contacts_html.push_str(&format!(
                "<div class=\"contact-item\"><span class=\"contact-dot\" style=\"background:{dot}\"></span><span>{}</span></div>",
                esc(&item.content)
            ));
        }
    }

    let render_entries = |buf: &mut String, entries: &[CvSectionEntry]| {
        for e in entries {
            let cls = if e.left_border == "1" { "entry timeline" } else { "entry" };
            buf.push_str(&format!("<div class=\"{cls}\">"));
            if !e.duration.is_empty() {
                buf.push_str(&format!("<div class=\"entry-dur\">{}</div>", esc(&e.duration)));
            }
            if !e.title.is_empty() {
                buf.push_str(&format!("<div class=\"entry-title\">{}</div>", esc(&e.title)));
            }
            if !e.subtitle.is_empty() {
                buf.push_str(&format!("<div class=\"entry-sub\">{}</div>", esc(&e.subtitle)));
            }
            if !e.description.is_empty() {
                buf.push_str(&format!("<div class=\"entry-desc\">{}</div>", esc(&e.description)));
            }
            buf.push_str("</div>");
        }
    };

    let mut side_sections = String::new();
    for (sec_name, entries) in c.col1_sections {
        side_sections.push_str(&format!("<h3>{}</h3>", esc(sec_name)));
        render_entries(&mut side_sections, entries);
    }

    let mut main_sections = String::new();
    for (sec_name, entries) in c.col2_sections {
        main_sections.push_str(&format!("<section class=\"sec\"><h2>{}</h2>", esc(sec_name)));
        render_entries(&mut main_sections, entries);
        main_sections.push_str("</section>");
    }
    if main_sections.is_empty() && !c.col1_sections.is_empty() {
        main_sections = format!(
            "<section class=\"sec\"><h2>{}</h2><p class=\"entry-desc\">{}</p></section>",
            if rtl { "معرفی" } else { "Profile" },
            esc(c.occupation)
        );
    }

    let back_link = match c.back_href {
        Some(h) => format!(
            "<a class=\"btn-light\" href=\"{}\">{}</a>",
            esc(h),
            if rtl { "بازگشت به پروفایل" } else { "← Back to Profile" }
        ),
        None => format!(
            "<a class=\"btn-light\" href=\"/cv-templates\">{}</a>",
            if rtl { "همه قالب‌های رزومه" } else { "← All CV Templates" }
        ),
    };
    let print_lbl = if rtl { "چاپ / ذخیره PDF" } else { "Print / Save PDF" };

    format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
{FONT_HEAD}
<style>{cv_css}</style></head>
<body>
<div class="toolbar">
  {back_link}
  <button type="button" onclick="window.print()">{print_lbl}</button>
</div>
<article class="sheet">
  <aside class="side">
    {avatar_html}
    <h1>{name}</h1>
    <p class="occ">{occ}</p>
    {contacts_html}
    {side_sections}
  </aside>
  <main class="main">
    {main_sections}
  </main>
</article>
</body></html>"#,
        lang = if rtl { "fa" } else { "en" },
        dir = if rtl { "rtl" } else { "ltr" },
        title = esc(c.title),
        cv_css = cv_css,
        back_link = back_link,
        print_lbl = esc(print_lbl),
        avatar_html = avatar_html,
        name = esc(c.name),
        occ = esc(c.occupation),
        contacts_html = contacts_html,
        side_sections = side_sections,
        main_sections = main_sections,
    )
}

/// `GET /{username}/cv/{id}` — public printable CV / resume (SSR, templates 1..=8).
pub async fn cv(Params((username, id)): Params<(String, i64)>) -> laravel::Result<Response> {
    let Some(u) = load_tenant(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let row = db::query!(
        "SELECT id, user_id, cv_name, COALESCE(direction, 1) AS direction, image, name, occupation, \
                base_color, CAST(cv_information AS CHAR) AS cv_information, contact_title, \
                COALESCE(template, 1) AS template, COALESCE(status, 1) AS status \
         FROM user_cvs WHERE id = {id} AND user_id = {uid} LIMIT 1"
    )
    .select_one_as::<CvRow>()
    .await?;
    let Some(cv) = row else {
        return Err(laravel::abort(404));
    };
    if cv.status == 0 {
        return Err(laravel::abort(404));
    }
    let _ = cv.user_id;

    let sections = db::query!(
        "SELECT name, icon, `column`, `order`, CAST(content AS CHAR) AS content \
         FROM user_cv_sections WHERE user_cv_id = {id} ORDER BY `column` ASC, `order` ASC, id ASC"
    )
    .select_as::<CvSectionRow>()
    .await
    .unwrap_or_default();

    let tpl_meta = find_cv_template(cv.template);
    let accent = color_css(cv.base_color.as_deref(), tpl_meta.accent_default);
    let title = cv
        .cv_name
        .clone()
        .or_else(|| cv.name.clone())
        .unwrap_or_else(|| "CV".to_string());
    let name = cv.name.clone().unwrap_or_default();
    let occ = cv.occupation.clone().unwrap_or_default();
    let contacts = parse_cv_information(cv.cv_information.as_deref());

    let mut col1: Vec<(String, Vec<CvSectionEntry>)> = Vec::new();
    let mut col2: Vec<(String, Vec<CvSectionEntry>)> = Vec::new();
    let mut sec_has_persian = false;
    for s in sections {
        let _ = (s.icon, s.order);
        let sname = s.name.unwrap_or_default();
        if contains_persian(&sname) {
            sec_has_persian = true;
        }
        let entries = parse_cv_section_entries(s.content.as_deref());
        if entries.iter().any(|e| contains_persian(&e.title) || contains_persian(&e.description)) {
            sec_has_persian = true;
        }
        if s.column == 1 {
            col1.push((sname, entries));
        } else {
            col2.push((sname, entries));
        }
    }

    let rtl = cv.direction == 2
        || user_default_rtl(uid).await
        || contains_persian(&name)
        || contains_persian(&occ)
        || sec_has_persian;

    let contact_title = cv
        .contact_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(if rtl { "اطلاعات تماس" } else { "Contact Information" });

    let back_href = format!("/{}", username);
    let html = render_cv_html(&CvRenderInput {
        template: cv.template,
        rtl,
        accent: &accent,
        title: &title,
        name: &name,
        occupation: &occ,
        contact_title,
        image_url: cv.image.as_deref(),
        back_href: Some(&back_href),
        contacts: &contacts,
        col1_sections: &col1,
        col2_sections: &col2,
    });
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
    let bs = load_tenant_bs(uid).await;
    let accent = color_css(bs.as_ref().and_then(|b| b.base_color.as_deref()), "0f766e");
    let appt_enabled = bs.as_ref().map(|b| b.appointment_enabled != 0).unwrap_or(true);
    let show_appt = appt_enabled && tenant_has_slots(uid).await;

    let default_lang = user_default_lang(uid).await;
    let rows = if let Some((lid, _)) = default_lang {
        db::query!(
            "SELECT id, title, CAST(content AS CHAR) AS content FROM user_blogs WHERE user_id = {uid} AND language_id = {lid} ORDER BY serial_number ASC, id DESC LIMIT 50"
        )
        .select_as::<TenantBlogRow>()
        .await?
    } else {
        db::query!(
            "SELECT id, title, CAST(content AS CHAR) AS content FROM user_blogs WHERE user_id = {uid} ORDER BY serial_number ASC, id DESC LIMIT 50"
        )
        .select_as::<TenantBlogRow>()
        .await?
    };

    let lang_rtl = default_lang.map(|(_, r)| r).unwrap_or(false);
    let rtl = lang_rtl
        || rows.iter().any(|b| {
            contains_persian(b.title.as_deref().unwrap_or(""))
                || contains_persian(b.content.as_deref().unwrap_or(""))
        });

    let mut cards = String::new();
    for b in &rows {
        let _ = b.id;
        let clean = strip_html_tags(&b.content.clone().unwrap_or_default());
        let excerpt: String = clean.chars().take(240).collect();
        cards.push_str(&format!(
            "<article class=\"card\"><h3>{}</h3><p>{}</p></article>",
            esc(&b.title.clone().unwrap_or_default()),
            esc(&excerpt),
        ));
    }
    if cards.is_empty() {
        cards.push_str(&format!(
            "<div class=\"card\"><p>{}</p></div>",
            if rtl { "هنوز مطلبی منتشر نشده است." } else { "No blog posts published yet." }
        ));
    }
    let appt_link = if show_appt {
        format!(
            "<a href=\"/{}/appointment\" class=\"cta\">{}</a>",
            esc(&username),
            if rtl { "رزرو نوبت" } else { "Book Appointment" }
        )
    } else {
        String::new()
    };
    let (p_lbl, s_lbl, pf_lbl, b_lbl, c_lbl) = if rtl {
        ("پروفایل", "خدمات", "نمونه‌کارها", "وبلاگ", "تماس")
    } else {
        ("Profile", "Services", "Portfolio", "Blogs", "Contact")
    };
    let html = format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{uname} — {b_lbl}</title>
{FONT_HEAD}
<style>:root{{--accent:{accent}}}*{{box-sizing:border-box}}body{{margin:0;font-family:'Vazirmatn',system-ui,sans-serif;background:#f8fafc;color:#0f172a;line-height:1.7}}.wrap{{max-width:860px;margin:0 auto;padding:28px 20px}}.subnav{{display:flex;flex-wrap:wrap;gap:8px;margin-bottom:22px}}.subnav a{{padding:7px 14px;border-radius:999px;border:1px solid #cbd5e1;background:#fff;color:#0f172a;text-decoration:none;font-size:13px;font-weight:600}}.subnav a.active,.subnav a.cta{{background:var(--accent);color:#fff;border-color:var(--accent)}}.card{{background:#fff;border:1px solid #e2e8f0;border-radius:14px;padding:18px;margin-bottom:14px;box-shadow:0 4px 14px rgba(15,23,42,.04)}}h3{{margin:0 0 8px;color:var(--accent)}}</style></head>
<body><main class="wrap"><nav class="subnav"><a href="/{uname}">{p_lbl}</a><a href="/{uname}/services">{s_lbl}</a><a href="/{uname}/portfolios">{pf_lbl}</a><a href="/{uname}/blogs" class="active">{b_lbl}</a><a href="/{uname}/contact">{c_lbl}</a>{appt_link}</nav><h1>{b_lbl}</h1>{cards}</main></body></html>"#,
        lang = if rtl { "fa" } else { "en" },
        dir = if rtl { "rtl" } else { "ltr" },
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
    let uid = u.id;
    let bs = load_tenant_bs(uid).await;
    let accent = color_css(bs.as_ref().and_then(|b| b.base_color.as_deref()), "0f766e");
    let appt_enabled = bs.as_ref().map(|b| b.appointment_enabled != 0).unwrap_or(true);
    let show_appt = appt_enabled && tenant_has_slots(uid).await;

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
    let name = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    );
    let rtl = user_default_rtl(uid).await || contains_persian(&name);
    let (p_lbl, s_lbl, pf_lbl, b_lbl, c_lbl) = if rtl {
        ("پروفایل", "خدمات", "نمونه‌کارها", "وبلاگ", "تماس")
    } else {
        ("Profile", "Services", "Portfolio", "Blogs", "Contact")
    };
    let (title_txt, l_name, l_email, l_subj, l_msg, l_btn) = if rtl {
        ("ارسال پیام به", "نام و نام خانوادگی *", "ایمیل *", "موضوع *", "متن پیام *", "ارسال پیام")
    } else {
        ("Contact", "Your Name *", "Email *", "Subject *", "Message *", "Send Message")
    };
    let appt_link = if show_appt {
        format!(
            "<a href=\"/{}/appointment\" class=\"cta\">{}</a>",
            esc(&username),
            if rtl { "رزرو نوبت" } else { "Book Appointment" }
        )
    } else {
        String::new()
    };

    let html = format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title_txt} {name}</title>
{FONT_HEAD}
<style>:root{{--accent:{accent}}}*{{box-sizing:border-box}}body{{margin:0;font-family:'Vazirmatn',system-ui,sans-serif;background:#f8fafc;color:#0f172a;line-height:1.7}}.wrap{{max-width:660px;margin:28px auto;padding:26px;background:#fff;border:1px solid #e2e8f0;border-radius:16px;box-shadow:0 8px 24px rgba(15,23,42,.05)}}.subnav{{display:flex;flex-wrap:wrap;gap:8px;margin-bottom:20px}}.subnav a{{padding:6px 13px;border-radius:999px;border:1px solid #cbd5e1;background:#fff;color:#0f172a;text-decoration:none;font-size:12.5px;font-weight:600}}.subnav a.active,.subnav a.cta{{background:var(--accent);color:#fff;border-color:var(--accent)}}label{{font-size:13px;font-weight:700}}input,textarea{{width:100%;padding:10px 12px;border:1px solid #cbd5e1;border-radius:10px;margin:6px 0 14px;font:inherit}}button{{background:var(--accent);color:#fff;border:0;padding:11px 22px;border-radius:10px;font:inherit;font-weight:700;cursor:pointer}}.ok{{background:#dcfce7;color:#166534;padding:10px 14px;border-radius:10px;margin-bottom:14px}}.err{{background:#fee2e2;color:#991b1b;padding:10px 14px;border-radius:10px;margin-bottom:14px}}</style></head>
<body><main class="wrap">
<nav class="subnav"><a href="/{uname}">{p_lbl}</a><a href="/{uname}/services">{s_lbl}</a><a href="/{uname}/portfolios">{pf_lbl}</a><a href="/{uname}/blogs">{b_lbl}</a><a href="/{uname}/contact" class="active">{c_lbl}</a>{appt_link}</nav>
<h1 style="margin:0 0 14px">{title_txt} {name}</h1>{alert}
<form method="post" action="/{uname}/contact">
<input type="hidden" name="_token" value="{csrf}">
<label>{l_name}</label><input name="fullname" required>
<label>{l_email}</label><input type="email" name="email" required>
<label>{l_subj}</label><input name="subject" required>
<label>{l_msg}</label><textarea name="message" rows="5" required></textarea>
<button type="submit">{l_btn}</button>
</form></main></body></html>"#,
        lang = if rtl { "fa" } else { "en" },
        dir = if rtl { "rtl" } else { "ltr" },
        name = esc(name.trim()),
        uname = esc(&username),
        csrf = esc(&csrf),
    );
    Ok(html_response(html))
}

/// `POST /{username}/contact` — stores validated message in `user_contact_messages`.
pub async fn contact_submit(
    session: Session,
    Params(username): Params<String>,
    request: Request,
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
        return Ok(Redirect::to(&format!("/{}/contact", username)).into_response());
    }
    if !helpers::is_valid_email(email) {
        session.flash("error", "Please enter a valid email address.");
        return Ok(Redirect::to(&format!("/{}/contact", username)).into_response());
    }
    let _ = db::query!(
        "INSERT INTO user_contact_messages (user_id, fullname, email, subject, message, created_at, updated_at) \
         VALUES ({uid}, {fullname}, {email}, {subject}, {message}, NOW(), NOW())"
    )
    .insert()
    .await;
    session.flash("success", "Message sent successfully!");
    Ok(Redirect::to(&format!("/{}/contact", username)).into_response())
}

// ---------------------------------------------------------------------------
// Unauthenticated Sample Preview Routes (`/preview/theme/{id}`, `/preview/vcard/{id}`, `/preview/cv/{id}`)
// ---------------------------------------------------------------------------

pub fn render_sample_theme_html(raw_id: &str) -> String {
    let meta = find_theme(Some(raw_id));
    let rtl = matches!(
        meta.id,
        "dr-clinic" | "beauty-studio" | "coach-mentor" | "tech-bento" | "bio-shop" | "pro-services" | "9" | "10" | "11" | "12"
    );

    if rtl {
        let (full_name, title, loc, clinic_addr, notes, skills, services, exps, testi, faqs) = match meta.category {
            "doctors" => (
                "دکتر سارا محمدی",
                "مطب تخصصی دندانپزشکی و زیبایی لبخند",
                "تهران، جردن",
                Some("تهران، بلوار ناهید شرقی، پلاک ۱۸، واحد ۴"),
                Some("ساعات پذیرش: شنبه تا چهارشنبه ۱۵ تا ۲۰ · دارای نوبت‌دهی آنلاین"),
                vec![("ایمپلنت دیجیتال", 96), ("لمینت سرامیکی", 94), ("درمان ریشه", 92)],
                vec![
                    ("معاینه و طرح درمان دیجیتال", "اسکن سه‌بعدی فک و ارائه برنامه کامل درمان."),
                    ("لمینت و اصلاح طرح لبخند", "طراحی طبیعی متناسب با فرم صورت با گارانتی کتبی."),
                    ("ایمپلنت فوری بدون درد", "استفاده از برندهای سوئیسی و کره‌ای با جراحی دقیق."),
                ],
                vec![("بورد تخصصی ترمیمی", "دانشگاه علوم پزشکی تهران", "۱۳۹۵", "اکنون")],
                vec![("مریم رضایی", "مراجعه‌کننده", "برخورد بسیار حرفه‌ای و محیط کاملاً استریل؛ نوبت‌دهی دقیقاً سر ساعت انجام شد.")],
                vec![("آیا نوبت‌دهی آنلاین رایگان است؟", "بله، رزرو نوبت از طریق صفحه نوبت‌دهی در کمتر از یک دقیقه انجام می‌شود.")],
            ),
            "beauty" => (
                "استودیو زیبایی ماهور",
                "سالن تخصصی رنگ، لایت، کراتین و میکاپ",
                "تهران، الهیه",
                Some("تهران، فرشته، خیابان مریم شرقی، ساختمان رز"),
                Some("ارائه خدمات VIP با رزرو وقت قبلی"),
                vec![("بالیاژ و آمبره", 98), ("کراتین و احیای مو", 95), ("میکاپ عروس", 97)],
                vec![
                    ("پکیج کامل بالیاژ و اولاپلکس", "اجرا با متریال ایتالیایی بدون آسیب به ساختار مو."),
                    ("ناخن و طراحی مینیمال", "ژلیش، کاشت ژل و مانیکور روسی با ابزار استریل."),
                    ("اکستنشن مژه کلاسیک و والیوم", "سبک، طبیعی و ماندگار متناسب با فرم چشم."),
                ],
                vec![("مدرک بین‌المللی گریم و رنگ", "آکادمی استانبول", "۱۳۹۸", "اکنون")],
                vec![("نگار کریمی", "مشتری ثابت", "رنگ مو دقیقاً همان چیزی شد که می‌خواستم و وقت‌شناسی سالن عالی بود.")],
                vec![("چند روز قبل باید نوبت رزرو کنم؟", "برای روزهای پایانی هفته حداقل ۳ روز زودتر نوبت خود را ثبت کنید.")],
            ),
            "coaches" => (
                "دکتر امیرحسین کاظمی",
                "روانشناس بالینی و کوچ توسعه فردی",
                "تهران و آنلاین",
                Some("تهران، یوسف‌آباد · برگزاری جلسات حضوری و آنلاین تصویری"),
                Some("کد نظام روانشناسی: ۱۲۴۸۹ · مدت هر جلسه ۵۰ دقیقه"),
                vec![("مشاوره فردی و اضطراب", 95), ("زوج‌درمانی", 92), ("کوچینگ شغلی", 94)],
                vec![
                    ("جلسه مشاوره فردی (۵۰ دقیقه)", "بررسی ریشه‌ای چالش‌ها و ارائه برنامه عملی هفتگی."),
                    ("کوچینگ مسیر شغلی و تصمیم‌گیری", "مناسب مدیران و متخصصان در حال تغییر مسیر."),
                ],
                vec![("دکتری روانشناسی بالینی", "دانشگاه تهران", "۱۳۹۶", "اکنون")],
                vec![("سهراب نوری", "مدیر محصول", "جلسات کاملاً ساختاریافته، بدون قضاوت و بسیار کاربردی بود.")],
                vec![("امکان برگزاری جلسه آنلاین وجود دارد؟", "بله، هنگام رزرو نوبت می‌توانید نوع جلسه آنلاین را انتخاب کنید.")],
            ),
            "tech" => (
                "آرش نادری",
                "مهندس نرم‌افزار ارشد و طراح سیستم (Rust & React)",
                "تهران / ریموت",
                None,
                Some("آماده پذیرش پروژه‌های معماری بک‌اند و توسعه محصول"),
                vec![("Rust & Axum", 95), ("TypeScript / React", 93), ("PostgreSQL & MariaDB", 90)],
                vec![
                    ("طراحی و پیاده‌سازی API پرسرعت", "سرویس‌های Rust و Go با تأخیر زیر ۱۰ میلی‌ثانیه."),
                    ("توسعه اپلیکیشن وب مدرن", "رابط کاربری واکنش‌گرا با تمرکز بر سرعت و سئو."),
                ],
                vec![("توسعه‌دهنده ارشد", "استودیو ابری پارس", "۱۴۰۰", "اکنون")],
                vec![("نیما شریفی", "بنیان‌گذار استارتاپ", "تحویل دقیق، کد تمیز و مستندسازی عالی.")],
                vec![],
            ),
            "commerce" => (
                "گالری چرم دست‌دوز راد",
                "فروشگاه آنلاین کیف و اکسسوری چرم طبیعی",
                "ارسال به سراسر ایران",
                Some("ضمانت اصالت چرم گاوی · ارسال فوری از تهران"),
                None,
                vec![("کیف دوشی و اداری", 97), ("اکسسوری هدیه", 95)],
                vec![
                    ("ست هدیه مدیران (کیف + جاکارتی)", "بسته‌بندی لوکس با امکان حک اسم دلخواه."),
                    ("کیف لپ‌تاپ چرم طبیعی", "مناسب لپ‌تاپ‌های ۱۴ و ۱۶ اینچ با آستر ضدآب."),
                    ("سفارش عمده سازمانی", "تولید اختصاصی با لوگوی برند شما."),
                ],
                vec![],
                vec![("پریسا جلالی", "خریدار", "کیفیت دوخت و بسته‌بندی فوق‌العاده بود.")],
                vec![("ارسال به شهرستان چند روز طول می‌کشد؟", "بین ۲ تا ۳ روز کاری با پست پیشتاز.")],
            ),
            _ => (
                "امیررضا شفیعی",
                "وکیل پایه یک دادگستری و مشاور حقوقی کسب‌وکارها",
                "تهران، ونک",
                Some("تهران، میدان ونک، برج نگار، طبقه ۷، واحد ۷۰۴"),
                Some("تنظیم قراردادهای تجاری، ملکی و استارتاپی با تعیین وقت قبلی"),
                vec![("قراردادهای تجاری و ملکی", 96), ("دعاوی حقوقی و ثبتی", 94)],
                vec![
                    ("تنظیم و بازبینی قرارداد", "پیشگیری از ریسک‌های حقوقی در معاملات کلان و ملکی."),
                    ("مشاوره حضوری و تلفنی پرونده", "بررسی دقیق مدارک و ارائه راهکار قانونی."),
                ],
                vec![("عضو کانون وکلای دادگستری مرکز", "پروانه پایه یک", "۱۳۹۴", "اکنون")],
                vec![("شرکت ساختمانی افق", "کارفرما", "دقت نظر بالا و پیگیری منظم پرونده‌ها.")],
                vec![],
            ),
        };
        let s_pairs: Vec<(String, i64)> = skills.into_iter().map(|(a, b)| (a.to_string(), b)).collect();
        let srv_pairs: Vec<(String, String)> = services.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let exp_tuples: Vec<(String, String, String, String)> = exps.into_iter().map(|(a, b, c, d)| (a.to_string(), b.to_string(), c.to_string(), d.to_string())).collect();
        let testi_tuples: Vec<(String, String, String)> = testi.into_iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect();
        let faq_tuples: Vec<(String, String)> = faqs.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let socials = vec![
            ("fab fa-instagram".to_string(), "https://instagram.com".to_string()),
            ("fab fa-telegram".to_string(), "https://t.me".to_string()),
            ("fab fa-whatsapp".to_string(), "https://wa.me".to_string()),
        ];
        return render_profile_html(&ProfileRenderData {
            username: "preview",
            full_name,
            site_title: title,
            loc,
            photo_url: None,
            theme_id: meta.id,
            accent: meta.accent_default,
            rtl: true,
            show_appointment: false,
            clinic_address: clinic_addr,
            appointment_notes: notes,
            skills: &s_pairs,
            services: &srv_pairs,
            portfolios: &[],
            exps: &exp_tuples,
            testimonials: &testi_tuples,
            socials: &socials,
            faqs: &faq_tuples,
            meta_desc: meta.description_fa,
            meta_kw: "",
            geo_desc: meta.description_fa,
            canonical: "/preview/theme",
            badges_html: "",
        });
    }

    let skills = vec![
        ("Product Strategy".to_string(), 94),
        ("UI/UX Architecture".to_string(), 92),
        ("Full-Stack Engineering".to_string(), 89),
    ];
    let services = vec![
        ("Brand & Web Architecture".to_string(), "Clean, responsive digital presence crafted for conversion.".to_string()),
        ("Technical Advisory".to_string(), "Scalable architecture reviews and performance audits.".to_string()),
    ];
    let exps = vec![
        ("Principal Designer & Engineer".to_string(), "Studio Horizon".to_string(), "2022".to_string(), "Present".to_string()),
    ];
    let socials = vec![
        ("fab fa-linkedin".to_string(), "https://linkedin.com".to_string()),
        ("fab fa-github".to_string(), "https://github.com".to_string()),
    ];
    render_profile_html(&ProfileRenderData {
        username: "preview",
        full_name: "Alex Morgan",
        site_title: meta.label,
        loc: "Tehran · Remote",
        photo_url: None,
        theme_id: meta.id,
        accent: meta.accent_default,
        rtl: false,
        show_appointment: false,
        clinic_address: None,
        appointment_notes: None,
        skills: &skills,
        services: &services,
        portfolios: &[],
        exps: &exps,
        testimonials: &[],
        socials: &socials,
        faqs: &[],
        meta_desc: meta.label,
        meta_kw: "",
        geo_desc: meta.label,
        canonical: "/preview/theme",
        badges_html: "",
    })
}

pub fn render_sample_vcard_html(id: i64) -> String {
    let meta = find_vcard_template(id);
    let rtl = meta.id >= 11;
    if rtl {
        let (name, occ, comp, phone, email, addr, intro, srv) = match meta.id {
            11 => (
                "دکتر کیانوش رستمی",
                "متخصص قلب و عروق",
                "کلینیک تخصصی بهار",
                "09123456789",
                "clinic@example.ir",
                "تهران، خیابان ولیعصر، روبه‌روی پارک ساعی",
                "معاینه تخصصی قلب، اکوکاردیوگرافی و نوار قلب با امکان رزرو نوبت آنلاین.",
                vec![("اکوکاردیوگرافی داپلر".to_string(), "بررسی دقیق عملکرد قلب با دستگاه پیشرفته".to_string(), None)],
            ),
            12 => (
                "سالن زیبایی گلناز",
                "میکاپ، رنگ و لایت تخصصی",
                "شعبه فرشته",
                "09129876543",
                "salon@example.ir",
                "تهران، فرشته، خیابان بوسنی",
                "ارائه خدمات زیبایی عروس، بالیاژ و مراقبت مو با وقت قبلی.",
                vec![("بالیاژ و کراتین احیا".to_string(), "تضمین سلامت و درخشندگی مو".to_string(), None)],
            ),
            13 => (
                "دکتر مهسا امیری",
                "روانشناس و مشاور خانواده",
                "مرکز مشاوره آرامش",
                "09121112233",
                "coach@example.ir",
                "تهران، شهرک غرب · جلسات آنلاین",
                "مشاوره فردی، اضطراب و زوج‌درمانی به صورت حضوری و آنلاین.",
                vec![("جلسه مشاوره ۵۰ دقیقه‌ای".to_string(), "حضوری یا تماس تصویری".to_string(), None)],
            ),
            14 => (
                "پارسا توسلی",
                "مهندس نرم‌افزار و طراح محصول",
                "فریلنسر ارشد",
                "09124445566",
                "dev@example.ir",
                "تهران / دورکاری",
                "طراحی و توسعه سامانه‌های وب با Rust، React و معماری ابری.",
                vec![("توسعه MVP و API".to_string(), "کدنویسی تمیز و مقیاس‌پذیر".to_string(), None)],
            ),
            15 => (
                "بوتیک آوا",
                "فروشگاه پوشاک و اکسسوری",
                "ارسال فوری به سراسر کشور",
                "09127778899",
                "shop@example.ir",
                "اینستاگرام و تلگرام",
                "جدیدترین کلکسیون پوشاک روز با ضمانت تعویض و ارسال سریع.",
                vec![("سفارش مستقیم از تلگرام و واتساپ".to_string(), "پاسخگویی ۹ تا ۲۲".to_string(), None)],
            ),
            _ => (
                "محسن فرهادی",
                "وکیل پایه یک و مشاور املاک",
                "دفتر حقوقی و سرمایه‌گذاری پارس",
                "09125556677",
                "legal@example.ir",
                "تهران، سعادت‌آباد، میدان کاج",
                "مشاوره حقوقی، تنظیم مبایعه‌نامه و قراردادهای مشارکت در ساخت.",
                vec![("تنظیم قرارداد ملکی".to_string(), "بررسی اسناد و استعلام کامل".to_string(), None)],
            ),
        };
        let info = vec![
            VcardInfoItem { label: "اینستاگرام".to_string(), value: "https://instagram.com".to_string(), color: "e11d48".to_string(), is_link: true },
            VcardInfoItem { label: "تلگرام".to_string(), value: "https://t.me".to_string(), color: "0284c7".to_string(), is_link: true },
        ];
        return render_vcard_html(&VcardRenderInput {
            template: meta.id,
            rtl: true,
            accent: meta.accent_default,
            name,
            occupation: occ,
            company: comp,
            email,
            phone,
            address: addr,
            website_url: "https://proresume.ir",
            introduction: intro,
            about: "",
            profile_image_url: None,
            cover_image_url: None,
            vcf_href: "#",
            appointment_href: None,
            info_items: &info,
            services: &srv,
            projects: &[],
            testimonials: &[],
        });
    }

    let info = vec![
        VcardInfoItem { label: "LinkedIn".to_string(), value: "https://linkedin.com".to_string(), color: "0284c7".to_string(), is_link: true },
        VcardInfoItem { label: "GitHub".to_string(), value: "https://github.com".to_string(), color: "0f172a".to_string(), is_link: true },
    ];
    let srv = vec![("Digital Consulting".to_string(), "Product strategy & UX architecture.".to_string(), None)];
    render_vcard_html(&VcardRenderInput {
        template: meta.id,
        rtl: false,
        accent: meta.accent_default,
        name: "Daniel Mercer",
        occupation: meta.label,
        company: "Horizon Digital Studio",
        email: "hello@example.com",
        phone: "+1 555 234 8910",
        address: "Tehran · Remote",
        website_url: "https://example.com",
        introduction: "Modern digital business card with one-tap call, WhatsApp, vCard download, and QR sharing.",
        about: "",
        profile_image_url: None,
        cover_image_url: None,
        vcf_href: "#",
        appointment_href: None,
        info_items: &info,
        services: &srv,
        projects: &[],
        testimonials: &[],
    })
}

pub fn render_sample_cv_html(id: i64) -> String {
    let meta = find_cv_template(id);
    let rtl = meta.id >= 3;
    if rtl {
        let (name, occ, sec1, sec2) = match meta.id {
            3 => (
                "دکتر نرگس حسینی",
                "پزشک متخصص داخلی و گوارش",
                vec![(
                    "مهارت‌های بالینی".to_string(),
                    vec![CvSectionEntry {
                        left_border: "0".to_string(),
                        duration: String::new(),
                        title: "آندوسکوپی و مراقبت ویژه".to_string(),
                        subtitle: String::new(),
                        description: "تسلط کامل بر تشخیص بیماری‌های گوارشی و مدیریت بیماران بستری".to_string(),
                    }],
                )],
                vec![
                    (
                        "سوابق بیمارستانی".to_string(),
                        vec![CvSectionEntry {
                            left_border: "1".to_string(),
                            duration: "۱۳۹۸ - اکنون".to_string(),
                            title: "پزشک معالج بخش داخلی".to_string(),
                            subtitle: "بیمارستان تخصصی لاله".to_string(),
                            description: "ویزیت تخصصی بیماران، مشاوره‌های بیمارستانی و چاپ ۶ مقاله علمی".to_string(),
                        }],
                    ),
                    (
                        "تحصیلات".to_string(),
                        vec![CvSectionEntry {
                            left_border: "1".to_string(),
                            duration: "۱۳۹۳ - ۱۳۹۷".to_string(),
                            title: "بورد تخصصی داخلی".to_string(),
                            subtitle: "دانشگاه علوم پزشکی شهید بهشتی".to_string(),
                            description: "رتبه برتر آزمون بورد تخصصی".to_string(),
                        }],
                    ),
                ],
            ),
            6 => (
                "کیوان صادقی",
                "مهندس ارشد نرم‌افزار (Rust & Cloud)",
                vec![(
                    "مهارت‌های فنی".to_string(),
                    vec![CvSectionEntry {
                        left_border: "0".to_string(),
                        duration: String::new(),
                        title: "Rust · Go · TypeScript · MariaDB".to_string(),
                        subtitle: String::new(),
                        description: "طراحی سرویس‌های پرترافیک، Docker و بهینه‌سازی کوئری‌ها".to_string(),
                    }],
                )],
                vec![(
                    "تجربه کاری".to_string(),
                    vec![CvSectionEntry {
                        left_border: "1".to_string(),
                        duration: "۱۴۰۰ - اکنون".to_string(),
                        title: "معمار نرم‌افزار".to_string(),
                        subtitle: "فناوری ابری ایران".to_string(),
                        description: "مهاجرت سرویس‌های پرداخت به Rust و کاهش ۷۰ درصدی مصرف حافظه".to_string(),
                    }],
                )],
            ),
            _ => (
                "فرهاد اکبری",
                meta.name_fa,
                vec![(
                    "تخصص‌های کلیدی".to_string(),
                    vec![CvSectionEntry {
                        left_border: "0".to_string(),
                        duration: String::new(),
                        title: meta.name_fa.to_string(),
                        subtitle: String::new(),
                        description: meta.description_fa.to_string(),
                    }],
                )],
                vec![(
                    "سوابق حرفه‌ای".to_string(),
                    vec![CvSectionEntry {
                        left_border: "1".to_string(),
                        duration: "۱۳۹۹ - ۱۴۰۵".to_string(),
                        title: "مدیر و مشاور ارشد".to_string(),
                        subtitle: "مجموعه تخصصی تهران".to_string(),
                        description: "ارائه خدمات حرفه‌ای با بالاترین استاندارد کیفی و رضایت مشتریان".to_string(),
                    }],
                )],
            ),
        };
        let contacts = vec![
            CvInfoItem { color: "0f766e".to_string(), content: "09123456789".to_string() },
            CvInfoItem { color: "2563eb".to_string(), content: "resume@example.ir".to_string() },
            CvInfoItem { color: "d97706".to_string(), content: "تهران، ایران".to_string() },
        ];
        return render_cv_html(&CvRenderInput {
            template: meta.id,
            rtl: true,
            accent: meta.accent_default,
            title: meta.name_fa,
            name,
            occupation: occ,
            contact_title: "اطلاعات تماس",
            image_url: None,
            back_href: None,
            contacts: &contacts,
            col1_sections: &sec1,
            col2_sections: &sec2,
        });
    }

    let contacts = vec![
        CvInfoItem { color: "2563eb".to_string(), content: "+1 555 019 2834".to_string() },
        CvInfoItem { color: "0f766e".to_string(), content: "alex.mercer@example.com".to_string() },
        CvInfoItem { color: "64748b".to_string(), content: "Tehran · Remote".to_string() },
    ];
    let col1 = vec![(
        "Core Skills".to_string(),
        vec![CvSectionEntry {
            left_border: "0".to_string(),
            duration: String::new(),
            title: "Architecture & Product".to_string(),
            subtitle: String::new(),
            description: "Systems design, Rust/Axum backends, React interfaces, SQL optimization.".to_string(),
        }],
    )];
    let col2 = vec![
        (
            "Experience".to_string(),
            vec![CvSectionEntry {
                left_border: "1".to_string(),
                duration: "2021 - Present".to_string(),
                title: "Principal Software Engineer".to_string(),
                subtitle: "Horizon Labs".to_string(),
                description: "Led high-throughput SaaS platform migration with zero-downtime deployment.".to_string(),
            }],
        ),
        (
            "Education".to_string(),
            vec![CvSectionEntry {
                left_border: "1".to_string(),
                duration: "2015 - 2019".to_string(),
                title: "B.Sc. Computer Engineering".to_string(),
                subtitle: "University of Tehran".to_string(),
                description: "Graduated with honors in distributed systems.".to_string(),
            }],
        ),
    ];
    render_cv_html(&CvRenderInput {
        template: meta.id,
        rtl: false,
        accent: meta.accent_default,
        title: meta.label,
        name: "Alex Mercer",
        occupation: meta.label,
        contact_title: "Contact Information",
        image_url: None,
        back_href: None,
        contacts: &contacts,
        col1_sections: &col1,
        col2_sections: &col2,
    })
}

/// `GET /preview/theme/{id}` — unauthenticated sample microsite preview.
#[allow(dead_code)]
pub async fn preview_theme(Params(id): Params<String>) -> laravel::Result<Response> {
    Ok(html_response(render_sample_theme_html(&id)))
}

/// `GET /preview/vcard/{id}` — unauthenticated sample vCard preview.
#[allow(dead_code)]
pub async fn preview_vcard(Params(id): Params<i64>) -> laravel::Result<Response> {
    Ok(html_response(render_sample_vcard_html(id)))
}

/// `GET /preview/cv/{id}` — unauthenticated sample CV preview.
#[allow(dead_code)]
pub async fn preview_cv(Params(id): Params<i64>) -> laravel::Result<Response> {
    Ok(html_response(render_sample_cv_html(id)))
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
        assert!(is_reserved_slug("sw.js"));
        assert!(is_reserved_slug("balepay"));
        assert!(is_reserved_slug("card-to-card"));
        assert!(is_reserved_slug("nowpayments"));
        assert!(is_reserved_slug("preview"));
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

    #[test]
    fn strip_html_tags_removes_markup_and_decodes_entities() {
        let clean = strip_html_tags("<p>Hello <strong>World</strong> &amp; &nbsp;Iran!</p>");
        assert_eq!(clean, "Hello World & Iran!");
    }

    #[test]
    fn parse_cv_section_entries_supports_json_and_plain_text() {
        let json_raw = r#"[{"left_border":"1","duration":"1400-1405","title":"جراح","subtitle":"بیمارستان","description":"بخش قلب"}]"#;
        let parsed = parse_cv_section_entries(Some(json_raw));
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].left_border, "1");
        assert_eq!(parsed[0].title, "جراح");

        let plain = parse_cv_section_entries(Some("Plain text summary <br> line 2"));
        assert_eq!(plain.len(), 1);
        assert_eq!(plain[0].left_border, "0");
        assert_eq!(plain[0].description, "Plain text summary line 2");
    }

    #[test]
    fn vcf_and_sample_previews_render_cleanly() {
        let vcf = build_vcf_payload("دکتر سارا", "دندانپزشک", "کلینیک بهار", "۰۹۱۲۳۴۵۶۷۸۹", "s@ex.ir", "تهران", "https://ex.ir", "نوبت آنلاین");
        assert!(vcf.starts_with("BEGIN:VCARD"));
        assert!(vcf.contains("TEL;TYPE=CELL,VOICE:09123456789"));
        assert!(vcf.ends_with("END:VCARD"));

        let theme_html = render_sample_theme_html("dr-clinic");
        assert!(theme_html.contains("dir=\"rtl\""));
        assert!(theme_html.contains("Vazirmatn"));

        let vcard_html = render_sample_vcard_html(14);
        assert!(vcard_html.contains("dir=\"rtl\""));

        let cv_html = render_sample_cv_html(3);
        assert!(cv_html.contains("dir=\"rtl\""));
        assert!(cv_html.contains("window.print()"));
    }

    #[test]
    fn vcard_strips_wysiwyg_html_and_falls_back_on_missing_local_assets() {
        let srv = vec![("Consult".to_string(), "<p>Deep <b>care</b></p>".to_string(), None)];
        let prj = vec![("Case".to_string(), "<div>Work<br/>plan</div>".to_string(), None)];
        let testi = vec![("Ali".to_string(), 5, "<span style=\"color:red\">Great!</span>".to_string())];
        let html = render_vcard_html(&VcardRenderInput {
            template: 10,
            rtl: false,
            accent: "#0284c7",
            name: "Rabiot Test",
            occupation: "Engineer",
            company: "Acme",
            email: "a@b.com",
            phone: "09120000000",
            address: "Tehran",
            website_url: "https://example.com",
            introduction: "<div>Intro<br />text</div>",
            about: "<div style=\"text-align:justify;\">Hello<br /></div>",
            profile_image_url: Some("nonexistent_avatar_12345.jpg"),
            cover_image_url: Some("nonexistent_cover_12345.jpg"),
            vcf_href: "/Rabiot/vcard/10/vcf",
            appointment_href: None,
            info_items: &[],
            services: &srv,
            projects: &prj,
            testimonials: &testi,
        });
        assert!(!html.contains("&lt;div"));
        assert!(!html.contains("&lt;p"));
        assert!(!html.contains("&lt;span"));
        assert!(html.contains("Hello"));
        assert!(html.contains("Intro text"));
        assert!(html.contains("Deep care"));
        assert!(html.contains("Work plan"));
        assert!(html.contains("Great!"));
        assert!(html.contains("class=\"vc-initials\""));
        assert!(!html.contains("nonexistent_avatar_12345.jpg"));
        assert!(!html.contains("nonexistent_cover_12345.jpg"));

        // External avatar URL renders img with onerror fallback
        let ext_html = render_vcard_html(&VcardRenderInput {
            template: 1,
            rtl: false,
            accent: "#2563eb",
            name: "Jane Doe",
            occupation: "",
            company: "",
            email: "",
            phone: "",
            address: "",
            website_url: "",
            introduction: "",
            about: "",
            profile_image_url: Some("https://example.com/avatar.png"),
            cover_image_url: None,
            vcf_href: "#",
            appointment_href: None,
            info_items: &[],
            services: &[],
            projects: &[],
            testimonials: &[],
        });
        assert!(ext_html.contains("src=\"https://example.com/avatar.png\""));
        assert!(ext_html.contains("onerror="));
    }

    #[test]
    fn profile_and_cv_fall_back_when_local_avatar_missing() {
        let p_html = render_profile_html(&ProfileRenderData {
            username: "tester",
            full_name: "Sara Lee",
            site_title: "Sara Lee",
            loc: "Tehran",
            photo_url: Some("missing_photo_98765.jpg"),
            theme_id: "light",
            accent: "#007bff",
            rtl: false,
            show_appointment: true,
            clinic_address: None,
            appointment_notes: None,
            skills: &[],
            services: &[],
            portfolios: &[],
            exps: &[],
            testimonials: &[],
            socials: &[],
            faqs: &[],
            meta_desc: "",
            meta_kw: "",
            geo_desc: "",
            canonical: "/tester",
            badges_html: "",
        });
        assert!(p_html.contains("class=\"avatar-fallback\""));
        assert!(!p_html.contains("missing_photo_98765.jpg"));

        let c_html = render_cv_html(&CvRenderInput {
            template: 1,
            rtl: false,
            accent: "#2563eb",
            title: "CV",
            name: "Sara Lee",
            occupation: "Engineer",
            contact_title: "Contact",
            image_url: Some("missing_cv_98765.jpg"),
            back_href: None,
            contacts: &[],
            col1_sections: &[],
            col2_sections: &[],
        });
        assert!(c_html.contains("class=\"cv-initials\""));
        assert!(!c_html.contains("missing_cv_98765.jpg"));
    }
}
