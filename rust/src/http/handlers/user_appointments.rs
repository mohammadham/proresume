//! User Panel Appointment Scheduling Configuration (SSR):
//! - `GET /user/holidays`, `POST /user/holidays/store`, `POST /user/holidays/{id}/delete`
//! - `GET /user/days` (shows configured weekly days & time slot counts)
//! - `POST /user/days/{id}/toggle` (marks day open/closed for booking)

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::ssr::{esc, render_panel, NavItem, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BrandRow {
    website_title: Option<String>,
    base_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct HolidayRow {
    id: i64,
    date: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct DayRow {
    id: i64,
    day: Option<String>,
    weekend: i64,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, first_name, last_name FROM users WHERE id = {uid} LIMIT 1")
        .select_one_as::<SessionUserRow>().await.ok().flatten();
    match row {
        Some(u) => Ok(u),
        None => {
            session.forget("user_id");
            Err(Redirect::to(&format!("{}/login", site.base_url())).into_response())
        }
    }
}

async fn brand_info() -> (String, String) {
    let b = db::query!("SELECT website_title, base_color FROM basic_settings ORDER BY id ASC LIMIT 1")
        .select_one_as::<BrandRow>().await.ok().flatten();
    match b {
        Some(r) => (
            r.website_title.unwrap_or_else(|| "ProResume".to_string()),
            r.base_color.unwrap_or_else(|| "007bff".to_string()),
        ),
        None => ("ProResume".to_string(), "007bff".to_string()),
    }
}

pub fn is_valid_iso_date(raw: &str) -> bool {
    let parts: Vec<&str> = raw.trim().split('-').collect();
    if parts.len() != 3 {
        return false;
    }
    let y = parts[0].parse::<u32>().ok();
    let m = parts[1].parse::<u32>().ok();
    let d = parts[2].parse::<u32>().ok();
    matches!((y, m, d), (Some(2000..=2100), Some(1..=12), Some(1..=31)))
}

fn nav_for(active: &str) -> Vec<NavItem<'static>> {
    vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: false },
        NavItem { label: "Appointments", href: "/user/appointments", active: false },
        NavItem { label: "Weekly Days", href: "/user/days", active: active == "days" },
        NavItem { label: "Holidays", href: "/user/holidays", active: active == "holidays" },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ]
}

/// `GET /user/holidays`
pub async fn holidays_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, CAST(date AS CHAR) AS date FROM user_holidays WHERE user_id = {uid} ORDER BY date DESC")
        .select_as::<HolidayRow>().await?;
    let mut html = String::new();
    for h in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td><form method=\"post\" action=\"/user/holidays/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Delete</button></form></td></tr>",
            esc(&h.date.clone().unwrap_or_default()),
            h.id,
            esc(&csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"2\">No holidays configured.</td></tr>"); }
    let body = format!(
        r#"<div class="card"><h3>Add Holiday</h3>
<form method="post" action="/user/holidays/store"><input type="hidden" name="_token" value="{csrf}">
  <div class="field" style="max-width:280px"><label>Date *</label><input type="date" name="date" required></div>
  <button class="btn" type="submit">Add Holiday</button>
</form></div>
<div class="card"><table><thead><tr><th>Date</th><th>Action</th></tr></thead><tbody>{html}</tbody></table></div>"#,
        csrf = esc(&csrf),
    );
    let uname = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    let nav = nav_for("holidays");
    Ok(render_panel(&PanelPage {
        title: "Holidays", brand: &brand, user_name: uname.trim(), rtl: false,
        base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

/// `POST /user/holidays/store`
pub async fn holidays_store(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let date = f.get("date").map(|s| s.trim()).unwrap_or("");
    if !is_valid_iso_date(date) {
        session.flash("error", "Please enter a valid date (YYYY-MM-DD).");
        return Ok(Redirect::to("/user/holidays").into_response());
    }
    db::query!("INSERT INTO user_holidays (user_id, date, created_at, updated_at) VALUES ({uid}, {date}, NOW(), NOW())")
        .insert().await?;
    session.flash("success", "Holiday added.");
    Ok(Redirect::to("/user/holidays").into_response())
}

/// `POST /user/holidays/{id}/delete`
pub async fn holidays_delete(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("DELETE FROM user_holidays WHERE id = {id} AND user_id = {uid}").delete().await?;
    session.flash("success", "Holiday deleted.");
    Ok(Redirect::to("/user/holidays").into_response())
}

/// `GET /user/days`
pub async fn days_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color) = brand_info().await;
    let csrf = session.token();
    let rows = db::query!("SELECT id, day, weekend FROM user_days WHERE user_id = {uid} ORDER BY id ASC")
        .select_as::<DayRow>().await?;
    let mut html = String::new();
    for d in &rows {
        let badge = if d.weekend == 1 {
            "<span class=\"badge badge-warn\">Weekend / Closed</span>"
        } else {
            "<span class=\"badge badge-ok\">Open</span>"
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><form method=\"post\" action=\"/user/days/{}/toggle\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">Toggle</button></form></td></tr>",
            esc(&d.day.clone().unwrap_or_default()),
            badge,
            d.id,
            esc(&csrf),
        ));
    }
    if html.is_empty() { html.push_str("<tr><td colspan=\"3\">No weekly days found.</td></tr>"); }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>Day</th><th>Status</th><th>Action</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let uname = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    let nav = nav_for("days");
    Ok(render_panel(&PanelPage {
        title: "Weekly Days", brand: &brand, user_name: uname.trim(), rtl: false,
        base_color: &color, csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(), nav: &nav, body: &body,
    }))
}

/// `POST /user/days/{id}/toggle`
pub async fn days_toggle(session: Session, site: Section<Site>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    db::query!("UPDATE user_days SET weekend = IF(weekend = 1, 0, 1), updated_at = NOW() WHERE id = {id} AND user_id = {uid}")
        .update().await?;
    session.flash("success", "Day availability toggled.");
    Ok(Redirect::to("/user/days").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_iso_date_checks_bounds() {
        assert!(is_valid_iso_date("2026-12-21"));
        assert!(!is_valid_iso_date("2026-13-01"));
        assert!(!is_valid_iso_date("21/12/2026"));
        assert!(!is_valid_iso_date(""));
    }
}
