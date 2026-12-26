//! Custom Domains (User & Admin) and Admin Social Links (SSR).

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::ssr::{
    admin_nav_filtered, esc, panel_brand, render_panel, render_panel_with_impersonation, user_nav,
    PanelPage,
};
use crate::support::{helpers, permissions, rbac};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    username: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct DomainRow {
    id: i64,
    user_id: i64,
    requested_domain: Option<String>,
    current_domain: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SocialRow {
    id: i64,
    icon: Option<String>,
    url: Option<String>,
    serial_number: i64,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!(
        "SELECT id, first_name, last_name FROM users WHERE id = {uid} AND status = 1 LIMIT 1"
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

async fn require_admin_perm(
    session: &Session,
    permission: &str,
) -> Result<(AdminSessionRow, Option<Vec<String>>), Response> {
    let aid = rbac::require_admin_perm(session, permission).await?;
    let row = db::query!("SELECT id, username, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>()
        .await
        .ok()
        .flatten()
        .unwrap_or(AdminSessionRow {
            id: aid,
            username: Some("Admin".to_string()),
            status: 1,
        });
    let perms = rbac::admin_permissions_set(aid).await;
    Ok((row, perms))
}

pub fn normalize_domain(raw: &str) -> Option<String> {
    let mut cleaned = raw.trim().to_ascii_lowercase();
    if let Some(rest) = cleaned.strip_prefix("https://") {
        cleaned = rest.to_string();
    } else if let Some(rest) = cleaned.strip_prefix("http://") {
        cleaned = rest.to_string();
    }
    cleaned = cleaned.trim_end_matches('/').to_string();
    if cleaned.is_empty()
        || cleaned.len() > 253
        || cleaned.contains('/')
        || cleaned.contains('\\')
        || cleaned.contains(' ')
        || cleaned.contains(':')
        || cleaned.contains('@')
        || cleaned.contains('?')
        || cleaned.contains('#')
        || cleaned.starts_with('.')
        || cleaned.ends_with('.')
        || cleaned.contains("..")
    {
        return None;
    }
    let labels: Vec<&str> = cleaned.split('.').collect();
    if labels.len() < 2 {
        return None;
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return None;
        }
    }
    let tld = labels[labels.len() - 1];
    let valid_tld = tld.len() >= 2
        && (tld.bytes().all(|b| b.is_ascii_alphabetic()) || tld.starts_with("xn--"));
    if !valid_tld {
        return None;
    }
    Some(cleaned)
}

fn domain_badge(status: i64) -> &'static str {
    match status {
        1 => "<span class=\"badge badge-ok\">Connected</span>",
        0 => "<span class=\"badge badge-warn\">Pending</span>",
        _ => "<span class=\"badge badge-err\">Rejected</span>",
    }
}

/// `GET /user/domains`
pub async fn user_domains_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let feature_gate = permissions::require_user_feature(uid, "Custom Domain").await;

    let rows = db::query!(
        "SELECT id, user_id, requested_domain, current_domain, status FROM user_custom_domains WHERE user_id = {uid} ORDER BY id DESC"
    )
    .select_as::<DomainRow>()
    .await?;
    let mut html = String::new();
    for r in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&r.requested_domain.clone().unwrap_or_default()),
            esc(&r.current_domain.clone().unwrap_or_default()),
            domain_badge(r.status),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"3\">No custom domain requests yet.</td></tr>");
    }

    let request_card = match feature_gate {
        Ok(()) => format!(
            r#"<div class="card"><h3>Request Custom Domain</h3>
<form method="post" action="/user/domains/request"><input type="hidden" name="_token" value="{csrf}">
  <div class="field"><label>Domain (e.g. portfolio.example.com)</label><input name="custom_domain" placeholder="portfolio.example.com" required></div>
  <button class="btn" type="submit">Submit Request</button>
</form></div>"#,
            csrf = esc(&csrf),
        ),
        Err(msg) => format!(
            r#"<div class="card"><div class="alert alert-err">{}</div><a class="btn" href="/user/package-extend">Upgrade / Extend Package</a></div>"#,
            esc(&msg)
        ),
    };

    let body = format!(
        r#"{request_card}
<div class="card"><div class="table-wrap"><table><thead><tr><th>Requested</th><th>Current</th><th>Status</th></tr></thead><tbody>{html}</tbody></table></div></div>"#
    );
    let nav = user_nav("domains", rtl);
    let uname = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    );
    let imp = session.get::<String>("impersonated_username");
    Ok(render_panel_with_impersonation(
        &PanelPage {
            title: "Custom Domain",
            brand: &brand,
            user_name: uname.trim(),
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
        imp.as_deref(),
    ))
}

