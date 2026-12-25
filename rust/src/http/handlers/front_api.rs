//! JSON mirror of FrontApiController.php (all `/api/front/*` endpoints).

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Json, Redirect, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::config::site::Site;
use crate::http::handlers::misc;
use crate::support::helpers;
use crate::support::i18n;
use crate::support::jalali;
use crate::support::mail;
use crate::support::rows::*;
use crate::support::themes::{CV_TEMPLATES, PROFILE_THEMES, THEME_CATEGORIES, VCARD_TEMPLATES};

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

struct Settings {
    bs: BasicSettingRow,
    be: BasicExtendedRow,
    lang: LanguageRow,
    langs: Vec<LanguageRow>,
}

fn tr(lang: &LanguageRow, key: &str) -> String {
    i18n::trans(lang.code.as_deref().unwrap_or("en"), key)
}

async fn load_settings(session: &Session) -> laravel::Result<Settings> {
    let selected: Option<LanguageRow> = if let Some(code) = session.get::<String>("lang") {
        db::query!("SELECT id, name, code, is_default, rtl FROM languages WHERE code = {code} LIMIT 1")
            .select_one_as::<LanguageRow>()
            .await?
    } else {
        None
    };
    let lang = match selected {
        Some(l) => l,
        None => db::query!(
            "SELECT id, name, code, is_default, rtl FROM languages WHERE is_default = 1 LIMIT 1"
        )
        .select_one_as::<LanguageRow>()
        .await?
        .or_abort(500)?,
    };
    let langs = db::query!("SELECT id, name, code, is_default, rtl FROM languages ORDER BY id")
        .select_as::<LanguageRow>()
        .await?;
    let lang_id = lang.id;
    let bs = match db::query!(
        "SELECT id, website_title, logo, footer_logo, favicon, breadcrumb, base_color, preloader_status, preloader, footer_text, top_footer_section, useful_links_title, newsletter_title, newsletter_subtitle, CAST(copyright_text AS CHAR) AS copyright_text, copyright_section, watermark_status, watermark_text, watermark_url, watermark_image, enamad_status, enamad_site_id, enamad_code, enamad_logo_type, user_registraion_status, user_registration_deactive_img, user_registration_deactive_text, is_recaptcha, google_recaptcha_site_key, is_whatsapp, whatsapp_number, whatsapp_header_title, whatsapp_popup_message, whatsapp_popup, is_tawkto, tawk_to_script, is_disqus, disqus_shortname, contact_text, intro_section, intro_main_image, intro_title, intro_subtitle, CAST(intro_text AS CHAR) AS intro_text, feature_section, feature_title, process_section, work_process_title, work_process_subtitle, templates_section, preview_templates_title, preview_templates_subtitle, featured_users_section, featured_users_title, featured_users_subtitle, pricing_section, pricing_title, pricing_subtitle, testimonial_section, testimonial_title, testimonial_subtitle, news_section, blog_title, blog_subtitle, partners_section FROM basic_settings WHERE language_id = {lang_id} LIMIT 1"
    )
    .select_one_as::<BasicSettingRow>()
    .await?
    {
        Some(row) => row,
        None => db::query!(
            "SELECT id, website_title, logo, footer_logo, favicon, breadcrumb, base_color, preloader_status, preloader, footer_text, top_footer_section, useful_links_title, newsletter_title, newsletter_subtitle, CAST(copyright_text AS CHAR) AS copyright_text, copyright_section, watermark_status, watermark_text, watermark_url, watermark_image, enamad_status, enamad_site_id, enamad_code, enamad_logo_type, user_registraion_status, user_registration_deactive_img, user_registration_deactive_text, is_recaptcha, google_recaptcha_site_key, is_whatsapp, whatsapp_number, whatsapp_header_title, whatsapp_popup_message, whatsapp_popup, is_tawkto, tawk_to_script, is_disqus, disqus_shortname, contact_text, intro_section, intro_main_image, intro_title, intro_subtitle, CAST(intro_text AS CHAR) AS intro_text, feature_section, feature_title, process_section, work_process_title, work_process_subtitle, templates_section, preview_templates_title, preview_templates_subtitle, featured_users_section, featured_users_title, featured_users_subtitle, pricing_section, pricing_title, pricing_subtitle, testimonial_section, testimonial_title, testimonial_subtitle, news_section, blog_title, blog_subtitle, partners_section FROM basic_settings ORDER BY id ASC LIMIT 1"
        )
        .select_one_as::<BasicSettingRow>()
        .await?
        .or_abort(500)?,
    };
    let be = match db::query!(
        "SELECT id, language_id, cookie_alert_status, CAST(base_currency_symbol AS CHAR) AS base_currency_symbol, base_currency_symbol_position, hero_section_title, hero_section_text, hero_section_button_text, hero_section_button_url, hero_section_video_url, hero_img, CAST(contact_addresses AS CHAR) AS contact_addresses, CAST(contact_numbers AS CHAR) AS contact_numbers, CAST(contact_mails AS CHAR) AS contact_mails, CAST(package_features AS CHAR) AS package_features, CAST(to_mail AS CHAR) AS to_mail FROM basic_extendeds WHERE language_id = {lang_id} LIMIT 1"
    )
    .select_one_as::<BasicExtendedRow>()
    .await?
    {
        Some(row) => row,
        None => db::query!(
            "SELECT id, language_id, cookie_alert_status, CAST(base_currency_symbol AS CHAR) AS base_currency_symbol, base_currency_symbol_position, hero_section_title, hero_section_text, hero_section_button_text, hero_section_button_url, hero_section_video_url, hero_img, CAST(contact_addresses AS CHAR) AS contact_addresses, CAST(contact_numbers AS CHAR) AS contact_numbers, CAST(contact_mails AS CHAR) AS contact_mails, CAST(package_features AS CHAR) AS package_features, CAST(to_mail AS CHAR) AS to_mail FROM basic_extendeds ORDER BY id ASC LIMIT 1"
        )
        .select_one_as::<BasicExtendedRow>()
        .await?
        .or_abort(500)?,
    };
    Ok(Settings {
        bs,
        be,
        lang,
        langs,
    })
}

async fn seo_for(lang_id: i64) -> laravel::Result<Option<SeoRow>> {
    db::query!("SELECT * FROM seos WHERE language_id = {lang_id} LIMIT 1")
        .select_one_as::<SeoRow>()
        .await
}

async fn seo_by_raw_lang(raw: &str) -> laravel::Result<Option<SeoRow>> {
    db::query!("SELECT * FROM seos WHERE language_id = {raw} LIMIT 1")
        .select_one_as::<SeoRow>()
        .await
}

async fn currency_for(st: &Settings) -> laravel::Result<(String, String)> {
    let lang_id = st.lang.id;
    if let Some(c) = db::query!(
        "SELECT CAST(base_currency_symbol AS CHAR) AS base_currency_symbol, base_currency_symbol_position FROM basic_extendeds WHERE language_id = {lang_id} LIMIT 1"
    )
    .select_one_as::<CurrencyRow>()
    .await?
    {
        return Ok((
            c.base_currency_symbol.unwrap_or_default(),
            c.base_currency_symbol_position.unwrap_or_default(),
        ));
    }
    Ok((
        st.be.base_currency_symbol.clone().unwrap_or_default(),
        st.be.base_currency_symbol_position.clone().unwrap_or_default(),
    ))
}

fn format_price(price: f64, symbol: &str, position: &str) -> String {
    let amount = if price.fract() == 0.0 {
        format!("{}", price as i64)
    } else {
        format!("{}", price)
    };
    if position == "left" {
        format!("{}{}", symbol, amount)
    } else {
        format!("{}{}", amount, symbol)
    }
}

async fn terms_list() -> laravel::Result<Vec<&'static str>> {
    let mut out = Vec::new();
    let monthly = db::query!(
        "SELECT COUNT(*) FROM packages WHERE status = '1' AND term = 'monthly'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if monthly > 0 {
        out.push("Monthly");
    }
    let yearly = db::query!(
        "SELECT COUNT(*) FROM packages WHERE status = '1' AND term = 'yearly'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if yearly > 0 {
        out.push("Yearly");
    }
    let lifetime = db::query!(
        "SELECT COUNT(*) FROM packages WHERE status = '1' AND term = 'lifetime'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if lifetime > 0 {
        out.push("Lifetime");
    }
    Ok(out)
}

fn count_note(v: Option<i64>) -> String {
    match v {
        None | Some(0) => String::new(),
        Some(999999) => "unlimited".to_string(),
        Some(n) => format!("({})", n),
    }
}

fn spaced_note(v: Option<i64>) -> String {
    match v {
        None | Some(0) => String::new(),
        Some(999999) => "unlimited".to_string(),
        Some(n) => format!(" ({})", n),
    }
}

