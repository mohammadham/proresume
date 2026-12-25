//! Mobile/public API v1 + token auth compatible with Laravel Sanctum tokens.
//! Port of app/Http/Controllers/API/{AuthController,ProviderController,AppointmentController}.php

use std::collections::HashMap;

use laravel::db;
use laravel::http::{IntoResponse, Json, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::support::helpers;
use crate::support::jalali::{
    format_jalali_iso, normalize_digits, normalize_iran_mobile, parse_iso_date,
};
use crate::support::rows::*;

#[derive(Debug, Serialize, db::FromRow)]
struct LoginUserRow {
    id: i64,
    password: Option<String>,
    status: i64,
}

#[derive(Debug, Serialize, db::FromRow)]
struct AuthTokenRow {
    id: i64,
    email: Option<String>,
    password: Option<String>,
    phone: Option<String>,
    status: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    token_id: i64,
    abilities: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SelfUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    photo: Option<String>,
    username: Option<String>,
    service_type: Option<String>,
    specialty: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    city: Option<String>,
    district: Option<String>,
    lat: Option<String>,
    lng: Option<String>,
    state: Option<String>,
    address: Option<String>,
    country: Option<String>,
    zip_code: Option<String>,
    featured: i64,
    preview_template: i64,
    template_img: Option<String>,
    template_serial_number: i64,
    feature_time: Option<String>,
    status: i64,
    online_status: i64,
    email_verified: i64,
    created_at: Option<String>,
    updated_at: Option<String>,
    subdomain_status: i64,
    template_name: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct MaxBookingRow {
    max_booking: Option<i64>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct ApiTehranClockRow {
    today: Option<String>,
    now_mins: Option<i64>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct ApiSerialLockRow {
    id: i64,
    serial_reset: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
struct ApiCategoryDetailRow {
    name: Option<String>,
    appointment_price: Option<f64>,
    duration_minutes: i64,
}

#[laravel::query]
#[derive(Default)]
pub struct ProviderQuery {
    pub page: Option<u32>,
    pub service_type: Option<String>,
    pub province: Option<String>,
    pub city: Option<String>,
    pub district: Option<String>,
    pub search: Option<String>,
}

#[laravel::query]
#[derive(Default)]
pub struct SlotsQuery {
    pub date: Option<String>,
}

#[laravel::query]
#[derive(Default)]
pub struct PageQuery {
    pub page: Option<u32>,
}

fn json_resp(status: StatusCode, value: Value) -> Response {
    Json(value).into_response().with_status(status)
}

fn unauthenticated() -> Response {
    json_resp(StatusCode::UNAUTHORIZED, json!({"message": "Unauthenticated."}))
}

fn validation_error(errors: Map<String, Value>) -> Response {
    let first = errors
        .values()
        .next()
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or("The given data was invalid.")
        .to_string();
    json_resp(
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({"message": first, "errors": errors}),
    )
}

fn provider_not_found(provider_id: i64) -> Response {
    json_resp(
        StatusCode::NOT_FOUND,
        json!({"message": format!("No query results for model [App\\Models\\User] {}", provider_id)}),
    )
}

fn push_error(errors: &mut Map<String, Value>, field: &str, message: impl Into<String>) {
    let entry = errors
        .entry(field.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(arr) = entry.as_array_mut() {
        arr.push(Value::String(message.into()));
    }
}

fn token_has_any_ability(abilities: Option<&str>, accepted: &[&str]) -> bool {
    let Some(raw) = abilities.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    items.iter().filter_map(|v| v.as_str()).any(|ab| {
        ab == "*" || accepted.iter().any(|req| *req == ab)
    })
}

fn forbidden_ability() -> Response {
    json_resp(
        StatusCode::FORBIDDEN,
        json!({"message": "This token does not have the required ability."}),
    )
}

async fn auth(request: &Request) -> laravel::Result<Option<AuthTokenRow>> {
    let Some(raw) = request.bearer_token() else {
        return Ok(None);
    };
    let Some((id_part, plain)) = raw.split_once('|') else {
        return Ok(None);
    };
    let Ok(token_id) = id_part.trim().parse::<i64>() else {
        return Ok(None);
    };
    let morph = "App\\Models\\User";
    let row = db::query!(
        "SELECT u.id, u.email, u.password, u.phone, u.status, u.first_name, u.last_name, t.id AS token_id, CAST(t.abilities AS CHAR) AS abilities \
         FROM personal_access_tokens t \
         JOIN users u ON u.id = t.tokenable_id \
         WHERE t.id = {token_id} \
           AND t.tokenable_type = {morph} \
           AND t.token = SHA2({plain}, 256) \
           AND u.status = 1 \
           AND (t.expires_at IS NULL OR t.expires_at > NOW()) \
         LIMIT 1"
    )
    .select_one_as::<AuthTokenRow>()
    .await?;
    if let Some(ref authed) = row {
        let tid = authed.token_id;
        let _ = db::query!(
            "UPDATE personal_access_tokens SET last_used_at = NOW() WHERE id = {tid} AND (last_used_at IS NULL OR last_used_at < DATE_SUB(NOW(), INTERVAL 1 MINUTE))"
        )
        .update()
        .await;
    }
    Ok(row)
}

async fn fetch_self_user(id: i64) -> laravel::Result<Option<SelfUserRow>> {
    db::query!(
        "SELECT id, first_name, last_name, photo, username, service_type, specialty, email, phone, city, district, CAST(lat AS CHAR) AS lat, CAST(lng AS CHAR) AS lng, state, address, country, zip_code, featured, preview_template, template_img, template_serial_number, DATE_FORMAT(feature_time, '%Y-%m-%d %H:%i:%s') AS feature_time, status, online_status, email_verified, DATE_FORMAT(created_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS created_at, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS updated_at, subdomain_status, template_name FROM users WHERE id = {id} LIMIT 1"
    )
    .select_one_as::<SelfUserRow>()
    .await
}

async fn fetch_public_provider(id: i64) -> laravel::Result<Option<PublicProviderRow>> {
    db::query!(
        "SELECT id, first_name, last_name, photo, username, service_type, specialty, city, district, CAST(lat AS CHAR) AS lat, CAST(lng AS CHAR) AS lng, state, address, country, zip_code, featured, preview_template, template_img, template_serial_number, DATE_FORMAT(feature_time, '%Y-%m-%d %H:%i:%s') AS feature_time, online_status, subdomain_status, template_name FROM users WHERE id = {id} AND status = 1 LIMIT 1"
    )
    .select_one_as::<PublicProviderRow>()
    .await
}

async fn api_integration_json(user_id: i64) -> laravel::Result<Value> {
    let row = db::query!(
        "SELECT id, user_id, is_active, app_type, CAST(settings AS CHAR) AS settings, DATE_FORMAT(created_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS created_at, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS updated_at FROM api_integrations WHERE user_id = {user_id} LIMIT 1"
    )
    .select_one_as::<PublicApiIntegrationRow>()
    .await?;
    Ok(match row {
        Some(a) => {
            let settings = match a.settings.as_deref() {
                Some(raw) if !raw.is_empty() => {
                    serde_json::from_str::<Value>(raw).unwrap_or(Value::Null)
                }
                _ => Value::Null,
            };
            json!({
                "id": a.id,
                "user_id": a.user_id,
                "is_active": a.is_active != 0,
                "app_type": a.app_type,
                "settings": settings,
                "created_at": a.created_at,
                "updated_at": a.updated_at,
            })
        }
        None => Value::Null,
    })
}

async fn with_integration(row: &PublicProviderRow) -> laravel::Result<Value> {
    let mut value = serde_json::to_value(row).unwrap_or_else(|_| json!({}));
    let integration = api_integration_json(row.id).await?;
    if let Value::Object(map) = &mut value {
        map.insert("api_integration".to_string(), integration);
    }
    Ok(value)
}

async fn issue_token(user_id: i64) -> laravel::Result<String> {
    let plain = laravel::str::random(40);
    let morph = "App\\Models\\User";
    let abilities = "[\"*\"]";
    let token_id = db::query!(
        "INSERT INTO personal_access_tokens (tokenable_type, tokenable_id, name, token, abilities, expires_at, created_at, updated_at) VALUES ({morph}, {user_id}, 'api-token', SHA2({plain}, 256), {abilities}, DATE_ADD(NOW(), INTERVAL 30 DAY), NOW(), NOW())"
    )
    .insert_returning_id()
    .await?
    .or_abort(500)?;
    Ok(format!("{}|{}", token_id, plain))
}

fn paginator(request: &Request, data: Vec<Value>, page: i64, per_page: i64, total: i64) -> Value {
    let path = format!("{}{}", request.origin(), request.path());
    let last_page = std::cmp::max(((total as f64) / (per_page as f64)).ceil() as i64, 1);
    let from = if total == 0 {
        Value::Null
    } else {
        json!((page - 1) * per_page + 1)
    };
    let to = if data.is_empty() {
        Value::Null
    } else {
        json!(std::cmp::min((page - 1) * per_page + data.len() as i64, total))
    };
    let mut links = Vec::new();
    links.push(json!({
        "url": if page > 1 { Value::String(format!("{}?page={}", path, page - 1)) } else { Value::Null },
        "label": "&laquo; Previous",
        "active": false
    }));
    for n in 1..=last_page {
        links.push(json!({
            "url": format!("{}?page={}", path, n),
            "label": n.to_string(),
            "active": n == page
        }));
    }
    links.push(json!({
        "url": if page < last_page { Value::String(format!("{}?page={}", path, page + 1)) } else { Value::Null },
        "label": "Next &raquo;",
        "active": false
    }));
    json!({
        "current_page": page,
        "data": data,
        "first_page_url": format!("{}?page=1", path),
        "from": from,
        "last_page": last_page,
        "last_page_url": format!("{}?page={}", path, last_page),
        "links": links,
        "next_page_url": if page < last_page { Value::String(format!("{}?page={}", path, page + 1)) } else { Value::Null },
        "path": path,
        "per_page": per_page,
        "prev_page_url": if page > 1 { Value::String(format!("{}?page={}", path, page - 1)) } else { Value::Null },
        "to": to,
        "total": total,
    })
}

// ---------------------------------------------------------------------------
// AuthController
// ---------------------------------------------------------------------------

#[laravel::input]
pub struct ApiRegisterInput {
    pub name: Option<String>,
    pub email: Option<String>,
    pub password: Option<String>,
    pub password_confirmation: Option<String>,
    pub phone: Option<String>,
}

pub async fn register(request: Request) -> laravel::Result<Response> {
    let input = request.parse::<ApiRegisterInput>()?;
    let name = input.name.clone().unwrap_or_default().trim().to_string();
    let email = input.email.clone().unwrap_or_default().trim().to_string();
    let password = input.password.clone().unwrap_or_default();
    let confirmation = input.password_confirmation.clone().unwrap_or_default();
    let phone_raw = input.phone.clone().unwrap_or_default().trim().to_string();
    let phone: Option<String> = (!phone_raw.is_empty()).then(|| phone_raw.clone());

    let mut errors = Map::new();
    if name.is_empty() {
        push_error(&mut errors, "name", "The name field is required.");
    } else if name.chars().count() > 255 {
        push_error(&mut errors, "name", "The name field must not be greater than 255 characters.");
    }
    if email.is_empty() {
        push_error(&mut errors, "email", "The email field is required.");
    } else if !helpers::is_valid_email(&email) {
        push_error(&mut errors, "email", "The email field must be a valid email address.");
    } else if email.chars().count() > 255 {
        push_error(&mut errors, "email", "The email field must not be greater than 255 characters.");
    } else {
        let taken = db::query!("SELECT COUNT(*) FROM users WHERE email = {email}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if taken > 0 {
            push_error(&mut errors, "email", "The email has already been taken.");
        }
    }
    if password.is_empty() {
        push_error(&mut errors, "password", "The password field is required.");
    } else if password.chars().count() < 6 {
        push_error(&mut errors, "password", "The password field must be at least 6 characters.");
    } else if password != confirmation {
        push_error(&mut errors, "password", "The password field confirmation does not match.");
    }
    if phone_raw.chars().count() > 20 {
        push_error(&mut errors, "phone", "The phone field must not be greater than 20 characters.");
    }
    if !errors.is_empty() {
        return Ok(json_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"success": false, "errors": errors}),
        ));
    }

    let hash = laravel::hash::make(&password).await?.as_str().to_string();
    let user_id = db::query!(
        "INSERT INTO users (email, password, phone, status, created_at, updated_at) VALUES ({email}, {hash}, {phone}, 1, NOW(), NOW())"
    )
    .insert_returning_id()
    .await?
    .or_abort(500)?;

    let mut name_parts = name.splitn(2, ' ');
    let first_name = name_parts.next().unwrap_or("");
    let last_name = name_parts.next().unwrap_or("");
    let contact = phone.clone();
    db::query!(
        "INSERT INTO customers (user_id, first_name, last_name, email, password, contact_number, status, created_at, updated_at) VALUES ({user_id}, {first_name}, {last_name}, {email}, {hash}, {contact}, 1, NOW(), NOW())"
    )
    .insert()
    .await?;

    let token = issue_token(user_id).await?;
    let user = fetch_self_user(user_id).await?;
    Ok(json_resp(
        StatusCode::CREATED,
        json!({
            "success": true,
            "message": "ثبت‌نام با موفقیت انجام شد",
            "data": {"user": user, "token": token},
        }),
    ))
}

#[laravel::input]
pub struct ApiLoginInput {
    pub login: Option<String>,
    pub password: Option<String>,
}

pub async fn login(request: Request) -> laravel::Result<Response> {
    let input = request.parse::<ApiLoginInput>()?;
    let login = input.login.clone().unwrap_or_default().trim().to_string();
    let password = input.password.clone().unwrap_or_default();

    let mut errors = Map::new();
    if login.trim().is_empty() {
        push_error(&mut errors, "login", "The login field is required.");
    }
    if password.is_empty() {
        push_error(&mut errors, "password", "The password field is required.");
    }
    if !errors.is_empty() {
        return Ok(json_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"success": false, "errors": errors}),
        ));
    }

    let user = db::query!(
        "SELECT id, password, status FROM users WHERE email = {login} OR phone = {login} LIMIT 1"
    )
    .select_one_as::<LoginUserRow>()
    .await?;
    let valid = match &user {
        Some(u) => match &u.password {
            Some(hash) => laravel::hash::check(&password, hash).await,
            None => false,
        },
        None => false,
    };
    let Some(user) = user.filter(|_| valid) else {
        return Ok(json_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({
                "message": "اطلاعات ورود نادرست است",
                "errors": {"login": ["اطلاعات ورود نادرست است"]},
            }),
        ));
    };
    if user.status != 1 {
        return Ok(json_resp(
            StatusCode::FORBIDDEN,
            json!({"success": false, "message": "حساب کاربری شما غیرفعال است"}),
        ));
    }
    let token = issue_token(user.id).await?;
    let full = fetch_self_user(user.id).await?;
    Ok(Json(json!({
        "success": true,
        "message": "ورود با موفقیت انجام شد",
        "data": {"user": full, "token": token},
    }))
    .into_response())
}

