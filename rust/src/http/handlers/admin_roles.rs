//! Admin Roles & Staff Accounts CRUD (SSR, zero Node/React dependency).

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    status: i64,
}

async fn require_admin(session: &Session, site: &Site) -> Result<AdminSessionRow, Response> {
    let Some(aid) = session.get::<i64>("admin_id") else {
        return Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>().await.ok().flatten();
    match row {
        Some(a) if a.status == 1 => Ok(a),
        _ => {
            session.forget("admin_id");
            Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response())
        }
    }
}

/// `POST /admin/roles/store`
pub async fn roles_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    let permissions = f.get("permissions").map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("[]");
    if name.is_empty() {
        session.flash("error", "Role name is required.");
        return Ok(Redirect::to("/admin/roles").into_response());
    }
    if serde_json::from_str::<serde_json::Value>(permissions).map(|v| !v.is_array()).unwrap_or(true) {
        session.flash("error", "Permissions must be a valid JSON array.");
        return Ok(Redirect::to("/admin/roles").into_response());
    }
    db::query!("INSERT INTO roles (name, permissions, created_at, updated_at) VALUES ({name}, {permissions}, NOW(), NOW())")
        .insert().await?;
    session.flash("success", "Role created.");
    Ok(Redirect::to("/admin/roles").into_response())
}

/// `POST /admin/roles/{id}/delete`
pub async fn roles_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    if let Err(r) = require_admin(&session, &site).await { return Ok(r); }
    db::query!("DELETE FROM roles WHERE id = {id}").delete().await?;
    session.flash("success", "Role deleted.");
    Ok(Redirect::to("/admin/roles").into_response())
}

/// `POST /admin/admins/{id}/toggle`
pub async fn admins_toggle(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let current = match require_admin(&session, &site).await { Ok(a) => a, Err(r) => return Ok(r) };
    if current.id == id {
        session.flash("error", "You cannot disable your own admin account.");
        return Ok(Redirect::to("/admin/admins").into_response());
    }
    db::query!("UPDATE admins SET status = IF(status = 1, 0, 1), updated_at = NOW() WHERE id = {id}")
        .update().await?;
    session.flash("success", "Admin status toggled.");
    Ok(Redirect::to("/admin/admins").into_response())
}
