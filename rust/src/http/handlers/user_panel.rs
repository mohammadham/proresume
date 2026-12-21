//! User Panel Core (SSR, zero Node/React dependency).
//!
//! Mirrors `App\Http\Controllers\User\UserController`:
//! - `GET /user/dashboard`
//! - `GET /user/profile` / `POST /user/profile-update`
//! - `GET /user/change-password` / `POST /user/update-password`
//! - `POST /user/change-status`
//! - `GET /user/payment-log`
//! - `GET /user/follower-list` / `GET /user/following-list`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::helpers;
use crate::support::permissions;
use crate::support::ssr::{esc, render_panel, NavItem, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct UserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    city: Option<String>,
    state: Option<String>,
    country: Option<String>,
    address: Option<String>,
    online_status: i64,
    password: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct MembershipListRow {
    id: i64,
    package_title: Option<String>,
    price: f64,
    currency: Option<String>,
    payment_method: Option<String>,
    transaction_id: Option<String>,
    status: i64,
    start_date: Option<String>,
    expire_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct FollowUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
    email: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BrandRow {
    website_title: Option<String>,
    base_color: Option<String>,
}

async fn require_user(session: &Session, site: &Site) -> Result<UserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        let target = format!("{}/login", site.base_url());
        return Err(Redirect::to(&target).into_response());
    };
    let row = db::query!(
        "SELECT id, first_name, last_name, username, email, phone, city, state, country, address, online_status, password \
         FROM users WHERE id = {uid} LIMIT 1"
    )
    .select_one_as::<UserRow>()
    .await
    .ok()
    .flatten();
    match row {
        Some(u) => Ok(u),
        None => {
            session.forget("user_id");
            let target = format!("{}/login", site.base_url());
            Err(Redirect::to(&target).into_response())
        }
    }
}

async fn panel_brand(session: &Session) -> (String, String, bool) {
    let brand = db::query!("SELECT website_title, base_color FROM basic_settings ORDER BY id ASC LIMIT 1")
        .select_one_as::<BrandRow>()
        .await
        .ok()
        .flatten();
    let rtl = match session.get::<String>("lang") {
        Some(code) => db::query!("SELECT rtl FROM languages WHERE code = {code} LIMIT 1")
            .scalar::<i64>()
            .await
            .ok()
            .flatten()
            .unwrap_or(0) == 1,
        None => db::query!("SELECT rtl FROM languages WHERE is_default = 1 LIMIT 1")
            .scalar::<i64>()
            .await
            .ok()
            .flatten()
            .unwrap_or(0) == 1,
    };
    match brand {
        Some(b) => (
            b.website_title.unwrap_or_else(|| "ProResume".to_string()),
            b.base_color.unwrap_or_else(|| "007bff".to_string()),
            rtl,
        ),
        None => ("ProResume".to_string(), "007bff".to_string(), rtl),
    }
}

fn user_nav(active: &str) -> Vec<NavItem<'static>> {
    vec![
        NavItem { label: "Dashboard", href: "/user/dashboard", active: active == "dashboard" },
        NavItem { label: "Edit Profile", href: "/user/profile", active: active == "profile" },
        NavItem { label: "Site Settings", href: "/user/basic-settings", active: active == "settings" },
        NavItem { label: "Themes (12+)", href: "/user/themes", active: active == "themes" },
        NavItem { label: "SEO / GEO / AEO", href: "/user/seo", active: active == "seo" },
        NavItem { label: "Skills", href: "/user/skills", active: active == "skills" },
        NavItem { label: "Services", href: "/user/services", active: active == "services" },
        NavItem { label: "Portfolios", href: "/user/portfolios", active: active == "portfolios" },
        NavItem { label: "Experiences", href: "/user/job-experiences", active: active == "exp" },
        NavItem { label: "Educations", href: "/user/educations", active: active == "edu" },
        NavItem { label: "Achievements", href: "/user/achievements", active: active == "ach" },
        NavItem { label: "Testimonials", href: "/user/testimonials", active: active == "testi" },
        NavItem { label: "Blogs", href: "/user/blogs", active: active == "blogs" },
        NavItem { label: "vCards", href: "/user/vcards", active: active == "vcards" },
        NavItem { label: "CV Builder", href: "/user/cvs", active: active == "cvs" },
        NavItem { label: "Social Links", href: "/user/socials", active: active == "socials" },
        NavItem { label: "Appointments", href: "/user/appointments", active: active == "appointments" },
        NavItem { label: "Payment Log", href: "/user/payment-log", active: active == "payments" },
        NavItem { label: "Change Password", href: "/user/change-password", active: active == "password" },
        NavItem { label: "Followers", href: "/user/follower-list", active: active == "followers" },
        NavItem { label: "Following", href: "/user/following-list", active: active == "following" },
        NavItem { label: "QR Codes", href: "/user/qr-code", active: false },
        NavItem { label: "API Integration", href: "/user/api-integration", active: false },
        NavItem { label: "Watermark & Enamad", href: "/user/watermark-enamad", active: false },
        NavItem { label: "Custom Domain", href: "/user/domains", active: false },
        NavItem { label: "Messages", href: "/user/messages", active: false },
        NavItem { label: "Weekly Days", href: "/user/days", active: false },
        NavItem { label: "Holidays", href: "/user/holidays", active: false },
        NavItem { label: "Logout", href: "/user/logout", active: false },
    ]
}