pub async fn logout(request: Request) -> laravel::Result<Response> {
    let Some(auth_user) = auth(&request).await? else {
        return Ok(unauthenticated());
    };
    let token_id = auth_user.token_id;
    db::query!("DELETE FROM personal_access_tokens WHERE id = {token_id}")
        .delete()
        .await?;
    Ok(Json(json!({"success": true, "message": "خروج با موفقیت انجام شد"})).into_response())
}

pub async fn profile(request: Request) -> laravel::Result<Response> {
    let Some(auth_user) = auth(&request).await? else {
        return Ok(unauthenticated());
    };
    if !token_has_any_ability(auth_user.abilities.as_deref(), &["profile", "read"]) {
        return Ok(forbidden_ability());
    }
    let user = fetch_self_user(auth_user.id).await?;
    Ok(Json(json!({"success": true, "data": user})).into_response())
}

pub async fn legacy_user(request: Request) -> laravel::Result<Response> {
    let Some(auth_user) = auth(&request).await? else {
        return Ok(unauthenticated());
    };
    if !token_has_any_ability(auth_user.abilities.as_deref(), &["profile", "read"]) {
        return Ok(forbidden_ability());
    }
    let user = fetch_self_user(auth_user.id).await?;
    match user {
        Some(u) => Ok(Json(u).into_response()),
        None => Ok(unauthenticated()),
    }
}

