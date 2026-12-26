//! Admin Roles & Staff Accounts CRUD (SSR, zero Node/React dependency).

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::config::site::Site;
use crate::support::{helpers, rbac};

#[derive(Debug, Clone, db::FromRow)]
struct AdminImageRow {
    image: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct RoleCheckRow {
    id: i64,
}

#[laravel::input]
#[validate(anyone)]
pub struct AdminCreateInput {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub username: Option<String>,
    pub email: Option<String>,
    pub password: Option<String>,
    pub role_id: Option<String>,
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct AdminUpdateInput {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub username: Option<String>,
    pub email: Option<String>,
    pub password: Option<String>,
    pub role_id: Option<String>,
    pub image: Option<UploadedFile>,
}

pub fn extract_permissions_json(parsed: &Value) -> Result<String, &'static str> {
    let raw_val = match parsed.get("permissions") {
        Some(v) => v,
        None => return Ok("[]".to_string()),
    };
    let list: Vec<String> = match raw_val {
        Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()))
            .map(|s| s.to_string())
            .collect(),
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else if trimmed.starts_with('[') {
                let Ok(arr) = serde_json::from_str::<Vec<String>>(trimmed) else {
                    return Err("Permissions must be a valid JSON array.");
                };
                arr.into_iter()
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect()
            } else {
                vec![trimmed.to_string()]
            }
        }
        _ => return Err("Permissions must be a valid array."),
    };
    let mut deduped = Vec::new();
    for item in list {
        if !deduped.contains(&item) {
            deduped.push(item);
        }
    }
    Ok(serde_json::to_string(&deduped).unwrap_or_else(|_| "[]".to_string()))
}

pub fn can_delete_admin(acting_admin_id: i64, target_admin_id: i64) -> Result<(), &'static str> {
    if target_admin_id == 1 {
        return Err("You cannot delete the super-admin account.");
    }
    if acting_admin_id == target_admin_id {
        return Err("You cannot delete your own admin account.");
    }
    Ok(())
}

/// `POST /admin/roles/store`
pub async fn roles_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Role Management").await {
        return Ok(r);
    }
    let parsed = request.parse::<Value>().unwrap_or(Value::Null);
    let name = parsed
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() {
        session.flash("error", "Role name is required.");
        return Ok(Redirect::to("/admin/roles").into_response());
    }
    let permissions = match extract_permissions_json(&parsed) {
        Ok(p) => p,
        Err(msg) => {
            session.flash("error", msg);
            return Ok(Redirect::to("/admin/roles").into_response());
        }
    };
    db::query!(
        "INSERT INTO roles (name, permissions, created_at, updated_at) VALUES ({name}, {permissions}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Role created.");
    Ok(Redirect::to("/admin/roles").into_response())
}

/// `POST /admin/roles/{id}/update`
pub async fn roles_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Role Management").await {
        return Ok(r);
    }
    let parsed = request.parse::<Value>().unwrap_or(Value::Null);
    let name = parsed
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() {
        session.flash("error", "Role name is required.");
        return Ok(Redirect::to("/admin/roles").into_response());
    }
    let permissions = match extract_permissions_json(&parsed) {
        Ok(p) => p,
        Err(msg) => {
            session.flash("error", msg);
            return Ok(Redirect::to("/admin/roles").into_response());
        }
    };
    db::query!(
        "UPDATE roles SET name = {name}, permissions = {permissions}, updated_at = NOW() WHERE id = {id}"
    )
    .update()
    .await?;
    session.flash("success", "Role and permissions updated.");
    Ok(Redirect::to("/admin/roles").into_response())
}

/// `POST /admin/roles/{id}/delete`
pub async fn roles_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Role Management").await {
        return Ok(r);
    }
    let assigned = db::query!("SELECT COUNT(*) FROM admins WHERE role_id = {id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if assigned > 0 {
        session.flash(
            "error",
            "Cannot delete role while admins are still assigned to it.",
        );
        return Ok(Redirect::to("/admin/roles").into_response());
    }
    db::query!("DELETE FROM roles WHERE id = {id}").delete().await?;
    session.flash("success", "Role deleted.");
    Ok(Redirect::to("/admin/roles").into_response())
}

