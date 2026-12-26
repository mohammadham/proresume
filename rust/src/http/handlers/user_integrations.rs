//! Missing `updater/` features ported directly into Rust:
//! - User API Integration (`User\ApiIntegrationController`):
//!   - `GET /user/api-integration`
//!   - `POST /user/api-integration/update`
//!   - `POST /user/api-integration/regenerate-key`
//!   - `POST /user/api-integration/profile`
//!   - `GET /user/api-integration/cities/{province_id}`
//! - User Watermark & Enamad settings (`user_basic_settings`):
//!   - `GET /user/watermark-enamad`
//!   - `POST /user/watermark-enamad/update`

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Json, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::config::site::Site;
use crate::http::handlers::user_panel::render_user_panel;
use crate::support::helpers;
use crate::support::ssr::{esc, panel_brand, user_nav, PanelPage};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    service_type: Option<String>,
    specialty: Option<String>,
    state: Option<String>,
    city: Option<String>,
    district: Option<String>,
    address: Option<String>,
    lat: Option<f64>,
    lng: Option<f64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ApiIntRow {
    id: i64,
    api_key: Option<String>,
    app_type: Option<String>,
    is_active: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ProvinceRow {
    id: i64,
    name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CityRow {
    id: i64,
    name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct WmEnamadRow {
    watermark_status: i64,
    watermark_text: Option<String>,
    watermark_url: Option<String>,
    enamad_status: i64,
    enamad_site_id: Option<String>,
    enamad_code: Option<String>,
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!(
        "SELECT id, first_name, last_name, service_type, specialty, state, city, district, address, \
                CAST(lat AS DOUBLE) AS lat, CAST(lng AS DOUBLE) AS lng \
         FROM users WHERE id = {uid} AND status = 1 LIMIT 1"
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

pub fn validate_app_type(raw: &str) -> bool {
    matches!(raw.trim(), "barber" | "doctor")
}

pub fn validate_coords(lat: Option<f64>, lng: Option<f64>) -> bool {
    let lat_ok = lat.map(|v| (-90.0..=90.0).contains(&v)).unwrap_or(true);
    let lng_ok = lng.map(|v| (-180.0..=180.0).contains(&v)).unwrap_or(true);
    lat_ok && lng_ok
}

fn generate_api_key() -> String {
    format!("pr_{}", laravel::str::random(40))
}

/// `GET /user/api-integration`
pub async fn index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let integ = db::query!(
        "SELECT id, api_key, app_type, is_active FROM api_integrations WHERE user_id = {uid} LIMIT 1"
    )
    .select_one_as::<ApiIntRow>()
    .await?;
    let provinces = db::query!("SELECT id, name FROM provinces ORDER BY name ASC")
        .select_as::<ProvinceRow>()
        .await
        .unwrap_or_default();
    let mut prov_opts = String::new();
    let cur_state = u.state.clone().unwrap_or_default();
    let mut selected_province_id: Option<i64> = None;
    for p in &provinces {
        let pname = p.name.clone().unwrap_or_default();
        let is_sel = pname == cur_state;
        if is_sel {
            selected_province_id = Some(p.id);
        }
        let sel = if is_sel { " selected" } else { "" };
        prov_opts.push_str(&format!(
            "<option value=\"{}\" data-id=\"{}\"{}>{}</option>",
            esc(&pname),
            p.id,
            sel,
            esc(&pname)
        ));
    }
    let cur_city = u.city.clone().unwrap_or_default();
    let initial_cities = if let Some(pid) = selected_province_id {
        db::query!("SELECT id, name FROM cities WHERE province_id = {pid} ORDER BY name ASC")
            .select_as::<CityRow>()
            .await
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut city_opts = String::from("<option value=\"\">--</option>");
    let mut city_found = cur_city.is_empty();
    for c in &initial_cities {
        let cname = c.name.clone().unwrap_or_default();
        let is_sel = cname == cur_city;
        if is_sel {
            city_found = true;
        }
        let sel = if is_sel { " selected" } else { "" };
        city_opts.push_str(&format!(
            "<option value=\"{}\"{}>{}</option>",
            esc(&cname),
            sel,
            esc(&cname)
        ));
    }
    if !city_found {
        city_opts.push_str(&format!(
            "<option value=\"{}\" selected>{}</option>",
            esc(&cur_city),
            esc(&cur_city)
        ));
    }
    let (api_key, app_type, active) = match integ {
        Some(r) => (
            r.api_key.unwrap_or_default(),
            r.app_type.unwrap_or_else(|| "barber".to_string()),
            r.is_active == 1,
        ),
        None => (String::new(), u.service_type.clone().unwrap_or_else(|| "barber".to_string()), false),
    };
    let barber_sel = if app_type == "barber" { " selected" } else { "" };
    let doctor_sel = if app_type == "doctor" { " selected" } else { "" };
    let active_chk = if active { " checked" } else { "" };
    let body = format!(
        r#"<div class="card">
  <h3>API Integration &amp; Mobile App Sync</h3>
  <form method="post" action="/user/api-integration/update">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>Service Type *</label>
        <select name="app_type"><option value="barber"{barber_sel}>Barber / Salon</option><option value="doctor"{doctor_sel}>Doctor / Clinic</option></select>
      </div>
      <div class="field"><label>API Key</label><input value="{api_key}" readonly style="font-family:monospace"></div>
    </div>
    <label style="display:inline-flex;gap:8px;align-items:center;margin-bottom:14px">
      <input type="checkbox" name="is_active" value="1"{active_chk}> Enable public mobile API listing
    </label><br>
    <button class="btn" type="submit">Save Integration</button>
  </form>
  <form method="post" action="/user/api-integration/regenerate-key" style="margin-top:10px">
    <input type="hidden" name="_token" value="{csrf}">
    <button class="btn btn-outline" type="submit">Regenerate API Key</button>
  </form>
</div>
<div class="card">
  <h3>Provider Location &amp; Specialty</h3>
  <form method="post" action="/user/api-integration/profile">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>Specialty</label><input name="specialty" value="{spec}"></div>
      <div class="field"><label>Province / State</label><select name="state" id="provinceSelect"><option value="">--</option>{prov_opts}</select></div>
      <div class="field"><label>City</label><select name="city" id="citySelect">{city_opts}</select></div>
      <div class="field"><label>District</label><input name="district" value="{dist}"></div>
      <div class="field"><label>Latitude (-90..90)</label><input name="lat" value="{lat}"></div>
      <div class="field"><label>Longitude (-180..180)</label><input name="lng" value="{lng}"></div>
    </div>
    <div class="field"><label>Address</label><input name="address" value="{addr}"></div>
    <button class="btn" type="submit">Update Location</button>
  </form>
</div>
<script>
(function(){{
  var p = document.getElementById('provinceSelect');
  var c = document.getElementById('citySelect');
  if(!p || !c) return;
  p.addEventListener('change', function(){{
    var opt = p.options[p.selectedIndex];
    var pid = opt ? opt.getAttribute('data-id') : '';
    c.innerHTML = '<option value="">--</option>';
    if(!pid) return;
    fetch('/user/api-integration/cities/' + encodeURIComponent(pid))
      .then(function(r){{ return r.ok ? r.json() : []; }})
      .then(function(list){{
        if(!Array.isArray(list)) return;
        list.forEach(function(item){{
          if(!item || !item.name) return;
          var o = document.createElement('option');
          o.value = item.name;
          o.textContent = item.name;
          c.appendChild(o);
        }});
      }})
      .catch(function(){{}});
  }});
}})();
</script>"#,
        csrf = esc(&csrf),
        api_key = esc(&api_key),
        spec = esc(&u.specialty.unwrap_or_default()),
        dist = esc(&u.district.unwrap_or_default()),
        lat = esc(&u.lat.map(|v| v.to_string()).unwrap_or_default()),
        lng = esc(&u.lng.map(|v| v.to_string()).unwrap_or_default()),
        addr = esc(&u.address.unwrap_or_default()),
    );
    let uname = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    let nav = user_nav("api", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "API Integration",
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
    ))
}

/// `POST /user/api-integration/update`
pub async fn update(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let app_type = f.get("app_type").map(|s| s.trim()).unwrap_or("barber");
    if !validate_app_type(app_type) {
        session.flash("error", "Invalid service type.");
        return Ok(Redirect::to("/user/api-integration").into_response());
    }
    let is_active: i64 = if f.contains_key("is_active") { 1 } else { 0 };
    let existing = db::query!("SELECT id FROM api_integrations WHERE user_id = {uid} LIMIT 1")
        .scalar::<i64>().await?;
    if existing.is_some() {
        db::query!("UPDATE api_integrations SET app_type = {app_type}, is_active = {is_active}, updated_at = NOW() WHERE user_id = {uid}")
            .update().await?;
    } else {
        let key = generate_api_key();
        db::query!(
            "INSERT INTO api_integrations (user_id, api_key, app_type, is_active, created_at, updated_at) \
             VALUES ({uid}, {key}, {app_type}, {is_active}, NOW(), NOW())"
        ).insert().await?;
    }
    db::query!("UPDATE users SET service_type = {app_type}, updated_at = NOW() WHERE id = {uid}")
        .update().await?;
    session.flash("success", "تنظیمات با موفقیت ذخیره شد");
    Ok(Redirect::to("/user/api-integration").into_response())
}

/// `POST /user/api-integration/regenerate-key`
pub async fn regenerate_key(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let key = generate_api_key();
    db::query!("UPDATE api_integrations SET api_key = {key}, updated_at = NOW() WHERE user_id = {uid}")
        .update().await?;
    session.flash("success", "API Key با موفقیت بازنشانی شد");
    Ok(Redirect::to("/user/api-integration").into_response())
}

/// `POST /user/api-integration/profile`
pub async fn update_profile(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let lat = f.get("lat").and_then(|s| s.trim().parse::<f64>().ok());
    let lng = f.get("lng").and_then(|s| s.trim().parse::<f64>().ok());
    if !validate_coords(lat, lng) {
        session.flash("error", "Latitude/Longitude values are out of range.");
        return Ok(Redirect::to("/user/api-integration").into_response());
    }
    let spec = f.get("specialty").map(|s| s.trim()).unwrap_or("");
    let state = f.get("state").map(|s| s.trim()).unwrap_or("");
    let city = f.get("city").map(|s| s.trim()).unwrap_or("");
    let dist = f.get("district").map(|s| s.trim()).unwrap_or("");
    let addr = f.get("address").map(|s| s.trim()).unwrap_or("");
    db::query!(
        "UPDATE users SET specialty = {spec}, state = {state}, city = {city}, district = {dist}, \
         address = {addr}, lat = {lat}, lng = {lng}, updated_at = NOW() WHERE id = {uid}"
    ).update().await?;
    session.flash("success", "پروفایل با موفقیت به‌روزرسانی شد");
    Ok(Redirect::to("/user/api-integration").into_response())
}

/// `GET /user/api-integration/cities/{province_id}`
pub async fn cities(Params(province_id): Params<i64>) -> laravel::Result<Response> {
    let rows = db::query!("SELECT id, name FROM cities WHERE province_id = {province_id} ORDER BY name ASC")
        .select_as::<CityRow>()
        .await
        .unwrap_or_default();
    Ok(Json(json!(rows)).into_response())
}

// ---------- User Watermark & Enamad Settings ----------

/// `GET /user/watermark-enamad`
pub async fn wm_enamad_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let row = db::query!(
        "SELECT COALESCE(watermark_status, 0) AS watermark_status, watermark_text, watermark_url, \
                COALESCE(enamad_status, 0) AS enamad_status, enamad_site_id, enamad_code \
         FROM user_basic_settings WHERE user_id = {uid} LIMIT 1"
    )
    .select_one_as::<WmEnamadRow>()
    .await
    .ok()
    .flatten();
    let (ws, wt, wu, es, esi, ec) = match row {
        Some(r) => (
            r.watermark_status == 1,
            r.watermark_text.unwrap_or_default(),
            r.watermark_url.unwrap_or_default(),
            r.enamad_status == 1,
            r.enamad_site_id.unwrap_or_default(),
            r.enamad_code.unwrap_or_default(),
        ),
        None => (false, String::new(), String::new(), false, String::new(), String::new()),
    };
    let body = format!(
        r#"<div class="card" style="max-width:680px">
  <h3>Watermark &amp; Enamad Trust Seal</h3>
  <form method="post" action="/user/watermark-enamad/update">
    <input type="hidden" name="_token" value="{csrf}">
    <h4>Watermark Badge</h4>
    <label style="display:inline-flex;gap:8px;align-items:center;margin-bottom:10px">
      <input type="checkbox" name="watermark_status" value="1"{ws_chk}> Show Watermark Badge on Microsite
    </label>
    <div class="form-grid">
      <div class="field"><label>Badge Text</label><input name="watermark_text" value="{wt}"></div>
      <div class="field"><label>Badge URL</label><input name="watermark_url" value="{wu}"></div>
    </div>
    <h4>Enamad (اینماد)</h4>
    <label style="display:inline-flex;gap:8px;align-items:center;margin-bottom:10px">
      <input type="checkbox" name="enamad_status" value="1"{es_chk}> Show Enamad Seal on Microsite
    </label>
    <div class="form-grid">
      <div class="field"><label>Enamad Site ID</label><input name="enamad_site_id" value="{esi}"></div>
      <div class="field"><label>Enamad Code</label><input name="enamad_code" value="{ec}"></div>
    </div>
    <button class="btn" type="submit">Save Settings</button>
  </form>
</div>"#,
        csrf = esc(&csrf),
        ws_chk = if ws { " checked" } else { "" },
        wt = esc(&wt),
        wu = esc(&wu),
        es_chk = if es { " checked" } else { "" },
        esi = esc(&esi),
        ec = esc(&ec),
    );
    let uname = format!("{} {}", u.first_name.as_deref().unwrap_or(""), u.last_name.as_deref().unwrap_or(""));
    let nav = user_nav("wm", rtl);
    Ok(render_user_panel(
        &session,
        &PanelPage {
            title: "Watermark & Enamad",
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
    ))
}

/// `POST /user/watermark-enamad/update`
pub async fn wm_enamad_update(session: Session, site: Section<Site>, request: Request) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await { Ok(v) => v, Err(r) => return Ok(r) };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let ws: i64 = if f.contains_key("watermark_status") { 1 } else { 0 };
    let wt = f.get("watermark_text").map(|s| s.trim()).unwrap_or("");
    let raw_wu = f.get("watermark_url").map(|s| s.trim()).unwrap_or("");
    let wu = if raw_wu.is_empty() {
        String::new()
    } else {
        let checked = helpers::safe_http_url(raw_wu, false);
        if checked == "#" {
            session.flash("error", "Watermark URL must start with http:// or https://.");
            return Ok(Redirect::to("/user/watermark-enamad").into_response());
        }
        checked
    };
    let es: i64 = if f.contains_key("enamad_status") { 1 } else { 0 };
    let esi = f.get("enamad_site_id").map(|s| s.trim()).unwrap_or("");
    let ec = f.get("enamad_code").map(|s| s.trim()).unwrap_or("");
    let existing = db::query!("SELECT id FROM user_basic_settings WHERE user_id = {uid} LIMIT 1")
        .scalar::<i64>()
        .await?;
    if existing.is_some() {
        db::query!(
            "UPDATE user_basic_settings SET watermark_status = {ws}, watermark_text = {wt}, watermark_url = {wu}, \
             enamad_status = {es}, enamad_site_id = {esi}, enamad_code = {ec}, updated_at = NOW() WHERE user_id = {uid}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "INSERT INTO user_basic_settings (user_id, watermark_status, watermark_text, watermark_url, enamad_status, enamad_site_id, enamad_code, created_at, updated_at) \
             VALUES ({uid}, {ws}, {wt}, {wu}, {es}, {esi}, {ec}, NOW(), NOW())"
        )
        .insert()
        .await?;
    }
    session.flash("success", "Watermark & Enamad settings saved.");
    Ok(Redirect::to("/user/watermark-enamad").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_app_type_and_coordinates() {
        assert!(validate_app_type("barber"));
        assert!(validate_app_type("doctor"));
        assert!(!validate_app_type("unknown"));
        assert!(validate_coords(Some(35.6892), Some(51.3890)));
        assert!(!validate_coords(Some(99.0), Some(51.0)));
        assert!(!validate_coords(Some(35.0), Some(200.0)));
    }
}
