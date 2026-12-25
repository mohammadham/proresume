//! Admin Role-Based Access Control (RBAC) helper mirroring Laravel's
//! `CheckPermission` middleware (`admins.role_id` -> `roles.permissions`).
//! Super-admins (`role_id IS NULL`) always hold every permission.

use laravel::db;

/// Pure permission matcher used by `admin_has_permission` and unit tests.
pub fn permissions_allow(role_id: Option<i64>, raw_permissions_json: Option<&str>, needed: &str) -> bool {
    if role_id.is_none() || role_id == Some(0) {
        return true;
    }
    let Some(raw) = raw_permissions_json else {
        return false;
    };
    let Ok(list) = serde_json::from_str::<Vec<String>>(raw) else {
        return false;
    };
    list.iter().any(|p| p == needed || p == "*")
}

/// Checks whether the admin identified by `admin_id` holds `permission`.
pub async fn admin_has_permission(admin_id: i64, permission: &str) -> bool {
    #[derive(Debug, db::FromRow)]
    struct RoleLookupRow {
        role_id: Option<i64>,
        permissions: Option<String>,
    }
    let row = db::query!(
        "SELECT a.role_id, CAST(r.permissions AS CHAR) AS permissions \
         FROM admins a LEFT JOIN roles r ON r.id = a.role_id \
         WHERE a.id = {admin_id} AND a.status = 1 LIMIT 1"
    )
    .select_one_as::<RoleLookupRow>()
    .await
    .ok()
    .flatten();
    match row {
        Some(r) => permissions_allow(r.role_id, r.permissions.as_deref(), permission),
        None => false,
    }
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
    }
}