// ---------------------------------------------------------------------------
// ProviderController
// ---------------------------------------------------------------------------

pub async fn providers_index(
    Query(query): Query<ProviderQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let page = query.page.unwrap_or(1).max(1) as i64;
    let per_page: i64 = 20;
    let offset = (page - 1) * per_page;
    let service_type = query.service_type.clone().unwrap_or_default();
    let province = query.province.clone().unwrap_or_default();
    let city = query.city.clone().unwrap_or_default();
    let district = query.district.clone().unwrap_or_default();
    let search = query.search.clone().unwrap_or_default();
    let search_like = format!("%{}%", search);

    let st1 = service_type.clone();
    let st1b = service_type.clone();
    let pr1 = province.clone();
    let pr1b = province.clone();
    let ci1 = city.clone();
    let ci1b = city.clone();
    let di1 = district.clone();
    let di1b = district.clone();
    let se1 = search.clone();
    let se_like1 = search_like.clone();
    let se_like2 = search_like.clone();
    let count = db::query!(
        "SELECT COUNT(*) FROM users u WHERE u.status = 1 AND u.service_type IS NOT NULL AND ({st1} = '' OR u.service_type = {st1b}) AND ({pr1} = '' OR u.state = {pr1b}) AND ({ci1} = '' OR u.city = {ci1b}) AND ({di1} = '' OR u.district = {di1b}) AND ({se1} = '' OR u.first_name LIKE {se_like1} OR u.last_name LIKE {se_like2}) AND EXISTS (SELECT 1 FROM api_integrations ai WHERE ai.user_id = u.id AND ai.is_active = 1)"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let st2 = service_type.clone();
    let st2b = service_type.clone();
    let pr2 = province.clone();
    let pr2b = province.clone();
    let ci2 = city.clone();
    let ci2b = city.clone();
    let di2 = district.clone();
    let di2b = district.clone();
    let se2 = search.clone();
    let se_like3 = search_like.clone();
    let se_like4 = search_like.clone();
    let rows = db::query!(
        "SELECT u.id, u.first_name, u.last_name, u.photo, u.username, u.service_type, u.specialty, u.city, u.district, CAST(u.lat AS CHAR) AS lat, CAST(u.lng AS CHAR) AS lng, u.state, u.address, u.country, u.zip_code, u.featured, u.preview_template, u.template_img, u.template_serial_number, DATE_FORMAT(u.feature_time, '%Y-%m-%d %H:%i:%s') AS feature_time, u.online_status, u.subdomain_status, u.template_name FROM users u WHERE u.status = 1 AND u.service_type IS NOT NULL AND ({st2} = '' OR u.service_type = {st2b}) AND ({pr2} = '' OR u.state = {pr2b}) AND ({ci2} = '' OR u.city = {ci2b}) AND ({di2} = '' OR u.district = {di2b}) AND ({se2} = '' OR u.first_name LIKE {se_like3} OR u.last_name LIKE {se_like4}) AND EXISTS (SELECT 1 FROM api_integrations ai WHERE ai.user_id = u.id AND ai.is_active = 1) ORDER BY u.id LIMIT {per_page} OFFSET {offset}"
    )
    .select_as::<PublicProviderRow>()
    .await?;

    let mut data = Vec::new();
    for row in rows {
        data.push(with_integration(&row).await?);
    }
    let page_json = paginator(&request, data, page, per_page, count);
    Ok(Json(json!({"success": true, "data": page_json})).into_response())
}

pub async fn providers_show(Params(id): Params<i64>) -> laravel::Result<Response> {
    let row = db::query!(
        "SELECT id, first_name, last_name, photo, username, service_type, specialty, city, district, CAST(lat AS CHAR) AS lat, CAST(lng AS CHAR) AS lng, state, address, country, zip_code, featured, preview_template, template_img, template_serial_number, DATE_FORMAT(feature_time, '%Y-%m-%d %H:%i:%s') AS feature_time, online_status, subdomain_status, template_name FROM users WHERE id = {id} AND status = 1 AND service_type IS NOT NULL LIMIT 1"
    )
    .select_one_as::<PublicProviderRow>()
    .await?;
    let not_found = || {
        json_resp(
            StatusCode::NOT_FOUND,
            json!({"success": false, "message": "ارائه‌دهنده یافت نشد"}),
        )
    };
    let Some(row) = row else {
        return Ok(not_found());
    };
    let active = db::query!(
        "SELECT COUNT(*) FROM api_integrations WHERE user_id = {id} AND is_active = 1"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if active == 0 {
        return Ok(not_found());
    }
    let data = with_integration(&row).await?;
    Ok(Json(json!({"success": true, "data": data})).into_response())
}

pub async fn providers_map(
    Query(query): Query<ProviderQuery>,
) -> laravel::Result<Response> {
    let service_type = query.service_type.clone().unwrap_or_default();
    let province = query.province.clone().unwrap_or_default();
    let city = query.city.clone().unwrap_or_default();

    let st1 = service_type.clone();
    let st1b = service_type.clone();
    let pr1 = province.clone();
    let pr1b = province.clone();
    let ci1 = city.clone();
    let ci1b = city.clone();
    let rows = db::query!(
        "SELECT u.id, u.first_name, u.last_name, CAST(u.lat AS CHAR) AS lat, CAST(u.lng AS CHAR) AS lng, u.city, u.address, u.photo FROM users u WHERE u.status = 1 AND u.service_type IS NOT NULL AND u.lat IS NOT NULL AND u.lng IS NOT NULL AND ({st1} = '' OR u.service_type = {st1b}) AND ({pr1} = '' OR u.state = {pr1b}) AND ({ci1} = '' OR u.city = {ci1b}) AND EXISTS (SELECT 1 FROM api_integrations ai WHERE ai.user_id = u.id AND ai.is_active = 1) ORDER BY u.id"
    )
    .select_as::<MapProviderRow>()
    .await?;
    let mut data = Vec::new();
    for row in rows {
        let mut value = serde_json::to_value(&row).unwrap_or_else(|_| json!({}));
        let integration = api_integration_json(row.id).await?;
        if let Value::Object(map) = &mut value {
            map.insert("api_integration".to_string(), integration);
        }
        data.push(value);
    }
    Ok(Json(json!({"success": true, "data": data})).into_response())
}

// ---------------------------------------------------------------------------
// AppointmentController
// ---------------------------------------------------------------------------

fn is_ymd(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return false;
    }
    let month: u32 = value[5..7].parse().unwrap_or(0);
    let day: u32 = value[8..10].parse().unwrap_or(0);
    let year: i32 = value[0..4].parse().unwrap_or(0);
        if year < 1900 || year > 9999 || !(1..=12).contains(&month) || day == 0 || day > 31 {
        return false;
    }
    true
}

async fn weekday_for(date: &str) -> laravel::Result<Option<String>> {
    let valid = db::query!(
        "SELECT DATE_FORMAT(STR_TO_DATE({date}, '%Y-%m-%d'), '%Y-%m-%d') AS d"
    )
    .select_one_as::<DateRow>()
    .await?
    .and_then(|r| r.d);
    if valid.as_deref() != Some(date) {
        return Ok(None);
    }
    let date2 = date.to_string();
    let row = db::query!("SELECT DAYNAME(STR_TO_DATE({date2}, '%Y-%m-%d')) AS d")
        .select_one_as::<DateRow>()
        .await?;
    Ok(row.and_then(|r| r.d))
}

async fn provider_by_id(id: i64) -> laravel::Result<Option<PublicProviderRow>> {
    db::query!(
        "SELECT id, first_name, last_name, photo, username, service_type, specialty, city, district, CAST(lat AS CHAR) AS lat, CAST(lng AS CHAR) AS lng, state, address, country, zip_code, featured, preview_template, template_img, template_serial_number, DATE_FORMAT(feature_time, '%Y-%m-%d %H:%i:%s') AS feature_time, online_status, subdomain_status, template_name FROM users WHERE id = {id} AND status = 1 AND service_type IS NOT NULL LIMIT 1"
    )
    .select_one_as::<PublicProviderRow>()
    .await
}

fn api_effective_cap(max_booking: Option<i64>) -> i64 {
    max_booking.filter(|&n| n > 0).unwrap_or(1)
}

fn api_parse_time_minutes(raw: &str) -> Option<u32> {
    let norm = normalize_digits(raw).trim().to_uppercase();
    if norm.is_empty() {
        return None;
    }
    let is_pm = norm.ends_with("PM");
    let is_am = norm.ends_with("AM");
    let time_part = norm.trim_end_matches("PM").trim_end_matches("AM").trim();
    let (h_str, m_str) = time_part.split_once(':')?;
    let mut hour: u32 = h_str.trim().parse().ok()?;
    let min: u32 = m_str.trim().parse().ok()?;
    if min >= 60 {
        return None;
    }
    if is_am || is_pm {
        if hour == 0 || hour > 12 {
            return None;
        }
        if is_am {
            if hour == 12 {
                hour = 0;
            }
        } else if hour != 12 {
            hour += 12;
        }
    } else if hour >= 24 {
        return None;
    }
    Some(hour * 60 + min)
}

fn api_generate_tracking_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let seed = laravel::str::random(12);
    let mut out = String::from("PR-");
    for b in seed.bytes().take(6) {
        out.push(ALPHABET[(b as usize) % ALPHABET.len()] as char);
    }
    out
}