fn map_package_feature_items(
    p: &PackageRow,
    all_pfeatures: &[String],
    has: &dyn Fn(&str) -> bool,
) -> Vec<Value> {
    let themes = p
        .themes
        .as_deref()
        .and_then(|t| serde_json::from_str::<Value>(t).ok())
        .map(|v| v.as_array().map(|a| a.len()).unwrap_or(0))
        .unwrap_or(0);

    let mut items: Vec<Value> = Vec::new();
    let themes_note = if themes > 0 {
        format!("({})", themes)
    } else {
        String::new()
    };
    items.push(json!({"key": "Themes", "checked": themes > 0, "note": themes_note}));

    for feature in all_pfeatures {
        let key = feature.as_str();
        match key {
            "vCard" => items.push(json!({"key": "vCard", "checked": has(key) && p.number_of_vcards.unwrap_or(0) > 0, "note": count_note(p.number_of_vcards)})),
            "Blog" => {
                items.push(json!({"key": "Blog", "checked": has(key) && p.number_of_blogs.unwrap_or(0) > 0, "note": count_note(p.number_of_blogs)}));
                items.push(json!({"key": "Blog Category", "checked": p.number_of_blog_categories.unwrap_or(0) != 0, "note": spaced_note(p.number_of_blog_categories)}));
            }
            "Portfolio" => {
                items.push(json!({"key": "Portfolio", "checked": has(key) && p.number_of_portfolios.unwrap_or(0) > 0, "note": count_note(p.number_of_portfolios)}));
                items.push(json!({"key": "Portfolio Category", "checked": p.number_of_portfolio_categories.unwrap_or(0) != 0, "note": spaced_note(p.number_of_portfolio_categories)}));
            }
            "Service" => items.push(json!({"key": "Service", "checked": has(key) && p.number_of_services.unwrap_or(0) > 0, "note": count_note(p.number_of_services)})),
            "Skill" => items.push(json!({"key": "Skill", "checked": has(key) && p.number_of_skills.unwrap_or(0) > 0, "note": count_note(p.number_of_skills)})),
            "Experience" => items.push(json!({"key": "Experience", "checked": has(key) && p.number_of_job_expriences.unwrap_or(0) > 0, "note": count_note(p.number_of_job_expriences)})),
            "Custom Domain" | "Subdomain" | "QR Builder" | "Online CV & Export"
            | "Follow/Unfollow" | "Achievements" | "Testimonial" | "Appointment"
            | "Google Analytics" | "Disqus" | "WhatsApp" | "Facebook Pixel" | "Tawk.to" => {
                items.push(json!({"key": key, "checked": has(key), "note": ""}));
            }
            _ => {}
        }
    }

    items.push(json!({"key": "Languages", "checked": p.number_of_languages.unwrap_or(0) > 0, "note": spaced_note(p.number_of_languages)}));
    items.push(json!({"key": "Education", "checked": p.number_of_education.unwrap_or(0) > 0, "note": spaced_note(p.number_of_education)}));
    items
}

