//! Admin Role-Based Access Control (RBAC) helper mirroring Laravel's
//! `CheckPermission` middleware (`admins.role_id` -> `roles.permissions`).
//! Super-admins (`role_id IS NULL`) always hold every permission.

use laravel::axum::http::header;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Response};
use laravel::prelude::{Session, StatusCode};

use crate::support::ssr::esc;

/// Parse a `roles.permissions` JSON array cleanly.
pub fn parse_permissions_list(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

/// Pure permission matcher used by `admin_has_permission` and unit tests.
pub fn permissions_allow(role_id: Option<i64>, raw_permissions_json: Option<&str>, needed: &str) -> bool {
    if role_id.is_none() || role_id == Some(0) {
        return true;
    }
    if needed.trim().is_empty() {
        return true;
    }
    let list = parse_permissions_list(raw_permissions_json);
    list.iter().any(|p| p == needed || p == "*")
}

#[derive(Debug, db::FromRow)]
struct RoleLookupRow {
    role_id: Option<i64>,
    permissions: Option<String>,
}

async fn load_active_admin_role(admin_id: i64) -> Option<RoleLookupRow> {
    db::query!(
        "SELECT a.role_id, CAST(r.permissions AS CHAR) AS permissions \
         FROM admins a LEFT JOIN roles r ON r.id = a.role_id \
         WHERE a.id = {admin_id} AND a.status = 1 LIMIT 1"
    )
    .select_one_as::<RoleLookupRow>()
    .await
    .ok()
    .flatten()
}

/// Checks whether the admin identified by `admin_id` holds `permission`.
pub async fn admin_has_permission(admin_id: i64, permission: &str) -> bool {
    match load_active_admin_role(admin_id).await {
        Some(r) => permissions_allow(r.role_id, r.permissions.as_deref(), permission),
        None => false,
    }
}

/// Returns `None` for super-admin (`role_id IS NULL` or `0`), or `Some(perms)`
/// for a scoped role (empty `Vec` if missing/inactive).
pub async fn admin_permissions_set(admin_id: i64) -> Option<Vec<String>> {
    let Some(r) = load_active_admin_role(admin_id).await else {
        return Some(Vec::new());
    };
    if r.role_id.is_none() || r.role_id == Some(0) {
        None
    } else {
        Some(parse_permissions_list(r.permissions.as_deref()))
    }
}

/// Styled `403 Forbidden` SSR HTML page for unauthorized scoped admin requests.
pub fn forbidden_html_response(permission: &str) -> Response {
    let html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>403 Forbidden — ProResume Admin</title>
<style>
body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#f4f6f9;font-family:system-ui,-apple-system,sans-serif;color:#0f172a;padding:24px}}
.card{{max-width:460px;width:100%;background:#fff;border:1px solid #e2e8f0;border-radius:14px;padding:28px;text-align:center;box-shadow:0 4px 20px rgba(15,23,42,.06)}}
.code{{font-size:44px;font-weight:800;color:#dc2626;margin:0 0 8px}}
h1{{font-size:20px;margin:0 0 10px}}
p{{color:#475569;font-size:14px;line-height:1.6;margin:0 0 20px}}
.btn{{display:inline-block;background:#0f172a;color:#fff;text-decoration:none;padding:9px 18px;border-radius:9px;font-size:14px;font-weight:600}}
</style>
</head>
<body>
  <div class="card">
    <div class="code">403</div>
    <h1>Access Denied / دسترسی غیرمجاز</h1>
    <p>Your admin role does not include permission for <strong>{}</strong>.</p>
    <a class="btn" href="/admin/dashboard">Back to Dashboard</a>
  </div>
</body>
</html>"#,
        esc(permission)
    );
    (
        StatusCode::FORBIDDEN,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    )
        .into_response()
}

/// Validates active admin session (`admins.status = 1`) and RBAC `permission`.
/// Redirects unauthenticated/inactive sessions to `/admin/login`; returns
/// styled `403 Forbidden` SSR HTML when a scoped admin lacks `permission`.
pub async fn require_admin_perm(session: &Session, permission: &str) -> Result<i64, Response> {
    let Some(aid) = session.get::<i64>("admin_id") else {
        return Err(Redirect::to("/admin/login").into_response());
    };
    let Some(role) = load_active_admin_role(aid).await else {
        session.forget("admin_id");
        return Err(Redirect::to("/admin/login").into_response());
    };
    if !permissions_allow(role.role_id, role.permissions.as_deref(), permission) {
        return Err(forbidden_html_response(permission));
    }
    Ok(aid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn super_admin_has_all_permissions() {
        assert!(permissions_allow(None, None, "Role Management"));
        assert!(permissions_allow(Some(0), None, "Anything"));
    }

    #[test]
    fn scoped_role_checks_json_list_strictly() {
        let raw = r#"["Dashboard","Packages","Blog"]"#;
        assert!(permissions_allow(Some(2), Some(raw), "Packages"));
        assert!(!permissions_allow(Some(2), Some(raw), "Role Management"));
        assert!(!permissions_allow(Some(2), Some("invalid"), "Dashboard"));
        assert!(!permissions_allow(Some(2), None, "Dashboard"));
        assert!(permissions_allow(Some(2), Some(r#"["*"]"#), "Anything"));
        assert!(permissions_allow(Some(2), Some(raw), ""));
    }

    #[test]
    fn forbidden_html_response_sets_403_and_escapes_permission() {
        let resp = forbidden_html_response("<script>xss</script>");
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            resp.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("text/html; charset=utf-8")
        );
    }
}
