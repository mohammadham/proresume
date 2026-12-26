//! User Panel Core (SSR, zero Node/React dependency).
//!
//! Mirrors `App\Http\Controllers\User\UserController` & `BuyPlanController`:
//! - `GET /user/dashboard`
//! - `GET /user/profile` / `POST /user/profile-update`
//! - `GET /user/change-password` / `POST /user/update-password`
//! - `POST /user/change-status`
//! - `GET /user/payment-log`
//! - `GET /user/follower-list` / `GET /user/following-list`
//! - `POST /user/exit-impersonation`
//! - `GET /user/package-extend`, `GET /user/package-extend/{id}`, `POST /user/package-extend`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response, UploadedFile};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{json, Value};

use crate::config::site::Site;
use crate::http::handlers::{checkout, gateways};
use crate::support::helpers;
use crate::support::mail;
use crate::support::permissions::{self, LimitResource};
use crate::support::rows::CouponRow;
use crate::support::ssr::{
    esc, panel_brand, render_panel_with_impersonation, user_nav, PanelPage,
};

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
    zip_code: Option<String>,
    photo: Option<String>,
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
struct ExtendPackageRow {
    id: i64,
    title: Option<String>,
    price: f64,
    term: Option<String>,
    featured: Option<String>,
    features: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct OnlineGatewayListRow {
    name: Option<String>,
    keyword: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct OfflineGatewayListRow {
    name: Option<String>,
    short_description: Option<String>,
    instructions: Option<String>,
    is_receipt: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ExtendExtendedRow {
    language_id: i64,
    base_currency_symbol: Option<String>,
    base_currency_symbol_position: String,
    base_currency_text: Option<String>,
    base_currency_text_position: String,
    base_currency_rate: String,
}

#[derive(Debug, Clone, db::FromRow)]
struct PrevActiveMembRow {
    is_trial: i64,
    term: Option<String>,
    expire_date: Option<String>,
}

#[derive(Debug, Clone, db::FromRow)]
struct DateTextRow {
    d: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct PackageExtendInput {
    pub package_id: Option<String>,
    pub payment_method: Option<String>,
    pub coupon_code: Option<String>,
    pub receipt: Option<UploadedFile>,
}

/// Shared panel renderer across all user-panel handlers so impersonation banner
/// is displayed consistently on every user panel page.
pub(crate) fn render_user_panel(session: &Session, page: &PanelPage<'_>) -> Response {
    let imp = session.get::<String>("impersonated_username");
    render_panel_with_impersonation(page, imp.as_deref())
}

/// Shared update quota check matching PHP `CheckPackageLimits`:
/// allows editing existing items when `current <= limit`, blocks when
/// membership is inactive/expired, quota is `0`/`NULL`, or downgraded (`current > limit`).
pub(crate) async fn check_limit_for_update(uid: i64, resource: LimitResource) -> Result<(), String> {
    match permissions::check_package_limit(uid, resource).await {
        Ok(_) => Ok(()),
        Err(msg) => {
            if let Some((cur, lim)) = parse_limit_reached(&msg) {
                if cur <= lim && lim > 0 {
                    return Ok(());
                }
            }
            Err(msg)
        }
    }
}

fn parse_limit_reached(msg: &str) -> Option<(i64, i64)> {
    let start = msg.find("limit reached (")? + "limit reached (".len();
    let rest = &msg[start..];
    let end = rest.find(')')?;
    let (a, b) = rest[..end].split_once('/')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// Renders a concise quota badge (`used / limit` or `Unlimited`) for CRUD pages & dashboard.
pub(crate) async fn quota_badge_html(uid: i64, resource: LimitResource) -> String {
    let label = resource.label();
    match permissions::check_package_limit(uid, resource).await {
        Ok(st) if st.unlimited => format!(
            "<span class=\"badge badge-ok\">{}: {} / Unlimited</span>",
            esc(label),
            st.current
        ),
        Ok(st) => format!(
            "<span class=\"badge badge-ok\">{}: {} / {}</span>",
            esc(label),
            st.current,
            st.limit
        ),
        Err(msg) => {
            if let Some((cur, lim)) = parse_limit_reached(&msg) {
                format!(
                    "<span class=\"badge badge-warn\">{}: {} / {} (Limit reached)</span>",
                    esc(label),
                    cur,
                    lim
                )
            } else {
                format!(
                    "<span class=\"badge badge-err\">{}: Unavailable</span>",
                    esc(label)
                )
            }
        }
    }
}

/// Checks `require_user_feature` and returns an inline warning card if blocked.
pub(crate) async fn feature_banner_html(uid: i64, feature: &str) -> Option<String> {
    match permissions::require_user_feature(uid, feature).await {
        Ok(()) => None,
        Err(msg) => Some(format!(
            "<div class=\"alert alert-err\">{} <a href=\"/user/package-extend\" style=\"font-weight:700;color:inherit;text-decoration:underline\">Extend / Upgrade Package</a></div>",
            esc(&msg)
        )),
    }
}

async fn require_user(session: &Session, site: &Site) -> Result<UserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        let target = format!("{}/login", site.base_url());
        return Err(Redirect::to(&target).into_response());
    };
    let row = db::query!(
        "SELECT id, first_name, last_name, username, email, phone, city, state, country, address, zip_code, photo, online_status, password \
         FROM users WHERE id = {uid} AND status = 1 LIMIT 1"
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

pub fn is_valid_profile_username(username: &str) -> bool {
    let u = username.trim();
    u.len() >= 3
        && u.len() <= 40
        && u.bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-'))
        && !helpers::is_reserved_slug(u)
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
    let uname = fields.get("username").map(|v| v.trim()).unwrap_or("");
    if helpers::is_reserved_slug(uname) {
        return Err("This username is reserved and cannot be used.".to_string());
    }
    if !is_valid_profile_username(uname) {
        return Err(
            "Username must be 3-40 characters using only letters, numbers, underscores, or hyphens."
                .to_string(),
        );
    }
    Ok(())
}

/// `POST /user/exit-impersonation` — ends admin impersonation and returns to `/admin/register-user`.
pub async fn exit_impersonation(session: Session) -> Response {
    if let Some(aid) = session.get::<i64>("impersonated_by_admin").filter(|&id| id > 0) {
        if session.get::<i64>("admin_id").is_none() {
            session.put("admin_id", aid);
        }
    }
    session.forget("user_id");
    session.forget("impersonated_by_admin");
    session.forget("impersonated_username");
    Redirect::to("/admin/register-user").into_response()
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
    let has_pending = permissions::has_pending_membership(uid).await.unwrap_or(false);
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

    let pending_note = if has_pending {
        " <span class=\"badge badge-warn\">Pending renewal awaiting approval</span>"
    } else {
        ""
    };
    let pkg_banner = match curr_memb {
        Some(m) => format!(
            "<div class=\"card\" style=\"display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:10px\"><div><strong>Active Package:</strong> #{} · Valid {} to {}{}</div><a class=\"btn\" href=\"/user/package-extend\">Extend / Upgrade Package</a></div>",
            m.package_id,
            esc(&m.start_date.unwrap_or_default()),
            esc(&m.expire_date.unwrap_or_default()),
            pending_note
        ),
        None => format!(
            "<div class=\"card\" style=\"display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:10px\"><div><strong>No active membership.</strong>{}</div><a class=\"btn\" href=\"/user/package-extend\">Buy / Extend Package</a></div>",
            pending_note
        ),
    };

    let b_skills = quota_badge_html(uid, LimitResource::Skills).await;
    let b_portfolios = quota_badge_html(uid, LimitResource::Portfolios).await;
    let b_services = quota_badge_html(uid, LimitResource::Services).await;
    let b_blogs = quota_badge_html(uid, LimitResource::Blogs).await;
    let b_exp = quota_badge_html(uid, LimitResource::JobExperiences).await;
    let b_edu = quota_badge_html(uid, LimitResource::Educations).await;
    let b_vcards = quota_badge_html(uid, LimitResource::Vcards).await;
    let b_langs = quota_badge_html(uid, LimitResource::Languages).await;
    let b_pcats = quota_badge_html(uid, LimitResource::PortfolioCategories).await;
    let b_bcats = quota_badge_html(uid, LimitResource::BlogCategories).await;

    let body = format!(
        r#"{pkg_banner}
<div class="card">
  <h3 style="margin-top:0">Package Quotas</h3>
  <div style="display:flex;flex-wrap:wrap;gap:8px">
    {b_skills} {b_services} {b_portfolios} {b_pcats} {b_blogs} {b_bcats} {b_exp} {b_edu} {b_vcards} {b_langs}
  </div>
</div>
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
  <div class="table-wrap">
  <table>
    <thead><tr><th>Transaction</th><th>Package</th><th>Amount</th><th>Method</th><th>Status</th><th>Expires</th></tr></thead>
    <tbody>{rows_html}</tbody>
  </table>
  </div>
</div>"#
    );

    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let flash_ok = session.get::<String>("success");
    let flash_err = session.get::<String>("error");
    let nav = user_nav("dashboard", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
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
        },
    ))
}

/// `GET /user/profile`
pub async fn profile_form(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let photo_preview = user
        .photo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|p| {
            format!(
                "<div style=\"margin-bottom:10px\"><img src=\"/assets/front/img/user/{}\" alt=\"Profile photo\" style=\"width:72px;height:72px;object-fit:cover;border-radius:10px;border:1px solid var(--border)\"></div>",
                esc(p)
            )
        })
        .unwrap_or_default();

    let body = format!(
        r#"<div class="card">
  <form method="post" action="/user/profile-update">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>First Name *</label><input name="first_name" value="{fn_}" required></div>
      <div class="field"><label>Last Name *</label><input name="last_name" value="{ln}" required></div>
      <div class="field"><label>Username * (3–40 chars: a-z, 0-9, _, -)</label><input name="username" value="{un}" required pattern="[A-Za-z0-9_-]{{3,40}}"></div>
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
  {photo_preview}
  <form method="post" action="/user/profile/photo" enctype="multipart/form-data">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="field"><label>Image (JPG or PNG — max 5MB)</label><input type="file" name="photo" accept="image/png,image/jpeg" required></div>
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
        photo_preview = photo_preview,
    );
    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let flash_ok = session.get::<String>("success");
    let flash_err = session.get::<String>("error");
    let nav = user_nav("profile", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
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
        },
    ))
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
    let exists = db::query!(
        "SELECT COUNT(*) FROM users WHERE LOWER(username) = LOWER({username}) AND id <> {uid}"
    )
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
    let nav = user_nav("password", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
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
        },
    ))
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
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>#</th><th>Transaction</th><th>Amount</th><th>Method</th><th>Status</th><th>Start</th><th>Expires</th></tr></thead><tbody>{}</tbody></table></div></div>",
        html
    );
    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let nav = user_nav("payments", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Payment Log",
            brand: &brand,
            user_name: &full_name,
            rtl,
            base_color: &color,
            csrf: &session.token(),
            flash_success: session.get::<String>("success").as_deref(),
            flash_error: session.get::<String>("error").as_deref(),
            nav: &nav,
            body: &body,
        },
    ))
}