/// `POST /admin/admins/store`
pub async fn admins_store(
    session: Session,
    _site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Admins Management").await {
        return Ok(r);
    }
    let input = match request.validate::<AdminCreateInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid form submission.");
            return Ok(Redirect::to("/admin/admins").into_response());
        }
    };
    let first_name = input.first_name.as_deref().unwrap_or("").trim();
    let last_name = input.last_name.as_deref().unwrap_or("").trim();
    let username = input.username.as_deref().unwrap_or("").trim();
    let email = input.email.as_deref().unwrap_or("").trim();
    let password = input.password.as_deref().unwrap_or("");
    let role_id: i64 = input
        .role_id
        .as_deref()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);

    if first_name.is_empty() || last_name.is_empty() || username.is_empty() {
        session.flash("error", "First name, last name, and username are required.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    if !helpers::is_valid_email(email) {
        session.flash("error", "Please provide a valid email address.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    if password.chars().count() < 8 {
        session.flash("error", "Password must be at least 8 characters.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    if role_id <= 0
        || db::query!("SELECT id FROM roles WHERE id = {role_id} LIMIT 1")
            .select_one_as::<RoleCheckRow>()
            .await?
            .is_none()
    {
        session.flash("error", "Please select a valid role.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    let dup = db::query!(
        "SELECT COUNT(*) FROM admins WHERE username = {username} OR email = {email}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if dup > 0 {
        session.flash("error", "Username or email is already taken by another admin.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }

    let image_name = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/admin/img/propics",
                "adm",
                false,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(name) => Some(name),
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/admins").into_response());
                }
            }
        } else {
            None
        }
    } else {
        None
    };

    let pw_hash = laravel::hash::make(password).await?;
    db::query!(
        "INSERT INTO admins (role_id, username, email, first_name, last_name, image, password, status, created_at, updated_at) \
         VALUES ({role_id}, {username}, {email}, {first_name}, {last_name}, {image_name}, {pw_hash}, 1, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Staff admin created.");
    Ok(Redirect::to("/admin/admins").into_response())
}

/// `POST /admin/admins/{id}/update`
pub async fn admins_update(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Admins Management").await {
        return Ok(r);
    }
    let existing = db::query!("SELECT image FROM admins WHERE id = {id} LIMIT 1")
        .select_one_as::<AdminImageRow>()
        .await?;
    let Some(existing) = existing else {
        session.flash("error", "Admin not found.");
        return Ok(Redirect::to("/admin/admins").into_response());
    };
    let input = match request.validate::<AdminUpdateInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid form submission.");
            return Ok(Redirect::to("/admin/admins").into_response());
        }
    };
    let first_name = input.first_name.as_deref().unwrap_or("").trim();
    let last_name = input.last_name.as_deref().unwrap_or("").trim();
    let username = input.username.as_deref().unwrap_or("").trim();
    let email = input.email.as_deref().unwrap_or("").trim();
    let password = input.password.as_deref().unwrap_or("");
    let role_id_opt: Option<i64> = if id == 1 {
        None
    } else {
        let rid = input
            .role_id
            .as_deref()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(0);
        if rid <= 0
            || db::query!("SELECT id FROM roles WHERE id = {rid} LIMIT 1")
                .select_one_as::<RoleCheckRow>()
                .await?
                .is_none()
        {
            session.flash("error", "Please select a valid role.");
            return Ok(Redirect::to("/admin/admins").into_response());
        }
        Some(rid)
    };
    if first_name.is_empty() || last_name.is_empty() || username.is_empty() || !helpers::is_valid_email(email) {
        session.flash("error", "First name, last name, username, and a valid email are required.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    let dup = db::query!(
        "SELECT COUNT(*) FROM admins WHERE id <> {id} AND (username = {username} OR email = {email})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if dup > 0 {
        session.flash("error", "Username or email is already taken.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    if !password.is_empty() && password.chars().count() < 8 {
        session.flash("error", "New password must be at least 8 characters.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }

    let new_image = if let Some(file) = &input.image {
        if file.size() > 0 {
            match helpers::save_validated_image_upload(
                file,
                "assets/admin/img/propics",
                "adm",
                false,
                5 * 1024 * 1024,
            )
            .await
            {
                Ok(name) => {
                    if let Some(old) = existing.image.as_deref() {
                        helpers::delete_stored_upload_if_local("assets/admin/img/propics", old).await;
                    }
                    Some(name)
                }
                Err(msg) => {
                    session.flash("error", msg);
                    return Ok(Redirect::to("/admin/admins").into_response());
                }
            }
        } else {
            existing.image
        }
    } else {
        existing.image
    };

    if !password.is_empty() {
        let pw_hash = laravel::hash::make(password).await?;
        db::query!(
            "UPDATE admins SET role_id = {role_id_opt}, username = {username}, email = {email}, \
             first_name = {first_name}, last_name = {last_name}, image = {new_image}, password = {pw_hash}, updated_at = NOW() \
             WHERE id = {id}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "UPDATE admins SET role_id = {role_id_opt}, username = {username}, email = {email}, \
             first_name = {first_name}, last_name = {last_name}, image = {new_image}, updated_at = NOW() \
             WHERE id = {id}"
        )
        .update()
        .await?;
    }
    session.flash("success", "Admin account updated.");
    Ok(Redirect::to("/admin/admins").into_response())
}

/// `POST /admin/admins/{id}/toggle`
pub async fn admins_toggle(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let aid = match rbac::require_admin_perm(&session, "Admins Management").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    if id == 1 {
        session.flash("error", "You cannot disable the super-admin account.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    if aid == id {
        session.flash("error", "You cannot disable your own admin account.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    db::query!("UPDATE admins SET status = IF(status = 1, 0, 1), updated_at = NOW() WHERE id = {id}")
        .update()
        .await?;
    session.flash("success", "Admin status toggled.");
    Ok(Redirect::to("/admin/admins").into_response())
}

/// `POST /admin/admins/{id}/delete`
pub async fn admins_delete(
    session: Session,
    _site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let aid = match rbac::require_admin_perm(&session, "Admins Management").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    if let Err(msg) = can_delete_admin(aid, id) {
        session.flash("error", msg);
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    if let Some(old) = db::query!("SELECT image FROM admins WHERE id = {id} LIMIT 1")
        .select_one_as::<AdminImageRow>()
        .await?
        .and_then(|r| r.image)
    {
        helpers::delete_stored_upload_if_local("assets/admin/img/propics", &old).await;
    }
    db::query!("DELETE FROM admins WHERE id = {id}").delete().await?;
    session.flash("success", "Admin deleted.");
    Ok(Redirect::to("/admin/admins").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extract_permissions_handles_checkbox_array_and_json_string() {
        let arr_val = json!({"permissions": ["Dashboard", "Packages", "Dashboard"]});
        assert_eq!(
            extract_permissions_json(&arr_val).unwrap(),
            r#"["Dashboard","Packages"]"#
        );

        let str_val = json!({"permissions": r#"["Blogs","Pages"]"#});
        assert_eq!(
            extract_permissions_json(&str_val).unwrap(),
            r#"["Blogs","Pages"]"#
        );

        let empty_val = json!({"name": "Viewer"});
        assert_eq!(extract_permissions_json(&empty_val).unwrap(), "[]");

        let bad_val = json!({"permissions": "[broken"});
        assert!(extract_permissions_json(&bad_val).is_err());
    }

    #[test]
    fn admin_delete_guard_blocks_super_admin_and_self() {
        assert!(can_delete_admin(2, 1).is_err());
        assert!(can_delete_admin(2, 2).is_err());
        assert!(can_delete_admin(1, 2).is_ok());
    }
}
