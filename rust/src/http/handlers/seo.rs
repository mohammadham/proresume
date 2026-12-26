//! SEO, GEO (Generative Engine Optimization), and AEO (Answer Engine Optimization)
//! endpoints generated dynamically from MariaDB:
//! - `GET /robots.txt`
//! - `GET /sitemap.xml` (static routes + blogs + dynamic pages + online tenant profiles)
//! - `GET /llms.txt` (structured AI/LLM crawler summary)

use std::collections::HashSet;

use laravel::axum::http::header;
use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Response};
use serde::Serialize;

use crate::config::site::Site;
use crate::support::{helpers, permissions};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BrandRow {
    website_title: Option<String>,
    footer_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BlogSlugRow {
    id: i64,
    slug: Option<String>,
    lastmod: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct PageSlugRow {
    slug: Option<String>,
    lastmod: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TenantSitemapRow {
    id: i64,
    username: Option<String>,
    lastmod: Option<String>,
    features: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TenantItemSlugRow {
    id: i64,
    username: Option<String>,
    slug: Option<String>,
    lastmod: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TenantVcardRow {
    id: i64,
    username: Option<String>,
    lastmod: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct FaqRow {
    question: Option<String>,
    answer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitemapEntry {
    pub loc: String,
    pub lastmod: Option<String>,
    pub priority: &'static str,
}

fn xml_esc(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn render_sitemap_xml(entries: &[SitemapEntry]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for e in entries {
        xml.push_str("  <url><loc>");
        xml.push_str(&xml_esc(&e.loc));
        xml.push_str("</loc>");
        if let Some(lm) = e.lastmod.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            xml.push_str("<lastmod>");
            xml.push_str(&xml_esc(lm));
            xml.push_str("</lastmod>");
        }
        xml.push_str("<priority>");
        xml.push_str(e.priority);
        xml.push_str("</priority></url>\n");
    }
    xml.push_str("</urlset>\n");
    xml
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

/// `GET /sitemap.xml` — dynamic XML sitemap with `<lastmod>` and tenant subpages.
pub async fn sitemap_xml(site: Section<Site>) -> laravel::Result<Response> {
    let base = site.base_url();
    let mut entries: Vec<SitemapEntry> = [
        ("/", "1.0"),
        ("/pricing", "0.9"),
        ("/website-templates", "0.8"),
        ("/cv-templates", "0.8"),
        ("/vcards", "0.8"),
        ("/users", "0.8"),
        ("/blogs", "0.8"),
        ("/faqs", "0.7"),
        ("/contact", "0.7"),
    ]
    .into_iter()
    .map(|(path, prio)| SitemapEntry {
        loc: format!("{base}{path}"),
        lastmod: None,
        priority: prio,
    })
    .collect();

    let blogs = db::query!(
        "SELECT id, slug, DATE_FORMAT(COALESCE(updated_at, created_at), '%Y-%m-%dT%H:%i:%sZ') AS lastmod \
         FROM blogs ORDER BY id DESC LIMIT 5000"
    )
    .select_as::<BlogSlugRow>()
    .await
    .unwrap_or_default();
    for b in blogs {
        if let Some(slug) = b.slug.filter(|s| !s.is_empty()) {
            entries.push(SitemapEntry {
                loc: format!("{}/blog/{}/{}", base, slug, b.id),
                lastmod: b.lastmod,
                priority: "0.7",
            });
        }
    }

    let pages = db::query!(
        "SELECT slug, DATE_FORMAT(COALESCE(updated_at, created_at), '%Y-%m-%dT%H:%i:%sZ') AS lastmod \
         FROM pages WHERE status = 1 ORDER BY id DESC LIMIT 5000"
    )
    .select_as::<PageSlugRow>()
    .await
    .unwrap_or_default();
    for p in pages {
        if let Some(slug) = p.slug.filter(|s| !s.is_empty()) {
            entries.push(SitemapEntry {
                loc: format!("{}/p/{}", base, slug),
                lastmod: p.lastmod,
                priority: "0.6",
            });
        }
    }

    let users = db::query!(
        "SELECT u.id, u.username, \
                DATE_FORMAT(COALESCE(u.updated_at, u.created_at), '%Y-%m-%dT%H:%i:%sZ') AS lastmod, \
                CAST(p.features AS CHAR) AS features \
         FROM users u \
         JOIN memberships m ON m.user_id = u.id AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE() \
         JOIN packages p ON p.id = m.package_id \
         WHERE u.status = 1 AND u.online_status = 1 \
         ORDER BY u.id DESC LIMIT 5000"
    )
    .select_as::<TenantSitemapRow>()
    .await
    .unwrap_or_default();

    let mut seen_uids: HashSet<i64> = HashSet::new();
    let mut service_uids: HashSet<i64> = HashSet::new();
    let mut portfolio_uids: HashSet<i64> = HashSet::new();
    let mut blog_uids: HashSet<i64> = HashSet::new();
    let mut vcard_uids: HashSet<i64> = HashSet::new();

    for u in users {
        if !seen_uids.insert(u.id) {
            continue;
        }
        let Some(un) = u.username.filter(|s| !s.is_empty() && !helpers::is_reserved_slug(s)) else {
            continue;
        };
        let feats = permissions::parse_features(u.features.as_deref());
        entries.push(SitemapEntry {
            loc: format!("{}/{}", base, un),
            lastmod: u.lastmod.clone(),
            priority: "0.6",
        });
        if permissions::has_feature(&feats, "Service") {
            service_uids.insert(u.id);
            entries.push(SitemapEntry {
                loc: format!("{}/{}/services", base, un),
                lastmod: u.lastmod.clone(),
                priority: "0.5",
            });
        }
        if permissions::has_feature(&feats, "Portfolio") {
            portfolio_uids.insert(u.id);
            entries.push(SitemapEntry {
                loc: format!("{}/{}/portfolios", base, un),
                lastmod: u.lastmod.clone(),
                priority: "0.5",
            });
        }
        if permissions::has_feature(&feats, "Blog") {
            blog_uids.insert(u.id);
            entries.push(SitemapEntry {
                loc: format!("{}/{}/blogs", base, un),
                lastmod: u.lastmod.clone(),
                priority: "0.5",
            });
        }
        if permissions::has_feature(&feats, "vCard") {
            vcard_uids.insert(u.id);
        }
    }

    if !service_uids.is_empty() {
        let rows = db::query!(
            "SELECT s.id, u.username, s.slug, \
                    DATE_FORMAT(COALESCE(s.updated_at, s.created_at), '%Y-%m-%dT%H:%i:%sZ') AS lastmod \
             FROM user_services s \
             JOIN users u ON u.id = s.user_id \
             WHERE u.status = 1 AND u.online_status = 1 \
               AND COALESCE(s.detail_page, 1) = 1 \
               AND EXISTS (SELECT 1 FROM memberships m WHERE m.user_id = u.id AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE()) \
             ORDER BY s.id DESC LIMIT 5000"
        )
        .select_as::<TenantItemSlugRow>()
        .await
        .unwrap_or_default();
        for r in rows {
            if let Some(un) = r.username.filter(|s| !s.is_empty() && !helpers::is_reserved_slug(s)) {
                let slug = r.slug.filter(|s| !s.is_empty()).unwrap_or_else(|| "service".to_string());
                entries.push(SitemapEntry {
                    loc: format!("{}/{}/service/{}/{}", base, un, slug, r.id),
                    lastmod: r.lastmod,
                    priority: "0.5",
                });
            }
        }
    }

    if !portfolio_uids.is_empty() {
        let rows = db::query!(
            "SELECT p.id, u.username, p.slug, \
                    DATE_FORMAT(COALESCE(p.updated_at, p.created_at), '%Y-%m-%dT%H:%i:%sZ') AS lastmod \
             FROM user_portfolios p \
             JOIN users u ON u.id = p.user_id \
             WHERE u.status = 1 AND u.online_status = 1 \
               AND EXISTS (SELECT 1 FROM memberships m WHERE m.user_id = u.id AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE()) \
             ORDER BY p.id DESC LIMIT 5000"
        )
        .select_as::<TenantItemSlugRow>()
        .await
        .unwrap_or_default();
        for r in rows {
            if let Some(un) = r.username.filter(|s| !s.is_empty() && !helpers::is_reserved_slug(s)) {
                let slug = r.slug.filter(|s| !s.is_empty()).unwrap_or_else(|| "portfolio".to_string());
                entries.push(SitemapEntry {
                    loc: format!("{}/{}/portfolio/{}/{}", base, un, slug, r.id),
                    lastmod: r.lastmod,
                    priority: "0.5",
                });
            }
        }
    }

    if !blog_uids.is_empty() {
        let rows = db::query!(
            "SELECT b.id, u.username, b.slug, \
                    DATE_FORMAT(COALESCE(b.updated_at, b.created_at), '%Y-%m-%dT%H:%i:%sZ') AS lastmod \
             FROM user_blogs b \
             JOIN users u ON u.id = b.user_id \
             WHERE u.status = 1 AND u.online_status = 1 \
               AND EXISTS (SELECT 1 FROM memberships m WHERE m.user_id = u.id AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE()) \
             ORDER BY b.id DESC LIMIT 5000"
        )
        .select_as::<TenantItemSlugRow>()
        .await
        .unwrap_or_default();
        for r in rows {
            if let Some(un) = r.username.filter(|s| !s.is_empty() && !helpers::is_reserved_slug(s)) {
                let slug = r.slug.filter(|s| !s.is_empty()).unwrap_or_else(|| "post".to_string());
                entries.push(SitemapEntry {
                    loc: format!("{}/{}/blog/{}/{}", base, un, slug, r.id),
                    lastmod: r.lastmod,
                    priority: "0.5",
                });
            }
        }
    }

    if !vcard_uids.is_empty() {
        let rows = db::query!(
            "SELECT v.id, u.username, \
                    DATE_FORMAT(COALESCE(v.updated_at, v.created_at), '%Y-%m-%dT%H:%i:%sZ') AS lastmod \
             FROM user_vcards v \
             JOIN users u ON u.id = v.user_id \
             WHERE v.status = 1 AND u.status = 1 AND u.online_status = 1 \
               AND EXISTS (SELECT 1 FROM memberships m WHERE m.user_id = u.id AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE()) \
             ORDER BY v.id DESC LIMIT 5000"
        )
        .select_as::<TenantVcardRow>()
        .await
        .unwrap_or_default();
        for r in rows {
            if let Some(un) = r.username.filter(|s| !s.is_empty() && !helpers::is_reserved_slug(s)) {
                entries.push(SitemapEntry {
                    loc: format!("{}/{}/vcard/{}", base, un, r.id),
                    lastmod: r.lastmod,
                    priority: "0.5",
                });
            }
        }
    }

    let xml = render_sitemap_xml(&entries);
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

    #[test]
    fn render_sitemap_xml_includes_lastmod_and_escapes_locs() {
        let entries = vec![
            SitemapEntry {
                loc: "https://proresume.ir/".to_string(),
                lastmod: None,
                priority: "1.0",
            },
            SitemapEntry {
                loc: "https://proresume.ir/ali/service/a&b/1".to_string(),
                lastmod: Some("2026-12-25T10:00:00Z".to_string()),
                priority: "0.5",
            },
        ];
        let xml = render_sitemap_xml(&entries);
        assert!(xml.contains("<loc>https://proresume.ir/</loc><priority>1.0</priority>"));
        assert!(!xml.contains("<lastmod></lastmod>"));
        assert!(xml.contains("<loc>https://proresume.ir/ali/service/a&amp;b/1</loc><lastmod>2026-12-25T10:00:00Z</lastmod><priority>0.5</priority>"));
    }
}