async fn render_follow_list(session: Session, site: Section<Site>, followers: bool) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(resp) => return Ok(resp),
    };
    let uid = user.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let nav = user_nav(if followers { "followers" } else { "following" }, rtl);

    if let Err(msg) = permissions::require_user_feature(uid, "Follow/Unfollow").await {
        let body = format!(
            "<div class=\"alert alert-err\">{} <a href=\"/user/package-extend\" style=\"font-weight:700;color:inherit;text-decoration:underline\">Extend / Upgrade Package</a></div>",
            esc(&msg)
        );
        return Ok(render_user_panel(
            &session,
            &PanelPage {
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
            },
        ));
    }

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
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>Name</th><th>Username</th><th>Email</th></tr></thead><tbody>{}</tbody></table></div></div>",
        html
    );
    Ok(render_user_panel(
        &session,
        &PanelPage {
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
        },
    ))
}

/// `GET /user/follower-list`
pub async fn follower_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    render_follow_list(session, site, true).await
}

/// `GET /user/following-list`
pub async fn following_list(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    render_follow_list(session, site, false).await
}

// ---------------------------------------------------------------------------
// Package Extend / Upgrade (`/user/package-extend` & `/user/package-extend/{id}`)
// ---------------------------------------------------------------------------

async fn load_extended_settings(session: &Session) -> laravel::Result<ExtendExtendedRow> {
    let lang_id = if let Some(code) = session.get::<String>("lang") {
        db::query!("SELECT id FROM languages WHERE code = {code} LIMIT 1")
            .scalar::<i64>()
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    let lid = match lang_id {
        Some(id) => id,
        None => db::query!("SELECT id FROM languages WHERE is_default = 1 LIMIT 1")
            .scalar::<i64>()
            .await
            .ok()
            .flatten()
            .unwrap_or(1),
    };
    let row = db::query!(
        "SELECT language_id, CAST(base_currency_symbol AS CHAR) AS base_currency_symbol, \
                base_currency_symbol_position, base_currency_text, base_currency_text_position, \
                CAST(base_currency_rate AS CHAR) AS base_currency_rate \
         FROM basic_extendeds WHERE language_id = {lid} LIMIT 1"
    )
    .select_one_as::<ExtendExtendedRow>()
    .await?;
    match row {
        Some(r) => Ok(r),
        None => db::query!(
            "SELECT language_id, CAST(base_currency_symbol AS CHAR) AS base_currency_symbol, \
                    base_currency_symbol_position, base_currency_text, base_currency_text_position, \
                    CAST(base_currency_rate AS CHAR) AS base_currency_rate \
             FROM basic_extendeds ORDER BY id ASC LIMIT 1"
        )
        .select_one_as::<ExtendExtendedRow>()
        .await?
        .or_abort(500),
    }
}

pub fn compute_payable_price(package_price: f64, coupon_discount: f64) -> f64 {
    (((package_price - coupon_discount).max(0.0)) * 100.0).round() / 100.0
}

pub fn validate_extend_preconditions(
    has_pending: bool,
    package_active: bool,
    payable_price: f64,
    payment_method: &str,
) -> Result<(), &'static str> {
    if has_pending {
        return Err("You already have a pending membership request awaiting approval.");
    }
    if !package_active {
        return Err("The selected package is not active.");
    }
    if payable_price > 0.0 && payment_method.trim().is_empty() {
        return Err("Please select a payment method.");
    }
    Ok(())
}