/// `POST /user/domains/request`
pub async fn user_domains_request(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    if let Err(msg) = permissions::require_user_feature(uid, "Custom Domain").await {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/domains").into_response());
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let Some(domain) = f.get("custom_domain").and_then(|s| normalize_domain(s)) else {
        session.flash("error", "Please enter a valid domain name (e.g. portfolio.example.com).");
        return Ok(Redirect::to("/user/domains").into_response());
    };
    let main_host = site.safe_host().to_ascii_lowercase();
    if !main_host.is_empty()
        && (domain == main_host || domain.ends_with(&format!(".{}", main_host)))
    {
        session.flash("error", "Platform subdomains cannot be requested as a custom domain.");
        return Ok(Redirect::to("/user/domains").into_response());
    }
    let dup = db::query!(
        "SELECT COUNT(*) FROM user_custom_domains \
         WHERE (LOWER(requested_domain) = {domain} OR LOWER(current_domain) = {domain}) \
           AND status IN (0, 1)"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if dup > 0 {
        session.flash("error", "This domain is already registered or pending approval.");
        return Ok(Redirect::to("/user/domains").into_response());
    }
    db::query!(
        "INSERT INTO user_custom_domains (user_id, requested_domain, status, created_at, updated_at) \
         VALUES ({uid}, {domain}, 0, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Custom domain request submitted.");
    Ok(Redirect::to("/user/domains").into_response())
}

/// `GET /admin/domains`
pub async fn admin_domains_index(
    session: Session,
    _site: Section<Site>,
) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Custom Domains").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, user_id, requested_domain, current_domain, status FROM user_custom_domains ORDER BY id DESC LIMIT 100"
    )
    .select_as::<DomainRow>()
    .await?;
    let mut html = String::new();
    for r in &rows {
        let sel0 = if r.status == 0 { " selected" } else { "" };
        let sel1 = if r.status == 1 { " selected" } else { "" };
        let sel2 = if r.status == 2 { " selected" } else { "" };
        html.push_str(&format!(
            "<tr><td>{}</td><td>User #{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/domains/{}/status\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\">\
             <select name=\"status\"><option value=\"0\"{}>Pending</option><option value=\"1\"{}>Connected</option><option value=\"2\"{}>Rejected</option></select>\
             <button class=\"btn btn-outline\" type=\"submit\">Save</button></form></td></tr>",
            r.id,
            r.user_id,
            esc(&r.requested_domain.clone().unwrap_or_default()),
            esc(&r.current_domain.clone().unwrap_or_default()),
            domain_badge(r.status),
            r.id,
            esc(&csrf),
            sel0,
            sel1,
            sel2,
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"6\">No domain requests.</td></tr>");
    }
    let body = format!(
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>#</th><th>User</th><th>Requested</th><th>Current</th><th>Status</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div></div>",
        html
    );
    let nav = admin_nav_filtered("domains", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Custom Domains",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /admin/domains/{id}/status`
pub async fn admin_domains_status(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Custom Domains").await {
        return Ok(r);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let st: i64 = f.get("status").and_then(|s| s.parse().ok()).unwrap_or(0).clamp(0, 2);
    if st == 1 {
        db::query!(
            "UPDATE user_custom_domains SET status = 1, current_domain = requested_domain, updated_at = NOW() WHERE id = {id}"
        )
        .update()
        .await?;
    } else {
        db::query!("UPDATE user_custom_domains SET status = {st}, updated_at = NOW() WHERE id = {id}")
            .update()
            .await?;
    }
    session.flash("success", "Domain status updated.");
    Ok(Redirect::to("/admin/domains").into_response())
}

/// `GET /admin/socials`
pub async fn admin_socials_index(
    session: Session,
    _site: Section<Site>,
) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Footer").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, icon, url, serial_number FROM socials ORDER BY serial_number ASC, id ASC")
        .select_as::<SocialRow>()
        .await?;
    let mut html = String::new();
    for s in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/admin/socials/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            s.id,
            esc(&s.icon.clone().unwrap_or_default()),
            esc(&s.url.clone().unwrap_or_default()),
            s.serial_number,
            s.id,
            esc(&csrf),
        ));
    }
    let body = format!(
        r#"<div class="card"><h3>Add Social Link</h3>
<form method="post" action="/admin/socials/store"><input type="hidden" name="_token" value="{csrf}">
<div class="form-grid">
  <div class="field"><label>Icon Class *</label><input name="icon" placeholder="fab fa-telegram" required></div>
  <div class="field"><label>URL *</label><input type="url" name="url" placeholder="https://t.me/..." required></div>
  <div class="field"><label>Order</label><input type="number" name="serial_number" value="1"></div>
</div><button class="btn" type="submit">Add Social</button></form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>#</th><th>Icon</th><th>URL</th><th>Order</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        csrf = esc(&csrf),
    );
    let nav = admin_nav_filtered("socials", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Social Links",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /admin/socials/store`
pub async fn admin_socials_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Footer").await {
        return Ok(r);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let icon = f.get("icon").map(|s| s.trim()).unwrap_or("");
    let raw_url = f.get("url").map(|s| s.trim()).unwrap_or("");
    let safe_url = helpers::safe_http_url(raw_url, false);
    if icon.is_empty() || safe_url == "#" {
        session.flash("error", "Icon and a valid http(s) URL are required.");
        return Ok(Redirect::to("/admin/socials").into_response());
    }
    let serial: i64 = f.get("serial_number").and_then(|s| s.parse().ok()).unwrap_or(1);
    db::query!("INSERT INTO socials (icon, url, serial_number) VALUES ({icon}, {safe_url}, {serial})")
        .insert()
        .await?;
    session.flash("success", "Social link added.");
    Ok(Redirect::to("/admin/socials").into_response())
}

/// `POST /admin/socials/{id}/delete`
pub async fn admin_socials_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Footer").await {
        return Ok(r);
    }
    db::query!("DELETE FROM socials WHERE id = {id}").delete().await?;
    session.flash("success", "Social link deleted.");
    Ok(Redirect::to("/admin/socials").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_domain_strips_scheme_and_rejects_invalid() {
        assert_eq!(normalize_domain("https://Example.COM/"), Some("example.com".to_string()));
        assert_eq!(normalize_domain("http://sub.site.ir"), Some("sub.site.ir".to_string()));
        assert_eq!(normalize_domain("not a domain"), None);
        assert_eq!(normalize_domain("localhost"), None);
        assert_eq!(normalize_domain("127.0.0.1"), None);
        assert_eq!(normalize_domain("evil.com/path"), None);
        assert_eq!(normalize_domain("-bad.example.com"), None);
        assert_eq!(normalize_domain("bad..example.com"), None);
    }
}
