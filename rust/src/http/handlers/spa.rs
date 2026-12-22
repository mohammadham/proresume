use laravel::config::Section;
use laravel::db;
use laravel::axum::http::header;
use laravel::http::{IntoResponse, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::config::site::Site;

fn escape_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[derive(Debug, Serialize, db::FromRow)]
struct SpaSettingRow {
    website_title: Option<String>,
    favicon: Option<String>,
    base_color: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct LangRow {
    id: i64,
    code: String,
    rtl: i64,
}

async fn current_lang(session: &Session) -> LangRow {
    let lang = if let Some(code) = session.get::<String>("lang") {
        db::query!("SELECT id, code, rtl FROM languages WHERE code = {code} LIMIT 1")
            .select_one_as::<LangRow>()
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    match lang {
        Some(r) => r,
        None => db::query!("SELECT id, code, rtl FROM languages WHERE is_default = 1 LIMIT 1")
            .select_one_as::<LangRow>()
            .await
            .ok()
            .flatten()
            .unwrap_or(LangRow {
                id: 0,
                code: "en".to_string(),
                rtl: 0,
            }),
    }
}

/// Serves the SPA shell with the same head/script additions as SpaController.php.
pub async fn serve(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/public/react/index.html");
    let mut html = match tokio::fs::read_to_string(path).await {
        Ok(h) => h,
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                "<h3>React frontend build is missing.</h3><p>Run <code>cd frontend &amp;&amp; npm install &amp;&amp; npm run build</code>.</p>",
            )
                .into_response());
        }
    };
    let base = site.base_url();
    let lang = current_lang(&session).await;
    let rtl = lang.rtl;
    let lang_id = lang.id;
    let lang_code = escape_attr(&lang.code);
    let bs = match db::query!(
        "SELECT website_title, favicon, base_color FROM basic_settings WHERE language_id = {lang_id} LIMIT 1"
    )
    .select_one_as::<SpaSettingRow>()
    .await?
    {
        Some(row) => Some(row),
        None => db::query!(
            "SELECT website_title, favicon, base_color FROM basic_settings ORDER BY id ASC LIMIT 1"
        )
        .select_one_as::<SpaSettingRow>()
        .await?,
    };

    let base_attr = escape_attr(&base);
    let site_title = bs
        .as_ref()
        .and_then(|b| b.website_title.clone())
        .unwrap_or_else(|| "ProResume".to_string());
    let site_title_attr = escape_attr(&site_title);
    let og_desc = "Multi-tenant SaaS builder for personal websites, digital vCards, resumes/CVs, blogs, and online appointments.";
    let json_ld = json!({
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "Organization",
                "name": site_title,
                "url": format!("{}/", base),
            },
            {
                "@type": "WebSite",
                "name": site_title,
                "url": format!("{}/", base),
                "inLanguage": lang.code,
            }
        ]
    });
    let json_ld_safe = json_ld.to_string().replace("</", "<\\/");
    let og_locale = match lang.code.as_str() {
        "fa" => "fa_IR",
        "ar" => "ar_AR",
        _ => "en_US",
    };
    let mut head = format!(
        "<meta name=\"csrf-token\" content=\"{}\">\
         <meta name=\"description\" content=\"{}\">\
         <meta property=\"og:type\" content=\"website\">\
         <meta property=\"og:locale\" content=\"{}\">\
         <meta property=\"og:title\" content=\"{}\">\
         <meta property=\"og:description\" content=\"{}\">\
         <meta property=\"og:url\" content=\"{}/\">\
         <meta name=\"twitter:card\" content=\"summary_large_image\">\
         <meta name=\"twitter:title\" content=\"{}\">\
         <meta name=\"twitter:description\" content=\"{}\">\
         <link rel=\"canonical\" href=\"{}/\">\
         <link rel=\"alternate\" type=\"text/plain\" href=\"{}/llms.txt\" title=\"LLM Summary\">\
         <script type=\"application/ld+json\">{}</script>\
         <script>window.__SITEBASE__ = {};</script>",
        escape_attr(&session.token()),
        escape_attr(og_desc),
        og_locale,
        site_title_attr,
        escape_attr(og_desc),
        base_attr,
        site_title_attr,
        escape_attr(og_desc),
        base_attr,
        base_attr,
        json_ld_safe,
        json!(base)
    );
    if let Some(bs) = &bs {
        let favicon = escape_attr(&bs.favicon.clone().unwrap_or_default());
        let base_color = escape_attr(&bs.base_color.clone().unwrap_or_default());
        head.push_str(&format!(
            "<link rel=\"shortcut icon\" href=\"{}/assets/front/img/{}\" type=\"image/png\">",
            base_attr, favicon
        ));
        for css in ["plugin.min.css", "default.css", "style.css"] {
            head.push_str(&format!(
                "<link rel=\"stylesheet\" href=\"{}/assets/front/css/{}\">",
                base_attr, css
            ));
        }
        head.push_str(&format!(
            "<link href=\"{}/assets/front/css/style-base-color.php?color={}\" rel=\"stylesheet\">",
            base_attr, base_color
        ));
    }
    if rtl == 1 {
        head.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{}/assets/front/css/rtl-style.css\">",
            base_attr
        ));
    }
    head.push_str(
        "<link rel=\"preconnect\" href=\"https://fonts.googleapis.com\">\
         <link rel=\"preconnect\" href=\"https://fonts.gstatic.com\" crossorigin>\
         <link href=\"https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;500;600;700;800&family=Vazirmatn:wght@400;500;600;700;800&display=swap\" rel=\"stylesheet\">",
    );

    let mut scripts = String::new();
    for js in [
        "vendor/modernizr-3.6.0.min.js",
        "vendor/jquery-3.4.1.min.js",
        "plugin.min.js",
    ] {
        scripts.push_str(&format!(
            "<script src=\"{}/assets/front/js/{}\"></script>",
            base_attr, js
        ));
    }
    scripts.push_str(&format!(
        "<script>\"use strict\"; var rtl = {}; var mainurl = {}; var vap_pub_key = {};</script>",
        rtl,
        json!(base),
        json!(site.vapid_public_key)
    ));
    for js in ["enable-push.js", "main.js"] {
        scripts.push_str(&format!(
            "<script src=\"{}/assets/front/js/{}\"></script>",
            base_attr, js
        ));
    }

    let dir = if rtl == 1 { "rtl" } else { "ltr" };
    html = html.replace(
        "<html lang=\"en\">",
        &format!("<html lang=\"{}\" dir=\"{}\">", lang_code, dir),
    );
    html = html.replace("</head>", &format!("{}</head>", head));
    html = html.replace("</body>", &format!("{}</body>", scripts));
    html = html.replace("/REACTBASE/", &format!("{}/react/", base_attr));
    let title = escape_attr(
        &bs.as_ref()
            .and_then(|b| b.website_title.clone())
            .unwrap_or_default(),
    );
    html = html.replace("__SITE_TITLE__", &title);

    Ok((
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    )
        .into_response())
}