async fn api_tehran_now() -> laravel::Result<(String, u32)> {
    let row = db::query!(
        "SELECT DATE_FORMAT(DATE_ADD(UTC_TIMESTAMP(), INTERVAL 210 MINUTE), '%Y-%m-%d') AS today, \
                (HOUR(DATE_ADD(UTC_TIMESTAMP(), INTERVAL 210 MINUTE)) * 60 + MINUTE(DATE_ADD(UTC_TIMESTAMP(), INTERVAL 210 MINUTE))) AS now_mins"
    )
    .select_one_as::<ApiTehranClockRow>()
    .await?;
    let today = row
        .as_ref()
        .and_then(|r| r.today.clone())
        .unwrap_or_else(|| "2026-12-22".to_string());
    let now_mins = row.and_then(|r| r.now_mins).unwrap_or(0).clamp(0, 1439) as u32;
    Ok((today, now_mins))
}

pub async fn appointment_slots(
    Params(provider_id): Params<i64>,
    Query(query): Query<SlotsQuery>,
) -> laravel::Result<Response> {
    let Some(provider) = provider_by_id(provider_id).await? else {
        return Ok(provider_not_found(provider_id));
    };
    let date = normalize_digits(query.date.clone().unwrap_or_default().trim());
    let mut errors = Map::new();
    if date.is_empty() {
        push_error(&mut errors, "date", "The date field is required.");
    } else if !is_ymd(&date) || parse_iso_date(&date).is_none() {
        push_error(&mut errors, "date", "The date does not match the format Y-m-d.");
    }
    if !errors.is_empty() {
        return Ok(validation_error(errors));
    }
    let Some(day) = weekday_for(&date).await? else {
        return Ok(json_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({
                "message": "The date does not match the format Y-m-d.",
                "errors": {"date": ["The date does not match the format Y-m-d."]},
            }),
        ));
    };

    let jalali_date = format_jalali_iso(&date).unwrap_or_default();
    let (today, now_mins) = api_tehran_now().await?;
    if date < today {
        return Ok(Json(json!({
            "success": true,
            "data": {
                "provider": provider,
                "date": date,
                "jalali_date": jalali_date,
                "day": day,
                "is_holiday": false,
                "is_weekend": false,
                "slots": [],
            }
        }))
        .into_response());
    }

    let is_holiday = db::query!(
        "SELECT COUNT(*) FROM user_holidays WHERE user_id = {provider_id} AND date = {date}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0) > 0;
    let day_lower = day.to_lowercase();
    let is_weekend = db::query!(
        "SELECT weekend FROM user_days WHERE user_id = {provider_id} AND LOWER(day) = {day_lower} LIMIT 1"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0) == 1;

    if is_holiday || is_weekend {
        return Ok(Json(json!({
            "success": true,
            "data": {
                "provider": provider,
                "date": date,
                "jalali_date": jalali_date,
                "day": day,
                "is_holiday": is_holiday,
                "is_weekend": is_weekend,
                "slots": [],
            }
        }))
        .into_response());
    }

    let slots_rows = db::query!(
        "SELECT id, user_id, day, start, end, max_booking, DATE_FORMAT(created_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS created_at, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS updated_at FROM user_time_slots WHERE user_id = {provider_id} AND LOWER(day) = {day_lower} ORDER BY start"
    )
    .select_as::<TimeSlotRow>()
    .await?;
    let booked_rows = db::query!(
        "SELECT time FROM appointment_bookings WHERE user_id = {provider_id} AND date = {date} AND status IN (1, 2, 3)"
    )
    .select_as::<BookingTimeRow>()
    .await?;
    let mut booked: HashMap<String, i64> = HashMap::new();
    for b in booked_rows {
        if let Some(t) = b.time {
            *booked.entry(t).or_insert(0) += 1;
        }
    }
    let is_today = date == today;
    let mut slots = Vec::new();
    for s in slots_rows {
        let start = s.start.clone().unwrap_or_default();
        let end = s.end.clone().unwrap_or_default();
        let label = format!("{} - {}", start, end);
        let taken = *booked.get(&label).unwrap_or(&0);
        let cap = api_effective_cap(s.max_booking);
        let remaining = (cap - taken).max(0);
        let past_today = is_today
            && api_parse_time_minutes(&start)
                .map(|m| m <= now_mins)
                .unwrap_or(false);
        let available = remaining > 0 && !past_today;
        slots.push(json!({
            "id": s.id,
            "user_id": s.user_id,
            "day": s.day,
            "start": s.start,
            "end": s.end,
            "max_booking": cap,
            "created_at": s.created_at,
            "updated_at": s.updated_at,
            "time": label,
            "booked_count": taken,
            "remaining": remaining,
            "is_available": available,
        }));
    }
    Ok(Json(json!({
        "success": true,
        "data": {
            "provider": provider,
            "date": date,
            "jalali_date": jalali_date,
            "day": day,
            "is_holiday": false,
            "is_weekend": false,
            "slots": slots,
        }
    }))
    .into_response())
}

