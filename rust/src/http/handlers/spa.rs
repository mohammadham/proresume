use laravel::config::Section;
use laravel::db;
use laravel::axum::http::header;
use laravel::http::{IntoResponse, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::config::site::Site;

#[derive(Debug, Serialize, db::FromRow)]
struct SpaSettingRow {
    website_title: Option<String>,
    favicon: Option<String>,
    base_color: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct RtlRow {
    rtl: i64,
}

async fn current_rtl(session: &Session) -> i64 {
    let lang = if let Some(code) = session.get::<String>("lang") {
        db::query!("SELECT rtl FROM languages WHERE code = {code} LIMIT 1")
            .select_one_as::<RtlRow>()
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    match lang {
        Some(r) => r.rtl,
        None => db::query!("SELECT rtl FROM languages WHERE is_default = 1 LIMIT 1")
            .select_one_as::<RtlRow>()
            .await
            .ok()
            .flatten()
            .map(|r| r.rtl)
            .unwrap_or(0),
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
    let rtl = current_rtl(&session).await;
    let bs = db::query!(
        "SELECT website_title, favicon, base_color FROM basic_settings LIMIT 1"
    )
    .select_one_as::<SpaSettingRow>()
    .await?;

    let mut head = String::from(
        "<meta name=\"csrf-token\" content=\"",
    );
    head.push_str(&session.token());
    head.push_str("\"><script>window.__SITEBASE__ = \"__SITEBASE__\";</script>");
    if let Some(bs) = &bs {
        let favicon = bs.favicon.clone().unwrap_or_default();
        let base_color = bs.base_color.clone().unwrap_or_default();
        head.push_str(&format!(
            "<link rel=\"shortcut icon\" href=\"{}/assets/front/img/{}\" type=\"image/png\">",
            base, favicon
        ));
        head.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{}/assets/front/css/plugin.min.css\">",
            base
        ));
        head.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{}/assets/front/css/default.css\">",
            base
        ));
        head.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{}/assets/front/css/style.css\">",
            base
        ));
        head.push_str(&format!(
            "<link href=\"{}/assets/front/css/style-base-color.php?color={}\" rel=\"stylesheet\">",
            base, base_color
        ));
    }
    if rtl == 1 {
        head.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{}/assets/front/css/rtl-style.css\">",
            base
        ));
    }

    let mut scripts = String::new();
    scripts.push_str(&format!(
        "<script src=\"{}/assets/front/js/vendor/modernizr-3.6.0.min.js\"></script>",
        base
    ));
    scripts.push_str(&format!(
        "<script src=\"{}/assets/front/js/vendor/jquery-3.4.1.min.js\"></script>",
        base
    ));
    scripts.push_str(&format!(
        "<script src=\"{}/assets/front/js/plugin.min.js\"></script>",
        base
    ));
    scripts.push_str(&format!(
        "<script>\"use strict\"; var rtl = {}; var mainurl = {}; var vap_pub_key = {};</script>",
        rtl,
        json!(base),
        json!(site.vapid_public_key)
    ));
    scripts.push_str(&format!(
        "<script src=\"{}/assets/front/js/enable-push.js\"></script>",
        base
    ));
    scripts.push_str(&format!(
        "<script src=\"{}/assets/front/js/main.js\"></script>",
        base
    ));

    html = html.replace("</head>", &format!("{}</head>", head));
    html = html.replace("</body>", &format!("{}</body>", scripts));
    html = html.replace("\"__SITEBASE__\"", &json!(base).to_string());
    html = html.replace("/REACTBASE/", &format!("{}/react/", base));
    let title = bs
        .as_ref()
        .and_then(|b| b.website_title.clone())
        .unwrap_or_default()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    html = html.replace("__SITE_TITLE__", &title);

    Ok((
        [(
            laravel::axum::http::header::CONTENT_TYPE,
            "text/html; charset=utf-8",
        )],
        html,
    )
        .into_response())
}