async fn all_packages(st: &Settings, site: &Site) -> laravel::Result<Vec<Value>> {
    let (symbol, position) = currency_for(st).await?;
    let all_pfeatures = helpers::json_array(st.be.package_features.as_deref());
    let rows = db::query!(
        "SELECT id, title, price, term, featured, is_trial, trial_days, status, CAST(features AS CHAR) AS features, number_of_vcards, number_of_blogs, number_of_blog_categories, number_of_services, number_of_skills, number_of_portfolios, number_of_portfolio_categories, number_of_languages, number_of_job_expriences, number_of_education, CAST(themes AS CHAR) AS themes FROM packages WHERE status = '1' ORDER BY id"
    )
    .select_as::<PackageRow>()
    .await?;

    let base = site.base_url();
    let mut out = Vec::new();
    for p in rows {
        let p_features = helpers::json_array(p.features.as_deref());
        let has = |key: &str| p_features.iter().any(|f| f == key);
        let items = map_package_feature_items(&p, &all_pfeatures, &has);

        let trial = p.is_trial.as_deref() == Some("1") && p.price != 0.0;
        let price = if p.price == 0.0 {
            Value::Null
        } else {
            Value::String(format_price(p.price, &symbol, &position))
        };
        out.push(json!({
            "id": p.id,
            "title": tr(&st.lang, p.title.as_deref().unwrap_or("")),
            "term": tr(&st.lang, p.term.as_deref().unwrap_or("")),
            "term_raw": p.term,
            "price": price,
            "trial": trial,
            "trial_days": p.trial_days,
            "items": items,
            "url": format!("{}/registration/step-1/regular/{}", base, p.id),
            "trial_url": if trial { Value::String(format!("{}/registration/step-1/trial/{}", base, p.id)) } else { Value::Null },
        }));
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct FrontBlogCardRow {
    id: i64,
    slug: Option<String>,
    title: Option<String>,
    cat_id: Option<i64>,
    cat_name: Option<String>,
    main_image: Option<String>,
    created_label: Option<String>,
    iso_date: Option<String>,
}

fn format_blog_date(lang_code: Option<&str>, iso_date: Option<&str>, created_label: Option<&str>) -> String {
    if lang_code == Some("fa") {
        if let Some(jalali_str) = iso_date.and_then(jalali::format_jalali_long_fa) {
            return jalali_str;
        }
    }
    created_label.unwrap_or_default().to_string()
}

async fn blog_card(b: FrontBlogCardRow, base: &str, lang_code: Option<&str>) -> Value {
    let created_at = format_blog_date(lang_code, b.iso_date.as_deref(), b.created_label.as_deref());
    json!({
        "id": b.id,
        "slug": b.slug,
        "title": b.title,
        "category_id": b.cat_id,
        "category_name": b.cat_name.clone().unwrap_or_default(),
        "created_at": created_at,
        "main_image": b.main_image,
        "url": format!("{}/blog/{}/{}", base, b.slug.clone().unwrap_or_default(), b.id),
    })
}

async fn user_card(u: UserCardRow, session: &Session, site: &Site) -> laravel::Result<Value> {
    let uid = u.id;
    let socials = db::query!(
        "SELECT icon, url FROM user_socials WHERE user_id = {uid} ORDER BY id"
    )
    .select_as::<SocialRow>()
    .await?;

    let membership = db::query!(
        "SELECT package_id FROM memberships WHERE user_id = {uid} AND status = 1 AND start_date <= CURDATE() AND expire_date >= CURDATE() LIMIT 1"
    )
    .select_one_as::<PackageIdRow>()
    .await?;
    let mut permissions: Vec<String> = Vec::new();
    if let Some(m) = membership {
        let pid = m.package_id;
        if let Some(pref) = db::query!(
            "SELECT CAST(permissions AS CHAR) AS permissions FROM user_permissions WHERE user_id = {uid} AND package_id = {pid} LIMIT 1"
        )
        .select_one_as::<PermissionRow>()
        .await?
        {
            permissions = helpers::json_array(pref.permissions.as_deref());
        }
    }
    let can_follow = permissions.iter().any(|p| p == "Follow/Unfollow");
    let following = match session.get::<i64>("user_id") {
        Some(viewer) => db::query!(
            "SELECT COUNT(*) FROM followers WHERE follower_id = {viewer} AND following_id = {uid}"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
            > 0,
        None => false,
    };
    let photo = match &u.photo {
        Some(p) => site.asset(&format!("assets/front/img/user/{}", p)),
        None => site.asset("assets/admin/img/propics/blank_user.jpg"),
    };
    let base = site.base_url();
    Ok(json!({
        "id": u.id,
        "username": u.username,
        "name": helpers::full_name(u.first_name.as_deref(), u.last_name.as_deref()),
        "photo": photo,
        "city": u.city.clone().unwrap_or_default(),
        "country": u.country.clone().unwrap_or_default(),
        "socials": socials,
        "url": match u.username.as_deref() { Some(un) => site.details_url(un), None => format!("//{}/", site.website_host) },
        "can_follow": can_follow,
        "is_following": following,
        "follow_url": format!("{}/user/follow/{}", base, u.id),
        "unfollow_url": format!("{}/user/unfollow/{}", base, u.id),
    }))
}

// ---------------------------------------------------------------------------
// GET endpoints
// ---------------------------------------------------------------------------

pub async fn bootstrap(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let base = site.base_url();
    let bs = &st.bs;
    let be = &st.be;
    let lang = &st.lang;
    let lang_id = lang.id;

    let popups = db::query!(
        "SELECT id, type AS popup_type, delay, image, background_image, title, CAST(text AS CHAR) AS text, CAST(button_url AS CHAR) AS button_url, button_text, button_color, background_color, end_date, end_time FROM popups WHERE language_id = {lang_id} AND status = 1 ORDER BY serial_number ASC"
    )
    .select_as::<PopupRow>()
    .await?;
    let ulinks = db::query!(
        "SELECT name, url FROM ulinks WHERE language_id = {lang_id} ORDER BY id DESC"
    )
    .select_as::<UlinkRow>()
    .await?;
    // Load menus and socials from their real tables (matching AppServiceProvider.php),
    // instead of the non-existent basic_settings.menu / website_* columns in FrontApiController.
    let menu_row = db::query!(
        "SELECT CAST(menus AS CHAR) AS menus FROM menus WHERE language_id = {lang_id} LIMIT 1"
    )
    .select_one_as::<MenuRow>()
    .await?;
    let page_rows = db::query!(
        "SELECT id, slug FROM pages WHERE language_id = {lang_id}"
    )
    .select_as::<PageSlugRow>()
    .await?;
    let page_slugs: std::collections::HashMap<i64, String> = page_rows
        .into_iter()
        .filter_map(|p| p.slug.map(|s| (p.id, s)))
        .collect();
    let menus = helpers::resolve_menu_links(
        menu_row.as_ref().and_then(|r| r.menus.as_deref()),
        &page_slugs,
    );
    let socials = db::query!(
        "SELECT icon, url FROM socials ORDER BY serial_number ASC"
    )
    .select_as::<SocialRow>()
    .await?;

    let user = match session.get::<i64>("user_id") {
        Some(uid) => {
            match db::query!(
                "SELECT id, first_name, last_name FROM users WHERE id = {uid} LIMIT 1"
            )
            .select_one_as::<MiniUserRow>()
            .await?
            {
                Some(u) => {
                    let name = helpers::full_name(u.first_name.as_deref(), u.last_name.as_deref());
                    json!({"id": u.id, "name": name})
                }
                None => Value::Null,
            }
        }
        None => Value::Null,
    };

    let old: Value = session.get::<Value>("_old_input").unwrap_or_else(|| json!([]));
    let errors: Value = session.get::<Value>("errors").unwrap_or_else(|| json!([]));
    let flash_success: Option<String> = session.get("success");
    let flash_error: Option<String> = session.get("error");
    let flash_warning: Option<String> = session.get("warning");
    let flash_login_err: Option<String> = session.get("err");

    let user_detail = match db::query!(
        "SELECT username FROM users WHERE status = 1 LIMIT 1"
    )
    .select_one_as::<UsernameRow>()
    .await?
    {
        Some(u) if u.username.is_some() => format!("//{}/USERNAME", site.website_host),
        _ => format!("{}/USERNAME", base),
    };

    let cookie = helpers::cookie_consent(lang.code.as_deref().unwrap_or("en"));
    let translations = i18n::translations(lang.code.as_deref().unwrap_or("en"));
    let langs: Vec<Value> = st
        .langs
        .iter()
        .map(|l| json!({"code": l.code, "name": l.name}))
        .collect();

    let payload = json!({
        "bs": {
            "website_title": bs.website_title,
            "logo": bs.logo,
            "footer_logo": bs.footer_logo,
            "favicon": bs.favicon,
            "breadcrumb": bs.breadcrumb,
            "base_color": bs.base_color,
            "preloader_status": bs.preloader_status,
            "preloader": bs.preloader,
            "footer_text": bs.footer_text,
            "footer_top": bs.top_footer_section,
            "useful_links_title": bs.useful_links_title,
            "newsletter_title": bs.newsletter_title,
            "newsletter_subtitle": bs.newsletter_subtitle,
            "copyright_text": helpers::replace_base_url(bs.copyright_text.as_deref().unwrap_or(""), &base),
            "copyright_section": bs.copyright_section,
            "watermark": {
                "status": bs.watermark_status,
                "text": bs.watermark_text.clone().unwrap_or_default(),
                "url": bs.watermark_url.clone().unwrap_or_default(),
                "image": bs.watermark_image.clone().unwrap_or_default(),
                "base": "assets/front/img/",
            },
            "enamad": {
                "status": bs.enamad_status,
                "site_id": bs.enamad_site_id.clone().unwrap_or_default(),
                "code": bs.enamad_code.clone().unwrap_or_default(),
                "logo_type": bs.enamad_logo_type.clone().unwrap_or_else(|| "auto".to_string()),
            },
            "user_registraion_status": bs.user_registraion_status,
            "user_registration_deactive_img": bs.user_registration_deactive_img,
            "user_registration_deactive_text": bs.user_registration_deactive_text,
            "is_recaptcha": bs.is_recaptcha,
            "recaptcha_site_key": bs.google_recaptcha_site_key,
            "cookie_alert_status": be.cookie_alert_status,
            "whatsapp": {
                "enabled": bs.is_whatsapp == 1,
                "number": bs.whatsapp_number,
                "header_title": bs.whatsapp_header_title,
                "popup_message": bs.whatsapp_popup_message,
                "popup": bs.whatsapp_popup,
            },
            "tawkto": {
                "enabled": bs.is_tawkto == 1,
                "script": bs.tawk_to_script,
            },
            "cookie_consent": {
                "message": cookie.0,
                "agree": cookie.1,
            },
        },
        "rtl": lang.rtl,
        "lang": lang.code,
        "langs": langs,
        "menus": menus,
        "user": user,
        "socials": socials,
        "ulinks": ulinks,
        "popups": popups,
        "csrf": session.token(),
        "translations": translations,
        "flash": {
            "success": flash_success,
            "error": flash_error,
            "warning": flash_warning,
            "login_err": flash_login_err,
        },
        "old": old,
        "errors": errors,
        "urls": {
            "base": base,
            "login": format!("{}/login", base),
            "dashboard": format!("{}/user/dashboard", base),
            "pricing": format!("{}/pricing", base),
            "register": format!("{}/registration/step-1/STATUS/ID", base),
            "blogs": format!("{}/blogs", base),
            "blogdetails": format!("{}/blog/SLUG/ID", base),
            "templates": format!("{}/website-templates", base),
            "cvtemplates": format!("{}/cv-templates", base),
            "vcards": format!("{}/vcards", base),
            "users": format!("{}/users", base),
            "contact": format!("{}/contact", base),
            "faqs": format!("{}/faqs", base),
            "userDetail": user_detail,
            "dynamicPage": format!("{}/p/SLUG", base),
            "changeLanguage": format!("{}/changelanguage", base),
            "usernameCheck": format!("{}/check/USERNAME/username", base),
            "success": format!("{}/success", base),
        },
    });
    Ok(Json(payload).into_response())
}

pub async fn home(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let lang = &st.lang;
    let bs = &st.bs;
    let be = &st.be;
    let lang_id = lang.id;
    let base = site.base_url();

    let featured = db::query!(
        "SELECT u.id, u.username, u.first_name, u.last_name, u.photo, u.city, u.country FROM users u WHERE u.featured = 1 AND u.status = 1 AND EXISTS (SELECT 1 FROM memberships m WHERE m.user_id = u.id AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE()) ORDER BY u.feature_time DESC"
    )
    .select_as::<UserCardRow>()
    .await?;
    let templates = db::query!(
        "SELECT u.id, u.username, u.template_name, u.template_img FROM users u WHERE u.preview_template = 1 AND u.status = 1 AND u.online_status = 1 AND EXISTS (SELECT 1 FROM memberships m WHERE m.user_id = u.id AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE()) ORDER BY u.template_serial_number ASC"
    )
    .select_as::<TemplateUserRow>()
    .await?;
    let blogs = db::query!(
        "SELECT b.id, b.slug, b.title, b.bcategory_id AS cat_id, bc.name AS cat_name, b.main_image, DATE_FORMAT(b.created_at, '%M %e, %Y') AS created_label, DATE_FORMAT(b.created_at, '%Y-%m-%d') AS iso_date FROM blogs b LEFT JOIN bcategories bc ON bc.id = b.bcategory_id WHERE b.language_id = {lang_id} ORDER BY b.id DESC LIMIT 2"
    )
    .select_as::<FrontBlogCardRow>()
    .await?;
    let processes = db::query!(
        "SELECT id, language_id, image, title, serial_number FROM processes WHERE language_id = {lang_id} ORDER BY serial_number ASC"
    )
    .select_as::<ProcessRow>()
    .await?;
    let features = db::query!(
        "SELECT id, language_id, icon, title, text, serial_number FROM features WHERE language_id = {lang_id} ORDER BY serial_number ASC"
    )
    .select_as::<FeatureRow>()
    .await?;
    let testimonials = db::query!(
        "SELECT id, language_id, image, CAST(comment AS CHAR) AS comment, name, `rank`, serial_number, DATE_FORMAT(created_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS created_at, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS updated_at FROM testimonials WHERE language_id = {lang_id} ORDER BY serial_number ASC"
    )
    .select_as::<TestimonialRow>()
    .await?;
    let partners = db::query!(
        "SELECT id, language_id, image, url, serial_number, DATE_FORMAT(created_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS created_at, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS updated_at FROM partners WHERE language_id = {lang_id} ORDER BY serial_number ASC"
    )
    .select_as::<PartnerRow>()
    .await?;

    let mut featured_users = Vec::new();
    for u in featured {
        featured_users.push(user_card(u, &session, &site).await?);
    }
    let templates_json: Vec<Value> = templates
        .into_iter()
        .map(|t| {
            json!({
                "id": t.id,
                "username": t.username,
                "name": null,
                "template_name": t.template_name,
                "template_img": t.template_img,
                "url": t.username.as_deref().map(|un| site.details_url(un)),
            })
        })
        .collect();
    let mut blogs_json = Vec::new();
    for b in blogs {
        blogs_json.push(blog_card(b, &base, lang.code.as_deref()).await);
    }
    let seo = seo_for(lang_id).await?;
    let terms = terms_list().await?;
    let packages = all_packages(&st, &site).await?;
    let pfeatures = helpers::json_value(be.package_features.as_deref());

    let payload = json!({
        "seo": seo,
        "be": {
            "hero_section_title": be.hero_section_title,
            "hero_section_text": be.hero_section_text,
            "hero_section_button_url": be.hero_section_button_url,
            "hero_section_button_text": be.hero_section_button_text,
            "hero_section_video_url": be.hero_section_video_url,
            "hero_img": be.hero_img,
            "package_features": helpers::json_value(be.package_features.as_deref()),
            "base_currency_symbol": be.base_currency_symbol,
            "base_currency_symbol_position": be.base_currency_symbol_position,
        },
        "bs": {
            "intro_section": bs.intro_section,
            "intro_main_image": bs.intro_main_image,
            "intro_title": bs.intro_title,
            "intro_subtitle": bs.intro_subtitle,
            "intro_text": helpers::nl2br(bs.intro_text.as_deref().unwrap_or("")),
            "feature_section": bs.feature_section,
            "feature_title": bs.feature_title,
            "process_section": bs.process_section,
            "work_process_title": bs.work_process_title,
            "work_process_subtitle": bs.work_process_subtitle,
            "templates_section": bs.templates_section,
            "preview_templates_title": bs.preview_templates_title,
            "preview_templates_subtitle": bs.preview_templates_subtitle,
            "featured_users_section": bs.featured_users_section,
            "featured_users_title": bs.featured_users_title,
            "featured_users_subtitle": bs.featured_users_subtitle,
            "pricing_section": bs.pricing_section,
            "pricing_title": bs.pricing_title,
            "pricing_subtitle": bs.pricing_subtitle,
            "testimonial_section": bs.testimonial_section,
            "testimonial_title": bs.testimonial_title,
            "testimonial_subtitle": bs.testimonial_subtitle,
            "news_section": bs.news_section,
            "blog_title": bs.blog_title,
            "blog_subtitle": bs.blog_subtitle,
            "partners_section": bs.partners_section,
        },
        "processes": processes,
        "features": features,
        "featured_users": featured_users,
        "templates": templates_json,
        "testimonials": testimonials,
        "blogs": blogs_json,
        "partners": partners,
        "terms": terms,
        "allPfeatures": pfeatures,
        "packages": packages,
    });
    Ok(Json(payload).into_response())
}

pub async fn pricing(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let lang_id = st.lang.id;
    let seo = seo_for(lang_id).await?;
    let terms = terms_list().await?;
    let be = &st.be;
    let packages = all_packages(&st, &site).await?;
    let payload = json!({
        "seo": seo,
        "bex": {
            "base_currency_symbol": be.base_currency_symbol,
            "base_currency_symbol_position": be.base_currency_symbol_position,
        },
        "terms": terms,
        "allPfeatures": helpers::json_value(be.package_features.as_deref()),
        "packages": packages,
    });
    Ok(Json(payload).into_response())
}

pub async fn step1(
    Params((status, id)): Params<(String, String)>,
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    session.forget("coupon");
    session.forget("coupon_amount");
    let base = site.base_url();
    if session.get::<i64>("user_id").is_some() {
        return Ok(Json(json!({"redirect": format!("{}/user/package-list", base)})).into_response());
    }
    let st = load_settings(&session).await?;
    let pid: i64 = id.parse().unwrap_or(-1);
    let package = db::query!(
        "SELECT id, title, price, term, featured, is_trial, trial_days, status, CAST(features AS CHAR) AS features, number_of_vcards, number_of_blogs, number_of_blog_categories, number_of_services, number_of_skills, number_of_portfolios, number_of_portfolio_categories, number_of_languages, number_of_job_expriences, number_of_education, CAST(themes AS CHAR) AS themes FROM packages WHERE id = {pid} LIMIT 1"
    )
    .select_one_as::<PackageRow>()
    .await?;
    let Some(package) = package else {
        return Ok(Json(json!({"message": format!("No query results for model [App\\Models\\Package] {}", id)}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    };
    let features = helpers::json_array(package.features.as_deref());
    let has_subdomain = features.iter().any(|f| f == "Subdomain");
    let payload = json!({
        "status": status,
        "id": id,
        "package": {"id": package.id, "title": tr(&st.lang, package.title.as_deref().unwrap_or(""))},
        "hasSubdomain": has_subdomain,
        "website_host": site.website_host,
        "registration_open": st.bs.user_registraion_status == 1,
        "deactive_img": st.bs.user_registration_deactive_img,
        "deactive_text": st.bs.user_registration_deactive_text,
    });
    Ok(Json(payload).into_response())
}

pub async fn check_username(Params(username): Params<String>) -> laravel::Result<Response> {
    let count = db::query!("SELECT COUNT(*) FROM users WHERE username = {username}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    Ok(Json(json!(count > 0)).into_response())
}

#[laravel::input]
pub struct RegisterInput {
    pub username: Option<String>,
    pub email: Option<String>,
    pub password: Option<String>,
    pub password_confirmation: Option<String>,
    pub status: Option<String>,
    pub id: Option<String>,
    #[serde(rename = "g-recaptcha-response")]
    pub recaptcha: Option<String>,
}

pub(crate) fn validate_register_username(username: &str) -> Result<(), &'static str> {
    if username.is_empty() {
        Err("The username field is required.")
    } else if !username.chars().all(|c| c.is_alphanumeric()) {
        Err("The username field may only contain letters and numbers.")
    } else if helpers::is_reserved_slug(username) {
        Err("The username is reserved and cannot be used.")
    } else {
        Ok(())
    }
}

fn push_error(errors: &mut Map<String, Value>, field: &str, message: impl Into<String>) {
    let entry = errors
        .entry(field.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(arr) = entry.as_array_mut() {
        arr.push(Value::String(message.into()));
    }
}

pub async fn register(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let input = request.parse::<RegisterInput>()?;
    let username = input.username.clone().unwrap_or_default().trim().to_string();
    let email = input.email.clone().unwrap_or_default().trim().to_string();
    let password = input.password.clone().unwrap_or_default();
    let confirmation = input.password_confirmation.clone().unwrap_or_default();

    let mut errors = Map::new();
    if let Err(msg) = validate_register_username(&username) {
        push_error(&mut errors, "username", msg);
    } else {
        let taken = db::query!("SELECT COUNT(*) FROM users WHERE username = {username}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if taken > 0 {
            push_error(&mut errors, "username", "The username has already been taken.");
        }
    }

    if email.is_empty() {
        push_error(&mut errors, "email", "The email field is required.");
    } else if !helpers::is_valid_email(&email) {
        push_error(&mut errors, "email", "The email field must be a valid email address.");
    } else {
        let taken = db::query!("SELECT COUNT(*) FROM users WHERE email = {email}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if taken > 0 {
            push_error(&mut errors, "email", "The email has already been taken.");
        }
    }

    if password.is_empty() {
        push_error(&mut errors, "password", "The password field is required.");
    } else if password.chars().count() < 8 {
        push_error(
            &mut errors,
            "password",
            "The password field must be at least 8 characters.",
        );
    } else if password != confirmation {
        push_error(
            &mut errors,
            "password",
            "The password field confirmation does not match.",
        );
    }

    let st = load_settings(&session).await?;
    if st.bs.is_recaptcha == 1 {
        let token = input.recaptcha.clone().unwrap_or_default();
        if token.trim().is_empty() {
            let t = |key: &str| tr(&st.lang, key);
            push_error(
                &mut errors,
                "g-recaptcha-response",
                format!("{}.", t("Please verify that you are not a robot")),
            );
        } else if !misc::recaptcha_ok(st.lang.id, &token).await? {
            let t = |key: &str| tr(&st.lang, key);
            push_error(
                &mut errors,
                "g-recaptcha-response",
                format!(
                    "{}! {}.",
                    t("Captcha error"),
                    t("try again later or contact site admin")
                ),
            );
        }
    }

    if !errors.is_empty() {
        return Ok(Json(json!({"errors": errors}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }

    let raw_id = input.id.clone().unwrap_or_default();
    let pid: i64 = raw_id.trim().parse().unwrap_or(-1);
    let exists = db::query!("SELECT COUNT(*) FROM packages WHERE id = {pid}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if exists == 0 {
        return Ok(Json(json!({"message": format!("No query results for model [App\\Models\\Package] {}", raw_id)}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    }

    let password_hash = laravel::hash::make(&password).await?.as_str().to_string();
    session.put(
        "data",
        json!({
            "username": username,
            "email": email,
            "password_hash": password_hash,
            "status": input.status.clone().unwrap_or_default(),
            "id": raw_id,
        }),
    );
    Ok(Json(json!({"next": format!("{}/registration/final-step", site.base_url())})).into_response())
}

async fn fmt_today(fmt: &str) -> laravel::Result<String> {
    let row = db::query!("SELECT DATE_FORMAT(CURDATE(), {fmt}) AS d")
        .select_one_as::<DateRow>()
        .await?;
    Ok(row.and_then(|r| r.d).unwrap_or_default())
}

async fn expiry_iso_date(status: &str, term: &str, trial_days: Option<i64>) -> laravel::Result<String> {
    if status == "trial" {
        let days = trial_days.unwrap_or(0);
        let row = db::query!(
            "SELECT DATE_FORMAT(DATE_ADD(CURDATE(), INTERVAL {days} DAY), '%Y-%m-%d') AS d"
        )
        .select_one_as::<DateRow>()
        .await?;
        return Ok(row.and_then(|r| r.d).unwrap_or_default());
    }
    let row = match term {
        "daily" => db::query!("SELECT DATE_FORMAT(DATE_ADD(CURDATE(), INTERVAL 1 DAY), '%Y-%m-%d') AS d").select_one_as::<DateRow>().await?,
        "weekly" => db::query!("SELECT DATE_FORMAT(DATE_ADD(CURDATE(), INTERVAL 1 WEEK), '%Y-%m-%d') AS d").select_one_as::<DateRow>().await?,
        "monthly" => db::query!("SELECT DATE_FORMAT(DATE_ADD(CURDATE(), INTERVAL 1 MONTH), '%Y-%m-%d') AS d").select_one_as::<DateRow>().await?,
        "lifetime" => return Ok("9999-12-31".to_string()),
        _ => db::query!("SELECT DATE_FORMAT(DATE_ADD(CURDATE(), INTERVAL 1 YEAR), '%Y-%m-%d') AS d").select_one_as::<DateRow>().await?,
    };
    Ok(row.and_then(|r| r.d).unwrap_or_default())
}

pub(crate) fn format_checkout_date(lang_code: Option<&str>, iso_ymd: &str) -> String {
    if iso_ymd == "9999-12-31" {
        if lang_code == Some("fa") {
            let t = i18n::trans("fa", "lifetime");
            if t != "lifetime" && !t.trim().is_empty() {
                return t;
            }
            return "نامحدود".to_string();
        }
        return "31-12-9999".to_string();
    }
    if lang_code == Some("fa") {
        if let Some(j) = jalali::format_jalali_long_fa(iso_ymd) {
            return j;
        }
    }
    if let Some((y, m, d)) = jalali::parse_iso_date(iso_ymd) {
        return format!("{:02}-{:02}-{:04}", d, m, y);
    }
    iso_ymd.to_string()
}

pub async fn checkout_summary(
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let base = site.base_url();
    let data: Option<Value> = session.get("data");
    let Some(data) = data.filter(|d| d.is_object()) else {
        return Ok(Json(json!({"redirect": format!("{}/pricing", base)})).into_response());
    };
    let st = load_settings(&session).await?;
    let raw_id = data["id"].as_str().unwrap_or("").to_string();
    let pid: i64 = raw_id.parse().unwrap_or(-1);
    let package = db::query!(
        "SELECT id, title, price, term, featured, is_trial, trial_days, status, CAST(features AS CHAR) AS features, number_of_vcards, number_of_blogs, number_of_blog_categories, number_of_services, number_of_skills, number_of_portfolios, number_of_portfolio_categories, number_of_languages, number_of_job_expriences, number_of_education, CAST(themes AS CHAR) AS themes FROM packages WHERE id = {pid} LIMIT 1"
    )
    .select_one_as::<PackageRow>()
    .await?;
    let Some(package) = package else {
        return Ok(Json(json!({"message": format!("No query results for model [App\\Models\\Package] {}", raw_id)}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    };
    let coupon_amount: Value = session.get::<Value>("coupon_amount").unwrap_or_else(|| json!(0));
    let coupon_applied = session.has("coupon");
    let status = data["status"].as_str().unwrap_or("regular").to_string();
    let term = package.term.clone().unwrap_or_default();
    let start_iso = fmt_today("%Y-%m-%d").await?;
    let expire_iso = expiry_iso_date(&status, &term, package.trial_days).await?;
    let start_date = format_checkout_date(st.lang.code.as_deref(), &start_iso);
    let expire = format_checkout_date(st.lang.code.as_deref(), &expire_iso);

    let online: Vec<NameRow> = db::query!(
        "SELECT name FROM payment_gateways WHERE status = 1 ORDER BY id"
    )
    .select_as::<NameRow>()
    .await?;
    let offline: Vec<NameRow> = db::query!(
        "SELECT name FROM offline_gateways WHERE status = 1 ORDER BY id"
    )
    .select_as::<NameRow>()
    .await?;
    let offline_names: Vec<Option<String>> = offline.iter().map(|g| g.name.clone()).collect();
    let mut payment_methods: Vec<Option<String>> = online.iter().map(|g| g.name.clone()).collect();
    payment_methods.extend(offline_names.iter().cloned());

    let (symbol, position) = currency_for(&st).await?;
    let price_formatted = format_price(package.price, &symbol, &position);

    // Stripe publishable key
    let stripe_row = db::query!(
        "SELECT CAST(information AS CHAR) AS information FROM payment_gateways WHERE keyword = 'stripe' LIMIT 1"
    )
    .select_one_as::<IdInformationRow>()
    .await?;
    let stripe_key = stripe_row
        .and_then(|r| r.information)
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| v.get("key").and_then(|k| k.as_str()).map(|s| s.to_string()))
        .unwrap_or_default();

    // Authorize.net (gateway id 20)
    let anet_row = db::query!(
        "SELECT CAST(information AS CHAR) AS information FROM payment_gateways WHERE id = 20 LIMIT 1"
    )
    .select_one_as::<IdInformationRow>()
    .await?;
    let anet_info = anet_row
        .and_then(|r| r.information)
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    let anet = match &anet_info {
        Some(info) => {
            let test = info.get("sandbox_check").map(|v| match v {
                Value::Number(n) => n.as_i64().unwrap_or(0),
                Value::String(s) => s.parse::<i64>().unwrap_or(0),
                Value::Bool(b) => if *b { 1 } else { 0 },
                _ => 0,
            }).unwrap_or(0);
            json!({
                "public_key": info.get("public_key").and_then(|v| v.as_str()).unwrap_or(""),
                "login_id": info.get("login_id").and_then(|v| v.as_str()).unwrap_or(""),
                "test": test,
                "src": if test == 1 { "https://jstest.authorize.net/v1/Accept.js" } else { "https://js.authorize.net/v1/Accept.js" },
            })
        }
        None => json!({"public_key": "", "login_id": "", "test": 0, "src": ""}),
    };

    let payload = json!({
        "username": data["username"],
        "email": data["email"],
        "status": data["status"],
        "id": data["id"],
        "coupon_amount": coupon_amount,
        "coupon_applied": coupon_applied,
        "package": {
            "id": package.id,
            "title": tr(&st.lang, package.title.as_deref().unwrap_or("")),
            "price": helpers::php_num(package.price),
            "price_formatted": price_formatted,
            "term": package.term,
            "trial_days": package.trial_days,
        },
        "start_date": start_date,
        "expire_date": expire,
        "payment_methods": payment_methods,
        "offline_names": offline_names,
        "recaptcha": st.bs.is_recaptcha,
        "submit_url": format!("{}/api/front/membership-checkout", base),
        "instructions_url": format!("{}/api/front/payment-instructions", base),
        "coupon_url": format!("{}/api/front/coupon", base),
        "stripe_key": stripe_key,
        "anet": anet,
    });
    Ok(Json(payload).into_response())
}

#[laravel::input]
pub struct CouponInput {
    pub coupon: Option<String>,
    pub package_id: Option<String>,
}

async fn coupon_status(session: &Session, input: &CouponInput) -> laravel::Result<String> {
    let lang_row: Option<LanguageRow> = if let Some(code) = session.get::<String>("lang") {
        db::query!("SELECT id, name, code, is_default, rtl FROM languages WHERE code = {code} LIMIT 1")
            .select_one_as::<LanguageRow>()
            .await?
    } else {
        None
    };
    let lang_code = lang_row.and_then(|l| l.code).unwrap_or_else(|| "en".to_string());
    let t = |key: &str| i18n::trans(&lang_code, key);

    if session.has("coupon") {
        return Ok(t("Coupon already applied"));
    }
    let code = input.coupon.clone().unwrap_or_default().trim().to_string();
    let package_id = input.package_id.clone().unwrap_or_default().trim().to_string();
    let row = db::query!(
        "SELECT id, code, type AS coupon_type, CAST(value AS DOUBLE) AS value, CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, CAST(packages AS CHAR) AS packages, CAST(maximum_uses_limit AS CHAR) AS maximum_uses_limit, CAST(total_uses AS CHAR) AS total_uses FROM coupons WHERE code = {code} LIMIT 1"
    )
    .select_one_as::<CouponRow>()
    .await?;
    let Some(coupon) = row else {
        return Ok(t("This coupon does not exist"));
    };
    let total_uses: i64 = coupon.total_uses.as_deref().unwrap_or("0").trim().parse().unwrap_or(0);
    let max_limit: i64 = coupon.maximum_uses_limit.as_deref().unwrap_or("0").trim().parse().unwrap_or(0);
    if max_limit != 999999 && total_uses >= max_limit {
        return Ok(t("This coupon reached maximum limit"));
    }
    let packages = helpers::json_array(coupon.packages.as_deref());
    let pid_i64: i64 = package_id.parse().unwrap_or(-1);
    let package_match = packages.iter().any(|p| {
        let p_trim = p.trim();
        p_trim == package_id || p_trim.parse::<i64>().ok() == Some(pid_i64)
    });
    if !package_match {
        return Ok(t("This coupon is not valid for this package"));
    }
    let today_raw = fmt_today("%Y-%m-%d").await?;
    let today = helpers::parse_date_ymd(&today_raw);
    let start = coupon.start_date.as_deref().and_then(helpers::parse_date_ymd);
    let end = coupon.end_date.as_deref().and_then(helpers::parse_date_ymd);
    let in_range = match (today, start, end) {
        (Some(t), Some(s), Some(e)) => t >= s && t <= e,
        _ => false,
    };
    if !in_range {
        return Ok(t("This coupon does not exist"));
    }
    let package = db::query!("SELECT price FROM packages WHERE id = {pid_i64} LIMIT 1")
        .select_one_as::<PriceRow>()
        .await?
        .or_abort(404)?;
    let value = coupon.value.unwrap_or(0.0);
    let raw_amount = if coupon.coupon_type.as_deref() == Some("percentage") {
        (package.price * value) / 100.0
    } else {
        value
    };
    let amount = (raw_amount * 100.0).round() / 100.0;
    session.put("coupon", code);
    session.put("coupon_amount", amount);
    Ok("success".to_string())
}

/// JSON wrapper used by the SPA (`/api/front/coupon`).
pub async fn coupon(session: Session, request: Request) -> laravel::Result<Response> {
    let input = request.parse::<CouponInput>()?;
    let status = coupon_status(&session, &input).await?;
    Ok(Json(json!({"status": status})).into_response())
}

/// Legacy web route (`POST /coupon`) returns the plain status text, like PHP.
pub async fn coupon_web(session: Session, request: Request) -> laravel::Result<Response> {
    let input = request.parse::<CouponInput>()?;
    let status = coupon_status(&session, &input).await?;
    Ok(laravel::view::Html::raw(status).into_response())
}

#[derive(Debug, Serialize, db::FromRow)]
struct PriceRow {
    price: f64,
}

#[laravel::input]
pub struct InstructionsInput {
    pub name: Option<String>,
}

pub async fn payment_instructions(request: Request) -> laravel::Result<Response> {
    let input = request.parse::<InstructionsInput>()?;
    let name = input.name.clone().unwrap_or_default();
    let row = db::query!(
        "SELECT name, CAST(short_description AS CHAR) AS short_description, CAST(instructions AS CHAR) AS instructions, is_receipt FROM offline_gateways WHERE name = {name} LIMIT 1"
    )
    .select_one_as::<OfflineGatewayRow>()
    .await?;
    let Some(g) = row else {
        return Ok(Json(json!({"message": "Offline gateway not found"}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    };
    Ok(Json(json!({
        "description": g.short_description,
        "instructions": g.instructions,
        "is_receipt": g.is_receipt,
    }))
    .into_response())
}

#[laravel::query]
#[derive(Default)]
pub struct BlogsQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub category: Option<String>,
    pub term: Option<String>,
}

pub async fn blogs(
    Query(query): Query<BlogsQuery>,
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let lang_id = st.lang.id;
    let base = site.base_url();
    let page = query.page.unwrap_or(1).max(1) as i64;
    let per_page: i64 = query.per_page.unwrap_or(3).clamp(1, 50) as i64;
    let offset = (page - 1) * per_page;
    let cat = query.category.clone().filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_string());
    let term = query.term.clone().filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_string());
    let cat_val: Option<i64> = cat.as_deref().and_then(|c| c.parse::<i64>().ok());
    let cat_hit = if cat.is_some() && cat_val.is_none() { 1 } else { 0 };
    let cat_num = cat_val.unwrap_or(0);
    let cat_s = cat.clone().unwrap_or_default();
    let term_s = term.clone().unwrap_or_default();
    let term_like = format!("%{}%", term_s);
    let count = db::query!(
        "SELECT COUNT(*) FROM blogs b WHERE b.language_id = {lang_id} AND ({cat_s} = '' OR (b.bcategory_id = {cat_num} AND {cat_hit} = 0)) AND ({term_s} = '' OR b.title LIKE {term_like})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    let cat_s2 = cat_s.clone();
    let cat_num2 = cat_num;
    let cat_hit2 = cat_hit;
    let term_s2 = term_s.clone();
    let term_like2 = term_like.clone();
    let rows = db::query!(
        "SELECT b.id, b.slug, b.title, b.bcategory_id AS cat_id, bc.name AS cat_name, b.main_image, DATE_FORMAT(b.created_at, '%M %e, %Y') AS created_label, DATE_FORMAT(b.created_at, '%Y-%m-%d') AS iso_date FROM blogs b LEFT JOIN bcategories bc ON bc.id = b.bcategory_id WHERE b.language_id = {lang_id} AND ({cat_s2} = '' OR (b.bcategory_id = {cat_num2} AND {cat_hit2} = 0)) AND ({term_s2} = '' OR b.title LIKE {term_like2}) ORDER BY b.serial_number ASC LIMIT {per_page} OFFSET {offset}"
    )
    .select_as::<FrontBlogCardRow>()
    .await?;
    let mut blogs_json = Vec::new();
    for b in rows {
        blogs_json.push(blog_card(b, &base, st.lang.code.as_deref()).await);
    }
    let bcats = db::query!(
        "SELECT id, name FROM bcategories WHERE language_id = {lang_id} AND status = 1 ORDER BY serial_number ASC"
    )
    .select_as::<BcategoryCardRow>()
    .await?;
    let last_page = std::cmp::max(((count as f64) / (per_page as f64)).ceil() as i64, 1);
    let seo = seo_for(lang_id).await?;
    Ok(Json(json!({
        "seo": seo,
        "bcats": bcats,
        "blogs": blogs_json,
        "current_page": page,
        "last_page": last_page,
        "total": count,
    }))
    .into_response())
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct FrontBlogDetailsRow {
    id: i64,
    title: Option<String>,
    main_image: Option<String>,
    content: Option<String>,
    created_label: Option<String>,
    iso_date: Option<String>,
}

pub async fn blog_details(
    Params((slug, id)): Params<(String, i64)>,
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let lang_id = st.lang.id;
    let blog = db::query!(
        "SELECT id, title, main_image, CAST(content AS CHAR) AS content, DATE_FORMAT(created_at, '%M %e, %Y') AS created_label, DATE_FORMAT(created_at, '%Y-%m-%d') AS iso_date FROM blogs WHERE id = {id} LIMIT 1"
    )
    .select_one_as::<FrontBlogDetailsRow>()
    .await?;
    let Some(blog) = blog else {
        return Ok(Json(json!({"message": format!("No query results for model [App\\Models\\Blog] {}", id)}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    };
    let _ = slug;
    let bcats = db::query!(
        "SELECT id, name FROM bcategories WHERE status = 1 AND language_id = {lang_id} ORDER BY serial_number ASC"
    )
    .select_as::<BcategoryCardRow>()
    .await?;
    let share_url = helpers::urlencode(&request.full_url());
    let content = helpers::replace_base_url(blog.content.as_deref().unwrap_or(""), &request.origin());
    let created_at = format_blog_date(
        st.lang.code.as_deref(),
        blog.iso_date.as_deref(),
        blog.created_label.as_deref(),
    );
    Ok(Json(json!({
        "blog": {
            "id": blog.id,
            "title": blog.title,
            "main_image": blog.main_image,
            "content": content,
            "created_at": created_at,
            "share_url": share_url,
        },
        "bcats": bcats,
        "disqus": {
            "enabled": st.bs.is_disqus == 1,
            "shortname": st.bs.disqus_shortname,
        },
    }))
    .into_response())
}

pub async fn contact(session: Session) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let seo = if let Some(code) = session.get::<String>("lang") {
        seo_by_raw_lang(&code).await?
    } else {
        seo_for(st.lang.id).await?
    };
    let payload = json!({
        "seo": seo,
        "addresses": helpers::split_lines(st.be.contact_addresses.as_deref()),
        "phones": helpers::split_comma(st.be.contact_numbers.as_deref()),
        "mails": helpers::split_comma(st.be.contact_mails.as_deref()),
        "contact_text": st.bs.contact_text,
        "is_recaptcha": st.bs.is_recaptcha,
    });
    Ok(Json(payload).into_response())
}

#[laravel::input]
pub struct ContactInput {
    pub name: Option<String>,
    pub email: Option<String>,
    pub subject: Option<String>,
    pub message: Option<String>,
    #[serde(rename = "g-recaptcha-response")]
    pub recaptcha: Option<String>,
}

pub async fn contact_message(
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    let input = request.parse::<ContactInput>()?;
    let name = input.name.clone().unwrap_or_default().trim().to_string();
    let email = input.email.clone().unwrap_or_default().trim().to_string();
    let subject = input.subject.clone().unwrap_or_default().trim().to_string();
    let message = input.message.clone().unwrap_or_default().trim().to_string();

    let mut errors = Map::new();
    if name.is_empty() {
        push_error(&mut errors, "name", "The name field is required.");
    }
    if email.is_empty() {
        push_error(&mut errors, "email", "The email field is required.");
    } else if !helpers::is_valid_email(&email) {
        push_error(&mut errors, "email", "The email field must be a valid email address.");
    }
    if subject.is_empty() {
        push_error(&mut errors, "subject", "The subject field is required.");
    }
    if message.is_empty() {
        push_error(&mut errors, "message", "The message field is required.");
    }
    let st = load_settings(&session).await?;
    if st.bs.is_recaptcha == 1 {
        let token = input.recaptcha.clone().unwrap_or_default();
        if token.trim().is_empty() {
            let t = |key: &str| tr(&st.lang, key);
            push_error(
                &mut errors,
                "g-recaptcha-response",
                format!("{}.", t("Please verify that you are not a robot")),
            );
        } else if !misc::recaptcha_ok(st.lang.id, &token).await? {
            let t = |key: &str| tr(&st.lang, key);
            push_error(
                &mut errors,
                "g-recaptcha-response",
                format!(
                    "{}! {}.",
                    t("Captcha error"),
                    t("try again later or contact site admin")
                ),
            );
        }
    }
    if !errors.is_empty() {
        let message = helpers::validation_summary(&errors);
        return Ok(Json(json!({"message": message, "errors": errors}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }
    // Send the message to the site to_mail over SMTP (FrontendController@adminContactMessage).
    if let Err(e) = mail::send_contact_message(st.lang.id, &name, &email, &subject, &message).await {
        tracing::warn!("contact message email failed: {}", e);
        let msg = tr(&st.lang, "Message could not be sent. Please try again later.");
        session.flash("error", msg.clone());
        let mut errors = Map::new();
        push_error(&mut errors, "mail", msg.clone());
        return Ok(Json(json!({"message": msg, "errors": errors}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }
    session.flash("success", tr(&st.lang, "Message sent successfully"));
    Ok(Json(json!({
        "ok": true,
        "message": tr(&st.lang, "Your message has been successfully sent."),
    }))
    .into_response())
}

#[laravel::input]
pub struct SubscribeInput {
    pub email: Option<String>,
}

pub async fn subscribe(session: Session, request: Request) -> laravel::Result<Response> {
    let input = request.parse::<SubscribeInput>()?;
    let email = input.email.clone().unwrap_or_default().trim().to_string();
    let st = load_settings(&session).await?;
    let mut errors = Map::new();
    if email.is_empty() {
        push_error(&mut errors, "email", "The email field is required.");
    } else if !helpers::is_valid_email(&email) {
        push_error(&mut errors, "email", "The email field must be a valid email address.");
    } else {
        let taken = db::query!("SELECT COUNT(*) FROM subscribers WHERE email = {email}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if taken > 0 {
            push_error(&mut errors, "email", "The email has already been taken.");
        }
    }
    if !errors.is_empty() {
        return Ok(Json(json!({"errors": errors})).into_response());
    }
    db::query!(
        "INSERT INTO subscribers (email, created_at, updated_at) VALUES ({email}, NOW(), NOW())"
    )
    .insert()
    .await?;
    Ok(Json(json!({"message": tr(&st.lang, "You are subscribed successfully")})).into_response())
}

pub async fn faqs(session: Session) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let lang_id = st.lang.id;
    let faqs = db::query!(
        "SELECT question, CAST(answer AS CHAR) AS answer FROM faqs WHERE language_id = {lang_id} ORDER BY serial_number DESC"
    )
    .select_as::<FaqCardRow>()
    .await?;
    let seo = seo_for(lang_id).await?;
    Ok(Json(json!({"seo": seo, "faqs": faqs})).into_response())
}

fn categories_json() -> Vec<Value> {
    THEME_CATEGORIES
        .iter()
        .map(|c| {
            json!({
                "slug": c.slug,
                "name_fa": c.name_fa,
                "name_en": c.name_en,
                "description_fa": c.description_fa,
            })
        })
        .collect()
}

pub async fn templates(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let lang_id = st.lang.id;
    let rows = db::query!(
        "SELECT u.id, u.username, u.template_name, u.template_img FROM users u WHERE u.preview_template = 1 AND u.status = 1 AND u.online_status = 1 AND EXISTS (SELECT 1 FROM memberships m WHERE m.user_id = u.id AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE()) ORDER BY u.template_serial_number ASC"
    )
    .select_as::<TemplateUserRow>()
    .await?;
    let templates: Vec<Value> = rows
        .into_iter()
        .map(|t| {
            json!({
                "id": t.id,
                "name": null,
                "template_name": t.template_name,
                "template_img": t.template_img,
                "url": t.username.as_deref().map(|un| site.details_url(un)),
            })
        })
        .collect();
    let catalog: Vec<Value> = PROFILE_THEMES
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "category": t.category,
                "title_fa": t.name_fa,
                "title_en": t.label,
                "description_fa": t.description_fa,
                "is_dark": t.is_dark,
                "accent_default": t.accent_default,
                "preview_img": t.preview_img,
                "preview_url": format!("/preview/theme/{}", t.id),
            })
        })
        .collect();
    let seo = seo_for(lang_id).await?;
    Ok(Json(json!({
        "seo": seo,
        "templates_section": st.bs.templates_section,
        "templates": templates,
        "categories": categories_json(),
        "catalog": catalog,
    }))
    .into_response())
}

pub async fn cv_templates(session: Session) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let rows = db::query!(
        "SELECT cv.id, cv.preview_template_name, cv.preview_template_image, u.username FROM user_cvs cv JOIN users u ON u.id = cv.user_id WHERE cv.status = '1' AND cv.preview_template_status = '1' ORDER BY cv.preview_template_serial_number ASC"
    )
    .select_as::<CvCardRow>()
    .await?;
    let cvs: Vec<Value> = rows
        .into_iter()
        .map(|c| {
            json!({
                "id": c.id,
                "preview_template_name": c.preview_template_name,
                "preview_template_image": c.preview_template_image,
                "url": format!("{}/cv/{}", c.username.unwrap_or_default(), c.id),
            })
        })
        .collect();
    let catalog: Vec<Value> = CV_TEMPLATES
        .iter()
        .map(|c| {
            json!({
                "id": c.id,
                "category": c.category,
                "title_fa": c.name_fa,
                "title_en": c.label,
                "description_fa": c.description_fa,
                "is_dark": c.is_dark_sidebar,
                "accent_default": c.accent_default,
                "preview_img": if (3..=8).contains(&c.id) { Value::String(format!("cv-{}.svg", c.id)) } else { Value::Null },
                "preview_url": format!("/preview/cv/{}", c.id),
            })
        })
        .collect();
    let seo = seo_for(st.lang.id).await?;
    Ok(Json(json!({
        "seo": seo,
        "cvs": cvs,
        "categories": categories_json(),
        "catalog": catalog,
    }))
    .into_response())
}

pub async fn vcards(session: Session) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let rows = db::query!(
        "SELECT v.id, v.preview_template_name, v.preview_template_image, u.username FROM user_vcards v JOIN users u ON u.id = v.user_id WHERE v.status = '1' AND v.preview_template_status = '1' ORDER BY v.preview_template_serial_number ASC"
    )
    .select_as::<CvCardRow>()
    .await?;
    let vcards: Vec<Value> = rows
        .into_iter()
        .map(|c| {
            json!({
                "id": c.id,
                "preview_template_name": c.preview_template_name,
                "preview_template_image": c.preview_template_image,
                "url": format!("{}/vcard/{}", c.username.unwrap_or_default(), c.id),
            })
        })
        .collect();
    let catalog: Vec<Value> = VCARD_TEMPLATES
        .iter()
        .map(|v| {
            json!({
                "id": v.id,
                "category": v.category,
                "title_fa": v.name_fa,
                "title_en": v.label,
                "description_fa": v.description_fa,
                "is_dark": v.is_dark,
                "accent_default": v.accent_default,
                "preview_img": if (11..=16).contains(&v.id) { Value::String(format!("vcard-{}.svg", v.id)) } else { Value::Null },
                "preview_url": format!("/preview/vcard/{}", v.id),
            })
        })
        .collect();
    let seo = seo_for(st.lang.id).await?;
    Ok(Json(json!({
        "seo": seo,
        "vcards": vcards,
        "categories": categories_json(),
        "catalog": catalog,
    }))
    .into_response())
}

#[laravel::query]
#[derive(Default)]
pub struct UsersQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub designation: Option<String>,
    pub search: Option<String>,
    pub location: Option<String>,
}

pub async fn users(
    Query(query): Query<UsersQuery>,
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let st = load_settings(&session).await?;
    let page = query.page.unwrap_or(1).max(1) as i64;
    let per_page: i64 = query.per_page.unwrap_or(9).clamp(1, 50) as i64;
    let offset = (page - 1) * per_page;
    let designation = query
        .designation
        .clone()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());
    let search = query
        .search
        .clone()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());
    let location = query
        .location
        .clone()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());

    let d = designation.clone().unwrap_or_default();
    let d_like = format!("%{}%", d);
    let s = search.clone().unwrap_or_default();
    let s_like = format!("%{}%", s);
    let l = location.clone().unwrap_or_default();
    let l_like = format!("%{}%", l);

    let d1 = d.clone();
    let d_like1 = d_like.clone();
    let s1 = s.clone();
    let s_like1 = s_like.clone();
    let s_like2 = s_like.clone();
    let s_like3 = s_like.clone();
    let l1 = l.clone();
    let l_like1 = l_like.clone();
    let l_like2 = l_like.clone();
    let count = db::query!(
        "SELECT COUNT(*) FROM users WHERE status = 1 AND ({d1} = '' OR id IN (SELECT user_id FROM user_home_page_texts WHERE designation LIKE {d_like1})) AND ({s1} = '' OR username LIKE {s_like1} OR first_name LIKE {s_like2} OR last_name LIKE {s_like3}) AND ({l1} = '' OR city LIKE {l_like1} OR country LIKE {l_like2})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let d2 = d.clone();
    let d_like2 = d_like.clone();
    let s2 = s.clone();
    let s_like4 = s_like.clone();
    let s_like5 = s_like.clone();
    let s_like6 = s_like.clone();
    let l2 = l.clone();
    let l_like3 = l_like.clone();
    let l_like4 = l_like.clone();
    let rows = db::query!(
        "SELECT id, username, first_name, last_name, photo, city, country FROM users WHERE status = 1 AND ({d2} = '' OR id IN (SELECT user_id FROM user_home_page_texts WHERE designation LIKE {d_like2})) AND ({s2} = '' OR username LIKE {s_like4} OR first_name LIKE {s_like5} OR last_name LIKE {s_like6}) AND ({l2} = '' OR city LIKE {l_like3} OR country LIKE {l_like4}) ORDER BY id DESC LIMIT {per_page} OFFSET {offset}"
    )
    .select_as::<UserCardRow>()
    .await?;
    let mut users_json = Vec::new();
    for u in rows {
        users_json.push(user_card(u, &session, &site).await?);
    }
    let last_page = std::cmp::max(((count as f64) / (per_page as f64)).ceil() as i64, 1);
    let seo = seo_for(st.lang.id).await?;
    Ok(Json(json!({
        "seo": seo,
        "users": users_json,
        "current_page": page,
        "last_page": last_page,
        "total": count,
    }))
    .into_response())
}

pub async fn dynamic_page(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let page = db::query!(
        "SELECT name, title, CAST(body AS CHAR) AS body FROM pages WHERE slug = {slug} LIMIT 1"
    )
    .select_one_as::<PageRow>()
    .await?;
    let Some(page) = page else {
        return Ok(Json(json!({"message": format!("No query results for model [App\\Models\\Page] {}", slug)}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    };
    let body = helpers::replace_base_url(page.body.as_deref().unwrap_or(""), &request.origin());
    Ok(Json(json!({
        "page": {"name": page.name, "title": page.title, "body": body}
    }))
    .into_response())
}

pub async fn flash_clear(session: Session) -> laravel::Result<Response> {
    session.forget("success");
    session.forget("error");
    session.forget("warning");
    session.forget("err");
    Ok(Json(json!({"ok": true})).into_response())
}

#[laravel::query]
#[derive(Default)]
pub struct ChangeLangQuery {
    pub redirect: Option<String>,
}

pub(crate) fn safe_redirect_path(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.starts_with('/')
        && !s.starts_with("//")
        && !s.contains('\\')
        && !s.contains('\r')
        && !s.contains('\n')
    {
        Some(s.to_string())
    } else {
        None
    }
}

pub async fn change_language(
    Params(lang): Params<String>,
    Query(q): Query<ChangeLangQuery>,
    session: Session,
    site: Section<Site>,
) -> Redirect {
    let exists = db::query!("SELECT code FROM languages WHERE code = {lang} LIMIT 1")
        .scalar::<String>()
        .await
        .ok()
        .flatten();
    if let Some(code) = exists {
        session.put("lang", code);
    }
    let target = match safe_redirect_path(q.redirect.as_deref()) {
        Some(path) => format!("{}{}", site.base_url(), path),
        None => format!("{}/", site.base_url()),
    };
    Redirect::to(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_rejects_reserved_and_invalid_usernames() {
        assert_eq!(
            validate_register_username("admin"),
            Err("The username is reserved and cannot be used.")
        );
        assert_eq!(
            validate_register_username("api"),
            Err("The username is reserved and cannot be used.")
        );
        assert!(validate_register_username("ali_karimi").is_err());
        assert!(validate_register_username("").is_err());
        assert!(validate_register_username("alikarimi2026").is_ok());
    }

    #[test]
    fn safe_redirect_path_allows_only_same_origin_relative_paths() {
        assert_eq!(safe_redirect_path(Some("/pricing")), Some("/pricing".to_string()));
        assert_eq!(safe_redirect_path(Some("/blogs?page=2")), Some("/blogs?page=2".to_string()));
        assert_eq!(safe_redirect_path(Some("https://evil.com")), None);
        assert_eq!(safe_redirect_path(Some("//evil.com/phish")), None);
        assert_eq!(safe_redirect_path(Some("/\\evil.com")), None);
        assert_eq!(safe_redirect_path(Some("/ok\r\nLocation: x")), None);
        assert_eq!(safe_redirect_path(None), None);
    }

    #[test]
    fn package_experience_maps_job_expriences_not_skills() {
        let pkg = PackageRow {
            id: 1,
            title: Some("Pro".into()),
            price: 100.0,
            term: Some("monthly".into()),
            featured: Some("1".into()),
            is_trial: Some("0".into()),
            trial_days: Some(0),
            status: Some("1".into()),
            features: Some(r#"["Skill","Experience"]"#.into()),
            number_of_vcards: Some(0),
            number_of_blogs: Some(0),
            number_of_blog_categories: Some(0),
            number_of_services: Some(0),
            number_of_skills: Some(3),
            number_of_portfolios: Some(0),
            number_of_portfolio_categories: Some(0),
            number_of_languages: Some(1),
            number_of_job_expriences: Some(7),
            number_of_education: Some(2),
            themes: Some("[]".into()),
        };
        let all = vec!["Skill".to_string(), "Experience".to_string()];
        let has = |k: &str| k == "Skill" || k == "Experience";
        let items = map_package_feature_items(&pkg, &all, &has);
        let skill = items.iter().find(|v| v["key"] == "Skill").unwrap();
        let exp = items.iter().find(|v| v["key"] == "Experience").unwrap();
        assert_eq!(skill["note"], "(3)");
        assert_eq!(exp["note"], "(7)");
        assert_eq!(exp["checked"], true);
    }

    #[test]
    fn checkout_summary_formats_jalali_and_lifetime_for_fa() {
        assert_eq!(format_checkout_date(Some("fa"), "2026-03-21"), "۱ فروردین ۱۴۰۵");
        let life_fa = format_checkout_date(Some("fa"), "9999-12-31");
        assert!(!life_fa.contains("9999"));
        assert_ne!(life_fa, "31-12-9999");

        assert_eq!(format_checkout_date(Some("en"), "2026-03-21"), "21-03-2026");
        assert_eq!(format_checkout_date(Some("en"), "9999-12-31"), "31-12-9999");
    }
}