#[laravel::input]
pub struct ApiAppointmentInput {
    pub provider_id: Option<String>,
    pub category_id: Option<String>,
    pub booking_date: Option<String>,
    pub time_slot_id: Option<String>,
    pub notes: Option<String>,
}

pub async fn appointment_store(request: Request) -> laravel::Result<Response> {
    let Some(auth_user) = auth(&request).await? else {
        return Ok(unauthenticated());
    };
    if !token_has_any_ability(auth_user.abilities.as_deref(), &["appointments:write", "write"]) {
        return Ok(forbidden_ability());
    }
    let input = request.parse::<ApiAppointmentInput>()?;
    let provider_raw = input.provider_id.clone().unwrap_or_default().trim().to_string();
    let category_raw = input.category_id.clone().unwrap_or_default().trim().to_string();
    let booking_date = normalize_digits(input.booking_date.clone().unwrap_or_default().trim());
    let slot_raw = input.time_slot_id.clone().unwrap_or_default().trim().to_string();
    let notes_raw = input.notes.clone().unwrap_or_default().trim().to_string();
    let notes: Option<String> = if notes_raw.is_empty() { None } else { Some(notes_raw) };

    let mut errors = Map::new();
    let mut provider_id: Option<i64> = None;
    if provider_raw.is_empty() {
        push_error(&mut errors, "provider_id", "The provider id field is required.");
    } else {
        match provider_raw.parse::<i64>() {
            Ok(pid) => {
                let exists = db::query!("SELECT COUNT(*) FROM users WHERE id = {pid}")
                    .scalar::<i64>()
                    .await?
                    .unwrap_or(0);
                if exists > 0 {
                    provider_id = Some(pid);
                } else {
                    push_error(&mut errors, "provider_id", "The selected provider id is invalid.");
                }
            }
            Err(_) => push_error(&mut errors, "provider_id", "The selected provider id is invalid."),
        }
    }
    let mut category_id: Option<i64> = None;
    if !category_raw.is_empty() {
        match category_raw.parse::<i64>() {
            Ok(cid) => {
                let exists = db::query!("SELECT COUNT(*) FROM categories WHERE id = {cid}")
                    .scalar::<i64>()
                    .await?
                    .unwrap_or(0);
                if exists > 0 {
                    category_id = Some(cid);
                } else {
                    push_error(&mut errors, "category_id", "The selected category id is invalid.");
                }
            }
            Err(_) => push_error(&mut errors, "category_id", "The selected category id is invalid."),
        }
    }
    if booking_date.is_empty() {
        push_error(&mut errors, "booking_date", "The booking date field is required.");
    } else if !is_ymd(&booking_date) {
        push_error(&mut errors, "booking_date", "The booking date does not match the format Y-m-d.");
    }
    let mut slot_id: Option<i64> = None;
    if !slot_raw.is_empty() {
        match slot_raw.parse::<i64>() {
            Ok(sid) => {
                let exists = db::query!("SELECT COUNT(*) FROM user_time_slots WHERE id = {sid}")
                    .scalar::<i64>()
                    .await?
                    .unwrap_or(0);
                if exists > 0 {
                    slot_id = Some(sid);
                } else {
                    push_error(&mut errors, "time_slot_id", "The selected time slot id is invalid.");
                }
            }
            Err(_) => push_error(&mut errors, "time_slot_id", "The selected time slot id is invalid."),
        }
    }
    if !errors.is_empty() {
        return Ok(validation_error(errors));
    }
    let provider_id = provider_id.unwrap_or(-1);
    let Some(_provider) = provider_by_id(provider_id).await? else {
        return Ok(provider_not_found(provider_id));
    };
    let Some(weekday) = weekday_for(&booking_date).await? else {
        return Ok(json_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({
                "message": "The booking date does not match the format Y-m-d.",
                "errors": {"booking_date": ["The booking date does not match the format Y-m-d."]},
            }),
        ));
    };
    if let Some(cid) = category_id {
        let owns = db::query!(
            "SELECT COUNT(*) FROM categories WHERE id = {cid} AND user_id = {provider_id} LIMIT 1"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        if owns == 0 {
            return Ok(json_resp(
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({
                    "message": "The selected category id is invalid.",
                    "errors": {"category_id": ["The selected category id is invalid."]},
                }),
            ));
        }
    }

    let basic = db::query!(
        "SELECT user_id, CAST(appointment_price AS DOUBLE) AS appointment_price, CAST(serial_reset AS CHAR) AS serial_reset FROM user_basic_settings WHERE user_id = {provider_id} ORDER BY id DESC LIMIT 1"
    )
    .select_one_as::<BasicSettingUserRow>()
    .await?;

    let (today, now_mins) = api_tehran_now().await?;
    if booking_date < today {
        return Ok(json_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({
                "message": "The booking date must not be in the past.",
                "errors": {"booking_date": ["The booking date must not be in the past."]},
            }),
        ));
    }

    let auth_id = auth_user.id;
    let customer = db::query!(
        "SELECT id, first_name, last_name, email, password FROM customers WHERE user_id = {auth_id} LIMIT 1"
    )
    .select_one_as::<CustomerRow>()
    .await?;

    let mut slot_label: Option<String> = None;
    let mut slot_start: Option<String> = None;
    if let Some(sid) = slot_id {
        let slot = db::query!(
            "SELECT id, user_id, day, start, end, max_booking, DATE_FORMAT(created_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS created_at, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS updated_at FROM user_time_slots WHERE id = {sid} AND user_id = {provider_id} LIMIT 1"
        )
        .select_one_as::<TimeSlotRow>()
        .await?;
        let Some(slot) = slot else {
            return Ok(json_resp(
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({"success": false, "message": "بازه زمانی انتخاب شده متعلق به این ارائه‌دهنده نیست"}),
            ));
        };
        let s_start = slot.start.clone().unwrap_or_default();
        let label = format!(
            "{} - {}",
            s_start,
            slot.end.clone().unwrap_or_default()
        );
        let slot_day = slot.day.clone().unwrap_or_default().to_lowercase();
        if slot_day != weekday.to_lowercase() {
            return Ok(json_resp(
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({"success": false, "message": "بازه زمانی برای این روز هفته معتبر نیست"}),
            ));
        }
        if booking_date == today
            && api_parse_time_minutes(&s_start)
                .map(|m| m <= now_mins)
                .unwrap_or(false)
        {
            return Ok(json_resp(
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({"success": false, "message": "زمان این بازه گذشته است"}),
            ));
        }
        let slot_time = label.clone();
        let taken = db::query!(
            "SELECT COUNT(*) FROM appointment_bookings WHERE user_id = {provider_id} AND date = {booking_date} AND time = {slot_time} AND status IN (1, 2, 3)"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        if taken >= api_effective_cap(slot.max_booking) {
            return Ok(json_resp(
                StatusCode::CONFLICT,
                json!({"success": false, "message": "این بازه زمانی قبلاً رزرو شده است"}),
            ));
        }
        slot_start = Some(s_start);
        slot_label = Some(label);
    }

    let mut price = basic
        .as_ref()
        .and_then(|b| b.appointment_price)
        .unwrap_or(0.0);
    let mut service_name: Option<String> = None;
    let mut duration_minutes: i64 = 30;
    if let Some(cid) = category_id {
        let cat = db::query!(
            "SELECT name, CAST(appointment_price AS DOUBLE) AS appointment_price, COALESCE(duration_minutes, 30) AS duration_minutes \
             FROM categories WHERE id = {cid} AND user_id = {provider_id} LIMIT 1"
        )
        .select_one_as::<ApiCategoryDetailRow>()
        .await?;
        if let Some(cat) = cat {
            price = cat.appointment_price.unwrap_or(price);
            service_name = cat.name;
            if cat.duration_minutes > 0 {
                duration_minutes = cat.duration_minutes;
            }
        }
    }

    let customer_id = match customer {
        Some(c) => c.id,
        None => {
            let full = helpers::full_name(auth_user.first_name.as_deref(), auth_user.last_name.as_deref());
            let mut parts = full.splitn(2, ' ');
            let first_name = parts.next().unwrap_or("");
            let last_name = parts.next().unwrap_or("");
            let email = auth_user.email.clone();
            let password = auth_user.password.clone();
            let contact = auth_user.phone.clone();
            let uid = auth_user.id;
            db::query!(
                "INSERT INTO customers (user_id, first_name, last_name, email, password, contact_number, status, created_at, updated_at) VALUES ({uid}, {first_name}, {last_name}, {email}, {password}, {contact}, 1, NOW(), NOW())"
            )
            .insert_returning_id()
            .await?
            .or_abort(500)?
        }
    };

    let full_name = helpers::full_name(auth_user.first_name.as_deref(), auth_user.last_name.as_deref());
    let appointment_name = if full_name.is_empty() {
        auth_user.email.clone()
    } else {
        Some(full_name)
    };
    let user_email = auth_user.email.clone();
    let user_phone = auth_user
        .phone
        .as_deref()
        .and_then(normalize_iran_mobile)
        .or_else(|| auth_user.phone.clone());
    let weekday_low = weekday.to_lowercase();
    let price_decimal = price.clamp(0.0, 999_999.99);
    let total_amount_str = format!("{price:.2}");

    // Lock the slot row & settings row and re-check availability inside one
    // transaction, so concurrent requests cannot book the last place twice
    // or collide on serial_reset.
    let booked = db::transaction(async |tx| -> laravel::Result<Option<(i64, String)>> {
        let is_hol = db::query!(
            tx,
            "SELECT COUNT(*) FROM user_holidays WHERE user_id = {provider_id} AND date = {booking_date}"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0) > 0;
        if is_hol {
            return Ok(None);
        }
        let is_wknd = db::query!(
            tx,
            "SELECT weekend FROM user_days WHERE user_id = {provider_id} AND LOWER(day) = {weekday_low} LIMIT 1"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0) == 1;
        if is_wknd {
            return Ok(None);
        }

        if let Some(sid) = slot_id {
            let locked = db::query!(
                tx,
                "SELECT max_booking FROM user_time_slots WHERE id = {sid} AND user_id = {provider_id} FOR UPDATE"
            )
            .select_one_as::<MaxBookingRow>()
            .await?;
            let Some(locked) = locked else {
                return Ok(None);
            };
            if booking_date == today {
                if let Some(ref st) = slot_start {
                    if api_parse_time_minutes(st)
                        .map(|m| m <= now_mins)
                        .unwrap_or(false)
                    {
                        return Ok(None);
                    }
                }
            }
            let slot_time = slot_label.clone().unwrap_or_default();
            let taken = db::query!(
                tx,
                "SELECT COUNT(*) FROM appointment_bookings WHERE user_id = {provider_id} AND date = {booking_date} AND time = {slot_time} AND status IN (1, 2, 3)"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
            if taken >= api_effective_cap(locked.max_booking) {
                return Ok(None);
            }
        }

        let bs_lock = db::query!(
            tx,
            "SELECT id, CAST(serial_reset AS CHAR) AS serial_reset FROM user_basic_settings WHERE user_id = {provider_id} ORDER BY id DESC LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<ApiSerialLockRow>()
        .await?;
        let next_num = bs_lock
            .as_ref()
            .and_then(|r| r.serial_reset.as_deref())
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(0)
            + 1;
        let serial_number = format!("{next_num:05}");
        if let Some(lock_row) = bs_lock {
            let bs_id = lock_row.id;
            let next_str = next_num.to_string();
            db::query!(
                tx,
                "UPDATE user_basic_settings SET serial_reset = {next_str} WHERE id = {bs_id}"
            )
            .update()
            .await?;
        }

        let mut tracking_code = api_generate_tracking_code();
        for _ in 0..5 {
            let exists = db::query!(
                tx,
                "SELECT COUNT(*) FROM appointment_bookings WHERE tracking_code = {tracking_code}"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
            if exists == 0 {
                break;
            }
            tracking_code = api_generate_tracking_code();
        }
        let notes2 = notes.clone();

        let id = db::query!(
            tx,
            "INSERT INTO appointment_bookings (customer_id, user_id, serial_number, tracking_code, name, phone, email, date, time, category_id, service_name, duration_minutes, amount, total_amount, due_amount, details, notes, currency, payment_method, status, payment_status, created_at, updated_at) VALUES ({customer_id}, {provider_id}, {serial_number}, {tracking_code}, {appointment_name}, {user_phone}, {user_email}, {booking_date}, {slot_label}, {category_id}, {service_name}, {duration_minutes}, 0, {total_amount_str}, {price_decimal}, {notes}, {notes2}, NULL, 'api', 1, 1, NOW(), NOW())"
        )
        .insert_returning_id()
        .await?
        .or_abort(500)?;
        Ok(Some((id, tracking_code)))
    })
    .await?;
    let Some((appointment_id, tracking_code)) = booked else {
        return Ok(json_resp(
            StatusCode::CONFLICT,
            json!({"success": false, "message": "این بازه زمانی قبلاً رزرو شده است"}),
        ));
    };

    let appointment = db::query!(
        "SELECT id, customer_id, user_id, serial_number, name, email, CAST(date AS CHAR) AS date, time, CAST(amount AS CHAR) AS amount, CAST(due_amount AS CHAR) AS due_amount, transaction_id, CAST(transaction_details AS CHAR) AS transaction_details, category_id, CAST(details AS CHAR) AS details, currency, CAST(receipt AS CHAR) AS receipt, payment_method, status, DATE_FORMAT(created_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS created_at, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS updated_at, CAST(total_amount AS CHAR) AS total_amount, payment_status FROM appointment_bookings WHERE id = {appointment_id} LIMIT 1"
    )
    .select_one_as::<AppointmentRow>()
    .await?;
    let mut data = serde_json::to_value(&appointment).unwrap_or(Value::Null);
    if let Value::Object(map) = &mut data {
        map.insert("tracking_code".to_string(), json!(tracking_code));
        map.insert("phone".to_string(), json!(user_phone));
        map.insert("service_name".to_string(), json!(service_name));
        map.insert("duration_minutes".to_string(), json!(duration_minutes));
    }

    Ok(json_resp(
        StatusCode::CREATED,
        json!({
            "success": true,
            "message": "نوبت شما با موفقیت ثبت شد",
            "data": data,
        }),
    ))
}

async fn category_json(id: Option<i64>) -> laravel::Result<Value> {
    let Some(cid) = id else {
        return Ok(Value::Null);
    };
    let row = db::query!(
        "SELECT id, user_id, language_id, name, image, CAST(appointment_price AS CHAR) AS appointment_price, is_featured FROM categories WHERE id = {cid} LIMIT 1"
    )
    .select_one_as::<CategoryRow>()
    .await?;
    Ok(match row {
        Some(c) => serde_json::to_value(c).unwrap_or(Value::Null),
        None => Value::Null,
    })
}

pub async fn my_appointments(
    Query(query): Query<PageQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(auth_user) = auth(&request).await? else {
        return Ok(unauthenticated());
    };
    if !token_has_any_ability(auth_user.abilities.as_deref(), &["appointments:read", "read"]) {
        return Ok(forbidden_ability());
    }
    let auth_id = auth_user.id;
    let customer = db::query!(
        "SELECT id, first_name, last_name, email, password FROM customers WHERE user_id = {auth_id} LIMIT 1"
    )
    .select_one_as::<CustomerRow>()
    .await?;
    let Some(customer) = customer else {
        return Ok(Json(json!({"success": true, "data": []})).into_response());
    };
    let page = query.page.unwrap_or(1).max(1) as i64;
    let per_page: i64 = 20;
    let offset = (page - 1) * per_page;
    let customer_id = customer.id;
    let total = db::query!(
        "SELECT COUNT(*) FROM appointment_bookings WHERE customer_id = {customer_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    let rows = db::query!(
        "SELECT id, customer_id, user_id, serial_number, name, email, CAST(date AS CHAR) AS date, time, CAST(amount AS CHAR) AS amount, CAST(due_amount AS CHAR) AS due_amount, transaction_id, CAST(transaction_details AS CHAR) AS transaction_details, category_id, CAST(details AS CHAR) AS details, currency, CAST(receipt AS CHAR) AS receipt, payment_method, status, DATE_FORMAT(created_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS created_at, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%s.000000Z') AS updated_at, CAST(total_amount AS CHAR) AS total_amount, payment_status FROM appointment_bookings WHERE customer_id = {customer_id} ORDER BY id DESC LIMIT {per_page} OFFSET {offset}"
    )
    .select_as::<AppointmentRow>()
    .await?;
    let mut data = Vec::new();
    for row in rows {
        let provider_id = row.user_id;
        let cat_id = row.category_id;
        let mut value = serde_json::to_value(&row).unwrap_or_else(|_| json!({}));
        let provider = match provider_id {
            Some(pid) => fetch_public_provider(pid).await?,
            None => None,
        };
        let category = category_json(cat_id).await?;
        if let Value::Object(map) = &mut value {
            map.insert(
                "provider".to_string(),
                provider
                    .as_ref()
                    .and_then(|p| serde_json::to_value(p).ok())
                    .unwrap_or(Value::Null),
            );
            map.insert("category".to_string(), category);
        }
        data.push(value);
    }
    let page_json = paginator(&request, data, page, per_page, total);
    Ok(Json(json!({"success": true, "data": page_json})).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_effective_cap_treats_zero_as_one() {
        assert_eq!(api_effective_cap(None), 1);
        assert_eq!(api_effective_cap(Some(0)), 1);
        assert_eq!(api_effective_cap(Some(3)), 3);
    }

    #[test]
    fn api_parse_time_handles_legacy_12h_and_24h() {
        assert_eq!(api_parse_time_minutes("09:00"), Some(540));
        assert_eq!(api_parse_time_minutes("03:30 PM"), Some(930));
        assert_eq!(api_parse_time_minutes("12:00 AM"), Some(0));
    }

    #[test]
    fn api_tracking_code_format_is_valid() {
        let code = api_generate_tracking_code();
        assert!(code.starts_with("PR-"));
        assert_eq!(code.len(), 9);
    }

    #[test]
    fn public_provider_row_omits_sensitive_fields_and_api_key() {
        let provider = PublicProviderRow {
            id: 42,
            first_name: Some("Sara".into()),
            last_name: Some("Ahmadi".into()),
            photo: Some("p.jpg".into()),
            username: Some("sara".into()),
            service_type: Some("doctor".into()),
            specialty: Some("dermatology".into()),
            city: Some("Tehran".into()),
            district: None,
            lat: Some("35.6892".into()),
            lng: Some("51.3890".into()),
            state: Some("Tehran".into()),
            address: None,
            country: Some("Iran".into()),
            zip_code: None,
            featured: 1,
            preview_template: 0,
            template_img: None,
            template_serial_number: 1,
            feature_time: None,
            online_status: 1,
            subdomain_status: 0,
            template_name: None,
        };
        let v = serde_json::to_value(&provider).unwrap();
        let obj = v.as_object().unwrap();
        assert!(!obj.contains_key("verification_link"));
        assert!(!obj.contains_key("login_attempts"));
        assert!(!obj.contains_key("login_attempt_time"));
        assert!(!obj.contains_key("email"));
        assert!(!obj.contains_key("phone"));

        let integ = PublicApiIntegrationRow {
            id: 1,
            user_id: Some(42),
            is_active: 1,
            app_type: Some("doctor".into()),
            settings: None,
            created_at: None,
            updated_at: None,
        };
        let iv = serde_json::to_value(&integ).unwrap();
        assert!(!iv.as_object().unwrap().contains_key("api_key"));
    }

    #[test]
    fn token_abilities_are_enforced() {
        assert!(token_has_any_ability(Some(r#"["*"]"#), &["appointments:write"]));
        assert!(token_has_any_ability(Some(r#"["appointments:read","profile"]"#), &["profile", "read"]));
        assert!(!token_has_any_ability(Some(r#"["read"]"#), &["appointments:write", "write"]));
        assert!(!token_has_any_ability(Some(r#"[]"#), &["profile", "read"]));
        assert!(!token_has_any_ability(None, &["profile"]));
    }
}