async fn count_user_items(uid: i64) -> (i64, i64, i64, i64, i64, i64, i64) {
    let skills = db::query!("SELECT COUNT(*) FROM user_skills WHERE user_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);
    let portfolios = db::query!("SELECT COUNT(*) FROM user_portfolios WHERE user_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);
    let services = db::query!("SELECT COUNT(*) FROM user_services WHERE user_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);
    let testimonials = db::query!("SELECT COUNT(*) FROM user_testimonials WHERE user_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);
    let blogs = db::query!("SELECT COUNT(*) FROM user_blogs WHERE user_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);
    let experiences = db::query!("SELECT COUNT(*) FROM job_experiences WHERE user_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);
    let achievements = db::query!("SELECT COUNT(*) FROM user_achievements WHERE user_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);
    (skills, portfolios, services, testimonials, blogs, experiences, achievements)
}

fn status_badge(status: i64) -> &'static str {
    match status {
        1 => "<span class=\"badge badge-ok\">Active</span>",
        0 => "<span class=\"badge badge-warn\">Pending</span>",
        _ => "<span class=\"badge badge-err\">Rejected</span>",
    }
}

pub fn validate_profile_update(fields: &HashMap<String, String>) -> Result<(), String> {
    for (key, label) in [
        ("first_name", "First name"),
        ("last_name", "Last name"),
        ("username", "Username"),
        ("phone", "Phone"),
    ] {
        if fields.get(key).map(|v| v.trim()).unwrap_or("").is_empty() {
            return Err(format!("{} is required.", label));
        }
    }
    Ok(())
}

/// `GET /user/dashboard`
pub async fn dashboard(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let uid = user.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let (skills, portfolios, services, testimonials, blogs, experiences, achievements) =
        count_user_items(uid).await;
    let followers = db::query!("SELECT COUNT(*) FROM followers WHERE following_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);
    let followings = db::query!("SELECT COUNT(*) FROM followers WHERE follower_id = {uid}")
        .scalar::<i64>().await.ok().flatten().unwrap_or(0);

    let curr_memb = permissions::user_package(uid).await?;
    let memberships = db::query!(
        "SELECT m.id, p.title AS package_title, CAST(m.price AS DOUBLE) AS price, m.currency, \
                m.payment_method, m.transaction_id, m.status, \
                CAST(m.start_date AS CHAR) AS start_date, CAST(m.expire_date AS CHAR) AS expire_date \
         FROM memberships m LEFT JOIN packages p ON p.id = m.package_id \
         WHERE m.user_id = {uid} ORDER BY m.id DESC LIMIT 10"
    )
    .select_as::<MembershipListRow>()
    .await?;

    let mut rows_html = String::new();
    for m in &memberships {
        rows_html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{:.2} {}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&m.transaction_id.clone().unwrap_or_default()),
            esc(&m.package_title.clone().unwrap_or_default()),
            m.price,
            esc(&m.currency.clone().unwrap_or_default()),
            esc(&m.payment_method.clone().unwrap_or_default()),
            status_badge(m.status),
            esc(&m.expire_date.clone().unwrap_or_default()),
        ));
    }
    if rows_html.is_empty() {
        rows_html.push_str("<tr><td colspan=\"6\">No memberships yet.</td></tr>");
    }

    let pkg_banner = match curr_memb {
        Some(m) => format!(
            "<div class=\"card\"><strong>Active Package:</strong> #{} · Valid {} to {}</div>",
            m.package_id,
            esc(&m.start_date.unwrap_or_default()),
            esc(&m.expire_date.unwrap_or_default())
        ),
        None => "<div class=\"card\"><strong>No active membership.</strong> <a class=\"btn\" href=\"/pricing\">Choose a Plan</a></div>".to_string(),
    };

    let body = format!(
        r#"{pkg_banner}
<div class="grid">
  <div class="card"><div class="stat-label">Skills</div><div class="stat-val">{skills}</div></div>
  <div class="card"><div class="stat-label">Portfolios</div><div class="stat-val">{portfolios}</div></div>
  <div class="card"><div class="stat-label">Services</div><div class="stat-val">{services}</div></div>
  <div class="card"><div class="stat-label">Testimonials</div><div class="stat-val">{testimonials}</div></div>
  <div class="card"><div class="stat-label">Blogs</div><div class="stat-val">{blogs}</div></div>
  <div class="card"><div class="stat-label">Experiences</div><div class="stat-val">{experiences}</div></div>
  <div class="card"><div class="stat-label">Achievements</div><div class="stat-val">{achievements}</div></div>
  <div class="card"><div class="stat-label">Followers</div><div class="stat-val">{followers}</div></div>
  <div class="card"><div class="stat-label">Following</div><div class="stat-val">{followings}</div></div>
</div>
<div class="card">
  <h3>Recent Memberships</h3>
  <table>
    <thead><tr><th>Transaction</th><th>Package</th><th>Amount</th><th>Method</th><th>Status</th><th>Expires</th></tr></thead>
    <tbody>{rows_html}</tbody>
  </table>
</div>"#
    );

    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let flash_ok = session.get::<String>("success");
    let flash_err = session.get::<String>("error");
    let nav = user_nav("dashboard");
    Ok(render_panel(&PanelPage {
        title: "Dashboard",
        brand: &brand,
        user_name: &full_name,
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: flash_ok.as_deref(),
        flash_error: flash_err.as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `GET /user/profile`
pub async fn profile_form(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let body = format!(
        r#"<div class="card">
  <form method="post" action="/user/profile-update">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>First Name *</label><input name="first_name" value="{fn_}" required></div>
      <div class="field"><label>Last Name *</label><input name="last_name" value="{ln}" required></div>
      <div class="field"><label>Username *</label><input name="username" value="{un}" required></div>
      <div class="field"><label>Phone *</label><input name="phone" value="{ph}" required></div>
      <div class="field"><label>City</label><input name="city" value="{ct}"></div>
      <div class="field"><label>State</label><input name="state" value="{st}"></div>
      <div class="field"><label>Country</label><input name="country" value="{co}"></div>
    </div>
    <div class="field"><label>Address</label><textarea name="address" rows="3">{ad}</textarea></div>
    <button class="btn" type="submit">Update Profile</button>
  </form>
</div>
<div class="card" style="max-width:520px">
  <h3>Upload Profile Photo</h3>
  <form method="post" action="/user/profile/photo" enctype="multipart/form-data">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="field"><label>Image (JPG, PNG, GIF, WebP — max 5MB)</label><input type="file" name="photo" accept="image/*" required></div>
    <button class="btn" type="submit">Upload Photo</button>
  </form>
</div>"#,
        csrf = esc(&csrf),
        fn_ = esc(&user.first_name.clone().unwrap_or_default()),
        ln = esc(&user.last_name.clone().unwrap_or_default()),
        un = esc(&user.username.clone().unwrap_or_default()),
        ph = esc(&user.phone.clone().unwrap_or_default()),
        ct = esc(&user.city.clone().unwrap_or_default()),
        st = esc(&user.state.clone().unwrap_or_default()),
        co = esc(&user.country.clone().unwrap_or_default()),
        ad = esc(&user.address.clone().unwrap_or_default()),
    );
    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let flash_ok = session.get::<String>("success");
    let flash_err = session.get::<String>("error");
    let nav = user_nav("profile");
    Ok(render_panel(&PanelPage {
        title: "Edit Profile",
        brand: &brand,
        user_name: &full_name,
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: flash_ok.as_deref(),
        flash_error: flash_err.as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /user/profile-update`
pub async fn profile_update(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let uid = user.id;
    let fields = request.parse::<HashMap<String, String>>().unwrap_or_default();
    if let Err(msg) = validate_profile_update(&fields) {
        session.flash("error", msg);
        return Ok(Redirect::to("/user/profile").into_response());
    }
    let username = fields.get("username").map(|v| v.trim()).unwrap_or("");
    let exists = db::query!("SELECT COUNT(*) FROM users WHERE username = {username} AND id <> {uid}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if exists > 0 {
        session.flash("error", "This username is already taken.");
        return Ok(Redirect::to("/user/profile").into_response());
    }

    let first_name = fields.get("first_name").map(|v| v.trim()).unwrap_or("");
    let last_name = fields.get("last_name").map(|v| v.trim()).unwrap_or("");
    let phone = fields.get("phone").map(|v| v.trim()).unwrap_or("");
    let city = fields.get("city").map(|v| v.trim()).unwrap_or("");
    let state = fields.get("state").map(|v| v.trim()).unwrap_or("");
    let country = fields.get("country").map(|v| v.trim()).unwrap_or("");
    let address = fields.get("address").map(|v| v.trim()).unwrap_or("");

    db::query!(
        "UPDATE users SET first_name = {first_name}, last_name = {last_name}, username = {username}, \
         phone = {phone}, city = {city}, state = {state}, country = {country}, address = {address}, \
         updated_at = NOW() WHERE id = {uid}"
    )
    .update()
    .await?;

    session.flash("success", "Profile updated successfully!");
    Ok(Redirect::to("/user/profile").into_response())
}

/// `GET /user/change-password`
pub async fn password_form(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let body = format!(
        r#"<div class="card" style="max-width:520px">
  <form method="post" action="/user/update-password">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="field"><label>Current Password *</label><input type="password" name="current_password" required></div>
    <div class="field"><label>New Password *</label><input type="password" name="password" required></div>
    <div class="field"><label>Confirm Password *</label><input type="password" name="password_confirmation" required></div>
    <button class="btn" type="submit">Update Password</button>
  </form>
</div>"#,
        csrf = esc(&csrf),
    );
    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let flash_ok = session.get::<String>("success");
    let flash_err = session.get::<String>("error");
    let nav = user_nav("password");
    Ok(render_panel(&PanelPage {
        title: "Change Password",
        brand: &brand,
        user_name: &full_name,
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: flash_ok.as_deref(),
        flash_error: flash_err.as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /user/update-password`
pub async fn password_update(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let uid = user.id;
    let fields = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let current = fields.get("current_password").cloned().unwrap_or_default();
    let new_pass = fields.get("password").cloned().unwrap_or_default();
    let confirm = fields.get("password_confirmation").cloned().unwrap_or_default();

    if new_pass.len() < 6 || new_pass != confirm {
        session.flash("error", "New password must be at least 6 characters and match confirmation.");
        return Ok(Redirect::to("/user/change-password").into_response());
    }
    let valid = match user.password.as_deref() {
        Some(hash) => laravel::hash::check(&current, hash).await,
        None => false,
    };
    if !valid {
        session.flash("error", "Current password does not match.");
        return Ok(Redirect::to("/user/change-password").into_response());
    }
    let new_hash = laravel::hash::make(&new_pass).await?;
    db::query!("UPDATE users SET password = {new_hash}, updated_at = NOW() WHERE id = {uid}")
        .update()
        .await?;
    session.flash("success", "Password changed successfully!");
    Ok(Redirect::to("/user/change-password").into_response())
}

/// `POST /user/change-status`
pub async fn toggle_status(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let uid = user.id;
    let fields = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let value: i64 = fields.get("value").and_then(|v| v.parse().ok()).unwrap_or(0);
    let online_status = if value == 1 { 1 } else { 0 };
    db::query!("UPDATE users SET online_status = {online_status}, updated_at = NOW() WHERE id = {uid}")
        .update()
        .await?;
    let msg = if online_status == 1 {
        "Profile has been made visible"
    } else {
        "Profile has been hidden"
    };
    session.flash("success", msg);
    Ok(Redirect::to("/user/dashboard").into_response())
}

/// `GET /user/payment-log`
pub async fn payment_log(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let uid = user.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let rows = db::query!(
        "SELECT m.id, p.title AS package_title, CAST(m.price AS DOUBLE) AS price, m.currency, \
                m.payment_method, m.transaction_id, m.status, \
                CAST(m.start_date AS CHAR) AS start_date, CAST(m.expire_date AS CHAR) AS expire_date \
         FROM memberships m LEFT JOIN packages p ON p.id = m.package_id \
         WHERE m.user_id = {uid} ORDER BY m.id DESC LIMIT 100"
    )
    .select_as::<MembershipListRow>()
    .await?;

    let mut html = String::new();
    for m in &rows {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{:.2} {}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            m.id,
            esc(&m.transaction_id.clone().unwrap_or_default()),
            m.price,
            esc(&m.currency.clone().unwrap_or_default()),
            esc(&m.payment_method.clone().unwrap_or_default()),
            status_badge(m.status),
            esc(&m.start_date.clone().unwrap_or_default()),
            esc(&m.expire_date.clone().unwrap_or_default()),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"7\">No payment records found.</td></tr>");
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>#</th><th>Transaction</th><th>Amount</th><th>Method</th><th>Status</th><th>Start</th><th>Expires</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let nav = user_nav("payments");
    Ok(render_panel(&PanelPage {
        title: "Payment Log",
        brand: &brand,
        user_name: &full_name,
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: None,
        flash_error: None,
        nav: &nav,
        body: &body,
    }))
}

async fn render_follow_list(session: Session, site: Section<Site>, followers: bool) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let uid = user.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let rows = if followers {
        db::query!(
            "SELECT u.id, u.first_name, u.last_name, u.username, u.email \
             FROM followers f INNER JOIN users u ON u.id = f.follower_id \
             WHERE f.following_id = {uid} ORDER BY f.id DESC LIMIT 100"
        )
        .select_as::<FollowUserRow>()
        .await?
    } else {
        db::query!(
            "SELECT u.id, u.first_name, u.last_name, u.username, u.email \
             FROM followers f INNER JOIN users u ON u.id = f.following_id \
             WHERE f.follower_id = {uid} ORDER BY f.id DESC LIMIT 100"
        )
        .select_as::<FollowUserRow>()
        .await?
    };

    let mut html = String::new();
    for r in &rows {
        let name = helpers::full_name(r.first_name.as_deref(), r.last_name.as_deref());
        let uname = r.username.clone().unwrap_or_default();
        html.push_str(&format!(
            "<tr><td>{}</td><td><a href=\"/{}\">@{}</a></td><td>{}</td></tr>",
            esc(&name),
            esc(&uname),
            esc(&uname),
            esc(&r.email.clone().unwrap_or_default()),
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"3\">No records found.</td></tr>");
    }
    let body = format!(
        "<div class=\"card\"><table><thead><tr><th>Name</th><th>Username</th><th>Email</th></tr></thead><tbody>{}</tbody></table></div>",
        html
    );
    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let nav = user_nav(if followers { "followers" } else { "following" });
    Ok(render_panel(&PanelPage {
        title: if followers { "Followers" } else { "Following" },
        brand: &brand,
        user_name: &full_name,
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: None,
        flash_error: None,
        nav: &nav,
        body: &body,
    }))
}

/// `GET /user/follower-list`
pub async fn follower_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    render_follow_list(session, site, true).await
}

/// `GET /user/following-list`
pub async fn following_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    render_follow_list(session, site, false).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_profile_update_requires_core_fields() {
        let mut f = HashMap::new();
        assert!(validate_profile_update(&f).is_err());
        f.insert("first_name".into(), "Ali".into());
        f.insert("last_name".into(), "Rezaei".into());
        f.insert("username".into(), "alireza".into());
        assert!(validate_profile_update(&f).is_err());
        f.insert("phone".into(), "09120000000".into());
        assert!(validate_profile_update(&f).is_ok());
    }
}
