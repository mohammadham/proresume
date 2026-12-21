//! SEO, GEO (Generative Engine Optimization), and AEO (Answer Engine Optimization)
//! endpoints generated dynamically from MariaDB:
//! - `GET /robots.txt`
//! - `GET /sitemap.xml` (static routes + blogs + dynamic pages + online tenant profiles)
//! - `GET /llms.txt` (structured AI/LLM crawler summary)

use laravel::axum::http::header;
use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Response};
use serde::Serialize;

use crate::config::site::Site;

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BrandRow {
    website_title: Option<String>,
    footer_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BlogSlugRow {
    id: i64,
    slug: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PageSlugRow {
    slug: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UserSlugRow {
    username: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct FaqRow {
    question: Option<String>,
    answer: Option<String>,
}

fn xml_esc(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// `GET /robots.txt`
pub async fn robots_txt(site: Section<Site>) -> laravel::Result<Response> {
    let base = site.base_url();
    let body = format!(
        "User-agent: *\n\
         Allow: /\n\
         Disallow: /admin/\n\
         Disallow: /user/\n\
         Disallow: /api/front/flash-clear\n\
         \n\
         Sitemap: {base}/sitemap.xml\n\
         # GEO / LLM manifest\n\
         # {base}/llms.txt\n"
    );
    Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], body).into_response())
}

/// `GET /sitemap.xml` — dynamic XML sitemap.
pub async fn sitemap_xml(site: Section<Site>) -> laravel::Result<Response> {
    let base = site.base_url();
    let mut urls: Vec<(String, &'static str)> = vec![
        (format!("{}/", base), "1.0"),
        (format!("{}/pricing", base), "0.9"),
        (format!("{}/website-templates", base), "0.8"),
        (format!("{}/cv-templates", base), "0.8"),
        (format!("{}/vcards", base), "0.8"),
        (format!("{}/users", base), "0.8"),
        (format!("{}/blogs", base), "0.8"),
        (format!("{}/faqs", base), "0.7"),
        (format!("{}/contact", base), "0.7"),
    ];

    let blogs = db::query!("SELECT id, slug FROM blogs ORDER BY id DESC LIMIT 100")
        .select_as::<BlogSlugRow>()
        .await
        .unwrap_or_default();
    for b in blogs {
        if let Some(slug) = b.slug.filter(|s| !s.is_empty()) {
            urls.push((format!("{}/blog/{}/{}", base, slug, b.id), "0.7"));
        }
    }

    let pages = db::query!("SELECT slug FROM pages WHERE status = 1 ORDER BY id DESC LIMIT 50")
        .select_as::<PageSlugRow>()
        .await
        .unwrap_or_default();
    for p in pages {
        if let Some(slug) = p.slug.filter(|s| !s.is_empty()) {
            urls.push((format!("{}/p/{}", base, slug), "0.6"));
        }
    }

    let users = db::query!(
        "SELECT username FROM users WHERE status = 1 AND online_status = 1 ORDER BY id DESC LIMIT 200"
    )
    .select_as::<UserSlugRow>()
    .await
    .unwrap_or_default();
    for u in users {
        if let Some(un) = u.username.filter(|s| !s.is_empty()) {
            urls.push((format!("{}/{}", base, un), "0.6"));
        }
    }

    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for (loc, prio) in urls {
        xml.push_str(&format!(
            "  <url><loc>{}</loc><priority>{}</priority></url>\n",
            xml_esc(&loc),
            prio
        ));
    }
    xml.push_str("</urlset>\n");
    Ok(([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], xml).into_response())
}

/// `GET /llms.txt` — GEO manifest for AI/answer engines.
pub async fn llms_txt(site: Section<Site>) -> laravel::Result<Response> {
    let base = site.base_url();
    let brand = db::query!("SELECT website_title, footer_text FROM basic_settings ORDER BY id ASC LIMIT 1")
        .select_one_as::<BrandRow>()
        .await
        .ok()
        .flatten();
    let title = brand
        .as_ref()
        .and_then(|b| b.website_title.clone())
        .unwrap_or_else(|| "ProResume".to_string());
    let summary = brand
        .as_ref()
        .and_then(|b| b.footer_text.clone())
        .unwrap_or_else(|| "Multi-tenant SaaS builder for personal websites, digital vCards, resumes/CVs, blogs, and online appointments.".to_string());

    let faqs = db::query!("SELECT question, CAST(answer AS CHAR) AS answer FROM faqs ORDER BY serial_number ASC LIMIT 10")
        .select_as::<FaqRow>()
        .await
        .unwrap_or_default();

    let mut out = format!(
        "# {title}\n\n\
         > {summary}\n\n\
         ## Key Pages\n\
         - [Home]({base}/)\n\
         - [Pricing Plans]({base}/pricing)\n\
         - [Website Templates]({base}/website-templates)\n\
         - [CV Templates]({base}/cv-templates)\n\
         - [vCard Templates]({base}/vcards)\n\
         - [Featured Users]({base}/users)\n\
         - [Blog]({base}/blogs)\n\
         - [FAQs]({base}/faqs)\n\
         - [Contact]({base}/contact)\n\
         - [Sitemap]({base}/sitemap.xml)\n\n"
    );

    if !faqs.is_empty() {
        out.push_str("## Frequently Asked Questions\n");
        for f in faqs {
            if let Some(q) = f.question.filter(|s| !s.trim().is_empty()) {
                let a = f.answer.unwrap_or_default().replace('\n', " ");
                out.push_str(&format!("- **{}**: {}\n", q.trim(), a.trim()));
            }
        }
    }

    Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], out).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_esc_escapes_all_entities() {
        assert_eq!(xml_esc("a&b<c>\"'"), "a&amp;b&lt;c&gt;&quot;&apos;");
    }
}