async fn render_package_extend(
    session: Session,
    site: Section<Site>,
    selected_package_id: Option<i64>,
) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(r) => return Ok(r),
    };
    let uid = user.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let be = load_extended_settings(&session).await?;
    let cur_sym = be
        .base_currency_symbol
        .clone()
        .or_else(|| be.base_currency_text.clone())
        .unwrap_or_else(|| "$".to_string());

    let curr_memb = permissions::user_package(uid).await?;
    let has_pending = permissions::has_pending_membership(uid).await.unwrap_or(false);
    let has_next = permissions::has_next_membership(uid).await.unwrap_or(false);

    let packages = db::query!(
        "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(featured AS CHAR) AS featured, \
                CAST(features AS CHAR) AS features \
         FROM packages WHERE status = '1' ORDER BY price ASC, id ASC"
    )
    .select_as::<ExtendPackageRow>()
    .await?;

    let online_gws = db::query!(
        "SELECT name, keyword FROM payment_gateways WHERE status = 1 ORDER BY id ASC"
    )
    .select_as::<OnlineGatewayListRow>()
    .await
    .unwrap_or_default();

    let offline_gws = db::query!(
        "SELECT name, short_description, CAST(instructions AS CHAR) AS instructions, is_receipt \
         FROM offline_gateways WHERE status = 1 ORDER BY serial_number ASC, id ASC"
    )
    .select_as::<OfflineGatewayListRow>()
    .await
    .unwrap_or_default();

    let default_pid = selected_package_id
        .filter(|id| packages.iter().any(|p| p.id == *id))
        .or_else(|| packages.first().map(|p| p.id))
        .unwrap_or(0);

    let mut pkg_cards = String::new();
    for p in &packages {
        let checked = if p.id == default_pid { " checked" } else { "" };
        let feats = permissions::parse_features(p.features.as_deref());
        let feat_preview: String = feats
            .iter()
            .take(8)
            .map(|f| format!("<span class=\"badge\" style=\"background:#f1f5f9;color:#334155\">{}</span>", esc(f)))
            .collect::<Vec<_>>()
            .join(" ");
        let price_str = if p.price <= 0.0 {
            "Free".to_string()
        } else {
            format!("{:.2} {}", p.price, esc(&cur_sym))
        };
        pkg_cards.push_str(&format!(
            r#"<label class="card" style="cursor:pointer;display:flex;flex-direction:column;gap:8px;margin-bottom:0">
  <div style="display:flex;justify-content:space-between;align-items:center;gap:8px">
    <span style="display:flex;align-items:center;gap:8px;font-weight:700">
      <input type="radio" name="package_id" value="{id}"{checked}> {title}
    </span>
    <span class="badge badge-ok">{price_str} / {term}</span>
  </div>
  <div style="display:flex;flex-wrap:wrap;gap:4px">{feat_preview}</div>
</label>"#,
            id = p.id,
            checked = checked,
            title = esc(p.title.as_deref().unwrap_or("Package")),
            price_str = price_str,
            term = esc(p.term.as_deref().unwrap_or("monthly")),
            feat_preview = feat_preview,
        ));
    }

    let mut gw_opts = String::new();
    // Add supported online + plugin gateways
    for g in &online_gws {
        let kw = g.keyword.as_deref().unwrap_or("");
        if gateways::method_keyword(kw).is_some() {
            let name = g.name.as_deref().unwrap_or(kw);
            gw_opts.push_str(&format!(
                "<option value=\"{}\">{} (Online)</option>",
                esc(name),
                esc(name)
            ));
        }
    }
    for (val, lbl) in [
        ("balepay", "BalePay (Online Plugin)"),
        ("card_to_card", "Card-to-Card / کارت به کارت"),
        ("nowpayments", "Crypto / NOWPayments"),
    ] {
        gw_opts.push_str(&format!("<option value=\"{}\">{}</option>", val, lbl));
    }
    for og in &offline_gws {
        let name = og.name.as_deref().unwrap_or("");
        if !name.is_empty() {
            let rec_note = if og.is_receipt == 1 {
                " (Receipt Required)"
            } else {
                " (Offline)"
            };
            gw_opts.push_str(&format!(
                "<option value=\"{}\">{}{}</option>",
                esc(name),
                esc(name),
                rec_note
            ));
        }
    }

    let mut offline_notes = String::new();
    for og in &offline_gws {
        let name = og.name.as_deref().unwrap_or("");
        let desc = og.short_description.as_deref().unwrap_or("");
        let instr = og.instructions.as_deref().unwrap_or("");
        if !name.is_empty() && (!desc.is_empty() || !instr.is_empty()) {
            offline_notes.push_str(&format!(
                "<li><strong>{}</strong>: {} {}</li>",
                esc(name),
                esc(desc),
                esc(instr)
            ));
        }
    }

    let status_card = match curr_memb {
        Some(m) => format!(
            "<div class=\"card\"><strong>Current Active Membership:</strong> Package #{} · {} to {}</div>",
            m.package_id,
            esc(&m.start_date.unwrap_or_default()),
            esc(&m.expire_date.unwrap_or_default())
        ),
        None => "<div class=\"card\"><strong>No active membership currently.</strong> Select a plan below to activate.</div>".to_string(),
    };

    let pending_alert = if has_pending {
        "<div class=\"alert alert-err\">You already have a pending membership request awaiting admin approval. New extend submissions are disabled until it is reviewed.</div>"
    } else if has_next {
        "<div class=\"alert alert-ok\">You already have an upcoming queued membership scheduled.</div>"
    } else {
        ""
    };

    let offline_box = if offline_notes.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"card\"><h4>Offline Payment Instructions</h4><ul style=\"margin:0;padding-inline-start:20px\">{}</ul></div>",
            offline_notes
        )
    };

    let disabled_attr = if has_pending { " disabled" } else { "" };

    let body = format!(
        r#"{status_card}
{pending_alert}
<form method="post" action="/user/package-extend" enctype="multipart/form-data">
  <input type="hidden" name="_token" value="{csrf}">
  <div class="card">
    <h3 style="margin-top:0">1. Choose a Package</h3>
    <div class="form-grid">{pkg_cards}</div>
  </div>
  <div class="card">
    <h3 style="margin-top:0">2. Coupon &amp; Payment Method</h3>
    <div class="form-grid">
      <div class="field"><label>Coupon Code (optional)</label><input name="coupon_code" placeholder="PROMO2026"></div>
      <div class="field"><label>Payment Gateway</label><select name="payment_method">{gw_opts}</select></div>
      <div class="field"><label>Offline Receipt Image (JPG/PNG, max 5MB, required for offline gateways)</label><input type="file" name="receipt" accept="image/png,image/jpeg"></div>
    </div>
    <button class="btn" type="submit"{disabled_attr}>Proceed to Extend / Pay</button>
  </div>
</form>
{offline_box}"#,
        csrf = esc(&csrf),
    );

    let full_name = helpers::full_name(user.first_name.as_deref(), user.last_name.as_deref());
    let nav = user_nav("package-extend", rtl);
    let flash_ok = session.get::<String>("success");
    let flash_err = session
        .get::<String>("error")
        .or_else(|| session.get::<String>("warning"));
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Extend / Upgrade Package",
            brand: &brand,
            user_name: &full_name,
            rtl,
            base_color: &color,
            csrf: &csrf,
            flash_success: flash_ok.as_deref(),
            flash_error: flash_err.as_deref(),
            nav: &nav,
            body: &body,
        },
    ))
}

/// `GET /user/package-extend`
pub async fn package_extend_page(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    render_package_extend(session, site, None).await
}

/// `GET /user/package-extend/{id}`
pub async fn package_extend_for_id(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    render_package_extend(session, site, Some(id)).await
}

/// `POST /user/package-extend`
pub async fn package_extend_submit(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let user = match require_user(&session, &site).await {
        Ok(u) => u,
        Err(r) => return Ok(r),
    };
    let uid = user.id;

    let input = match request.validate::<PackageExtendInput>().await {
        Ok(v) => v,
        Err(_) => {
            session.flash("error", "Invalid form submission.");
            return Ok(Redirect::to("/user/package-extend").into_response());
        }
    };

    let pid: i64 = input
        .package_id
        .as_deref()
        .unwrap_or("")
        .trim()
        .parse()
        .unwrap_or(0);
    let back_url = if pid > 0 {
        format!("/user/package-extend/{}", pid)
    } else {
        "/user/package-extend".to_string()
    };

    if permissions::has_pending_membership(uid).await.unwrap_or(false) {
        session.flash(
            "error",
            "You already have a pending membership request awaiting approval.",
        );
        return Ok(Redirect::to(&back_url).into_response());
    }

    let pkg = db::query!(
        "SELECT id, title, CAST(price AS DOUBLE) AS price, term, CAST(featured AS CHAR) AS featured, \
                CAST(features AS CHAR) AS features \
         FROM packages WHERE id = {pid} AND status = '1' LIMIT 1"
    )
    .select_one_as::<ExtendPackageRow>()
    .await?;
    let Some(package) = pkg else {
        session.flash("error", "Selected package was not found or is inactive.");
        return Ok(Redirect::to("/user/package-extend").into_response());
    };

    let today_ymd = db::query!("SELECT DATE_FORMAT(CURDATE(), '%Y-%m-%d') AS d")
        .select_one_as::<DateTextRow>()
        .await?
        .map(|r| r.d)
        .unwrap_or_else(|| "2026-01-01".to_string());

    let raw_coupon = input
        .coupon_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let coupon_amount = if let Some(code) = raw_coupon.clone() {
        let crow = db::query!(
            "SELECT id, code, type AS coupon_type, CAST(value AS DOUBLE) AS value, \
                    CAST(start_date AS CHAR) AS start_date, CAST(end_date AS CHAR) AS end_date, \
                    CAST(packages AS CHAR) AS packages, \
                    CAST(maximum_uses_limit AS CHAR) AS maximum_uses_limit, \
                    CAST(total_uses AS CHAR) AS total_uses \
             FROM coupons WHERE code = {code} LIMIT 1"
        )
        .select_one_as::<CouponRow>()
        .await?;
        let Some(c) = crow else {
            session.flash("error", "Invalid coupon code.");
            return Ok(Redirect::to(&back_url).into_response());
        };
        let total: i64 = c.total_uses.as_deref().unwrap_or("0").trim().parse().unwrap_or(0);
        let max: i64 = c.maximum_uses_limit.as_deref().unwrap_or("0").trim().parse().unwrap_or(0);
        let under_limit = max == 999_999 || total < max;
        let pkgs = helpers::json_array(c.packages.as_deref());
        let in_packages = pkgs.iter().any(|p| p.trim().parse::<i64>().ok() == Some(package.id));
        let today = helpers::parse_date_ymd(&today_ymd);
        let start = c.start_date.as_deref().and_then(helpers::parse_date_ymd);
        let end = c.end_date.as_deref().and_then(helpers::parse_date_ymd);
        let in_range = matches!((today, start, end), (Some(t), Some(s), Some(e)) if t >= s && t <= e);

        match checkout::compute_coupon_discount(
            c.coupon_type.as_deref(),
            c.value.unwrap_or(0.0),
            package.price,
            in_packages,
            in_range,
            under_limit,
        ) {
            Ok(amt) => amt,
            Err(checkout::CouponError::MaxLimitReached) => {
                session.flash("error", "This coupon has reached its maximum usage limit.");
                return Ok(Redirect::to(&back_url).into_response());
            }
            Err(checkout::CouponError::NotValidForPackage) => {
                session.flash("error", "This coupon is not valid for the selected package.");
                return Ok(Redirect::to(&back_url).into_response());
            }
            Err(checkout::CouponError::MissingOrExpired) => {
                session.flash("error", "This coupon is expired or invalid.");
                return Ok(Redirect::to(&back_url).into_response());
            }
        }
    } else {
        0.0
    };

    let price = compute_payable_price(package.price, coupon_amount);
    let payment_method = input
        .payment_method
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    if let Err(msg) = validate_extend_preconditions(false, true, price, &payment_method) {
        session.flash("error", msg);
        return Ok(Redirect::to(&back_url).into_response());
    }

    // Determine start_date base: if active paid non-lifetime membership exists, stack after expire_date + 1 day;
    // if trial or lifetime or none, start today.
    let prev_active = db::query!(
        "SELECT m.is_trial, p.term, CAST(m.expire_date AS CHAR) AS expire_date \
         FROM memberships m LEFT JOIN packages p ON p.id = m.package_id \
         WHERE m.user_id = {uid} AND m.status = 1 AND m.start_date <= CURDATE() AND m.expire_date >= CURDATE() \
         ORDER BY m.created_at DESC LIMIT 1"
    )
    .select_one_as::<PrevActiveMembRow>()
    .await?;

    let start_base_ymd = match prev_active {
        Some(pm) if pm.is_trial == 0 && pm.term.as_deref() != Some("lifetime") => {
            if let Some(exp) = pm.expire_date.as_deref() {
                db::query!("SELECT DATE_FORMAT(DATE_ADD({exp}, INTERVAL 1 DAY), '%Y-%m-%d') AS d")
                    .select_one_as::<DateTextRow>()
                    .await?
                    .map(|r| r.d)
                    .unwrap_or_else(|| today_ymd.clone())
            } else {
                today_ymd.clone()
            }
        }
        _ => today_ymd.clone(),
    };

    let (start_ymd, expire_ymd, _, _) = match checkout::compute_membership_dates(
        &start_base_ymd,
        "regular",
        package.term.as_deref(),
        None,
    ) {
        Ok(v) => v,
        Err(msg) => {
            session.flash("error", msg);
            return Ok(Redirect::to(&back_url).into_response());
        }
    };

    let be = load_extended_settings(&session).await?;
    let lid = be.language_id;
    let settings_json = serde_json::to_string(&be).unwrap_or_else(|_| "{}".to_string());
    let currency = be.base_currency_text.clone().unwrap_or_else(|| "USD".to_string());
    let currency_symbol = be
        .base_currency_symbol
        .clone()
        .unwrap_or_else(|| currency.clone());
    let website_title = db::query!(
        "SELECT website_title FROM basic_settings WHERE language_id = {lid} LIMIT 1"
    )
    .scalar::<String>()
    .await
    .ok()
    .flatten()
    .unwrap_or_else(|| "ProResume".to_string());

    let base = site.base_url();
    let first_name = user.first_name.clone().unwrap_or_default();
    let last_name = user.last_name.clone().unwrap_or_default();
    let username = user.username.clone().unwrap_or_default();
    let email = user.email.clone().unwrap_or_default();
    let phone = user.phone.clone().unwrap_or_default();

    // Free / 100%-discounted package
    if price == 0.0 {
        let transaction_id = laravel::str::random(8);
        checkout::store(checkout::StoreArgs {
            user_id: Some(uid),
            first_name: first_name.clone(),
            last_name: last_name.clone(),
            email: email.clone(),
            phone: phone.clone(),
            username: username.clone(),
            password_hash: String::new(),
            status: 1,
            address: user.address.clone(),
            city: user.city.clone(),
            state: user.state.clone(),
            country: user.country.clone(),
            zip_code: user.zip_code.clone(),
            payment_method: "-".to_string(),
            transaction_id: transaction_id.clone(),
            transaction_details: Some("Free".to_string()),
            amount: 0.0,
            package_price: package.price,
            package_id: package.id,
            package_features: package.features.clone(),
            is_trial: 0,
            trial_days: 0,
            receipt: None,
            start_date: Some(start_ymd.clone()),
            expire_date: Some(expire_ymd.clone()),
            settings_json,
            currency: currency.clone(),
            currency_symbol,
            website_title: website_title.clone(),
            coupon: raw_coupon,
            coupon_amount,
            language_id: lid,
            site_url: base,
            mode: "online".to_string(),
        })
        .await?;

        let inv = mail::InvoiceMail {
            language_id: lid,
            template_type: "membership_extend",
            first_name: &first_name,
            last_name: &last_name,
            username: &username,
            email: &email,
            phone: &phone,
            package_title: package.title.as_deref().unwrap_or(""),
            package_price: package.price,
            amount: 0.0,
            payment_method: "Free",
            start_date: Some(&start_ymd),
            expire_date: Some(&expire_ymd),
            currency: &currency,
            currency_position: &be.base_currency_text_position,
            website_title: &website_title,
            order_id: &transaction_id,
        };
        if let Err(e) = mail::send_invoice_email(&inv).await {
            tracing::warn!("extend invoice email failed: {}", e);
        }
        session.flash("success", "Package extended successfully!");
        return Ok(Redirect::to("/user/dashboard").into_response());
    }

    // Check offline gateway first
    let offline_req_receipt = db::query!(
        "SELECT is_receipt FROM offline_gateways WHERE name = {payment_method} AND status = 1 LIMIT 1"
    )
    .scalar::<i64>()
    .await?;

    if let Some(is_receipt) = offline_req_receipt {
        let mut receipt_filename: Option<String> = None;
        let has_uploaded_file = input
            .receipt
            .as_ref()
            .map(|f| f.size() > 0 || !f.client_name().is_empty())
            .unwrap_or(false);

        if is_receipt == 1 && !has_uploaded_file {
            session.flash("error", "A payment receipt image (JPG or PNG) is required for this offline gateway.");
            return Ok(Redirect::to(&back_url).into_response());
        }
        if has_uploaded_file {
            if let Some(file) = &input.receipt {
                match helpers::save_validated_image_upload(
                    file,
                    "assets/front/img/membership/receipt",
                    "rcpt",
                    false,
                    5 * 1024 * 1024,
                )
                .await
                {
                    Ok(fname) => receipt_filename = Some(fname),
                    Err(err_msg) => {
                        session.flash("error", err_msg);
                        return Ok(Redirect::to(&back_url).into_response());
                    }
                }
            }
        }
        let transaction_id = laravel::str::random(8);
        checkout::store(checkout::StoreArgs {
            user_id: Some(uid),
            first_name,
            last_name,
            email,
            phone,
            username,
            password_hash: String::new(),
            status: 0,
            address: user.address,
            city: user.city,
            state: user.state,
            country: user.country,
            zip_code: user.zip_code,
            payment_method,
            transaction_id,
            transaction_details: Some("\"offline\"".to_string()),
            amount: price,
            package_price: package.price,
            package_id: package.id,
            package_features: package.features,
            is_trial: 0,
            trial_days: 0,
            receipt: receipt_filename,
            start_date: Some(start_ymd),
            expire_date: Some(expire_ymd),
            settings_json,
            currency,
            currency_symbol,
            website_title,
            coupon: raw_coupon,
            coupon_amount,
            language_id: lid,
            site_url: base,
            mode: "offline".to_string(),
        })
        .await?;
        session.flash(
            "success",
            "Offline package renewal submitted! It will activate once approved by admin.",
        );
        return Ok(Redirect::to("/user/payment-log").into_response());
    }

    // Online / Plugin gateways
    let online_payload = json!({
        "user_id": uid,
        "first_name": first_name,
        "last_name": last_name,
        "username": username,
        "password_hash": "",
        "email": email,
        "phone": phone,
        "address": user.address,
        "city": user.city,
        "state": user.state,
        "country": user.country,
        "zip_code": user.zip_code,
        "payment_method": payment_method,
        "package_id": package.id,
        "package_title": package.title,
        "package_price": package.price,
        "package_features": package.features,
        "price": price,
        "coupon": raw_coupon,
        "coupon_amount": coupon_amount,
        "is_trial": 0,
        "trial_days": 0,
        "start_date": start_ymd,
        "expire_date": expire_ymd,
        "settings_json": settings_json,
        "currency": currency,
        "currency_symbol": currency_symbol,
        "website_title": website_title,
        "package_type": "regular",
        "mode": "online",
        "status": 1,
        "language_id": lid,
        "site_url": base,
    });

    match gateways::initiate_package_payment(
        &session,
        &site,
        &request,
        &payment_method,
        price,
        &currency,
        Some(uid),
        &online_payload,
    )
    .await?
    {
        Some(resp) => {
            let http_resp = resp.into_http();
            let status = http_resp.status();
            let bytes = laravel::axum::body::to_bytes(http_resp.into_body(), 64 * 1024)
                .await
                .unwrap_or_default();
            let parsed: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            if status.is_success() {
                if let Some(url) = parsed.get("redirect").and_then(|v| v.as_str()) {
                    return Ok(Redirect::to(url).into_response());
                }
            }
            let err_msg = parsed
                .get("errors")
                .and_then(|e| e.get("payment_method"))
                .and_then(|a| a.get(0))
                .and_then(|v| v.as_str())
                .or_else(|| parsed.get("message").and_then(|v| v.as_str()))
                .unwrap_or("Payment gateway initialization failed.");
            session.flash("error", err_msg.to_string());
            Ok(Redirect::to(&back_url).into_response())
        }
        None => {
            session.flash("error", "Selected payment gateway is not supported.");
            Ok(Redirect::to(&back_url).into_response())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_profile_update_requires_core_fields_and_safe_slug() {
        let mut f = HashMap::new();
        assert!(validate_profile_update(&f).is_err());
        f.insert("first_name".into(), "Ali".into());
        f.insert("last_name".into(), "Rezaei".into());
        f.insert("username".into(), "alireza".into());
        assert!(validate_profile_update(&f).is_err());
        f.insert("phone".into(), "09120000000".into());
        assert!(validate_profile_update(&f).is_ok());

        // Reserved slugs rejected
        f.insert("username".into(), "admin".into());
        assert!(validate_profile_update(&f).is_err());
        f.insert("username".into(), "Pricing".into());
        assert!(validate_profile_update(&f).is_err());

        // Too short / invalid chars / too long rejected
        f.insert("username".into(), "ab".into());
        assert!(validate_profile_update(&f).is_err());
        f.insert("username".into(), "bad slug!".into());
        assert!(validate_profile_update(&f).is_err());
        f.insert("username".into(), "a".repeat(41));
        assert!(validate_profile_update(&f).is_err());
        f.insert("username".into(), "ali_reza-2026".into());
        assert!(validate_profile_update(&f).is_ok());
    }

    #[test]
    fn package_extend_pricing_and_preconditions() {
        assert_eq!(compute_payable_price(100.0, 25.0), 75.0);
        assert_eq!(compute_payable_price(20.0, 50.0), 0.0);

        assert!(validate_extend_preconditions(true, true, 10.0, "zarinpal").is_err());
        assert!(validate_extend_preconditions(false, false, 10.0, "zarinpal").is_err());
        assert!(validate_extend_preconditions(false, true, 10.0, "").is_err());
        assert!(validate_extend_preconditions(false, true, 0.0, "").is_ok());
        assert!(validate_extend_preconditions(false, true, 10.0, "zarinpal").is_ok());
    }
}
