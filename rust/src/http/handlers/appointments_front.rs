//! Public Microsite Appointment Booking (`نوبت‌دهی`) SSR + JSON Slots API:
//! - `GET /{username}/appointment` (`booking_page`)
//! - `GET /{username}/appointment/slots` (`booking_slots`)
//! - `POST /{username}/appointment/book` (`booking_submit`)
//! - `GET /{username}/appointment/receipt/{code}` (`booking_receipt`)
//! - `GET /{username}/appointment/ics/{code}` (`appointment_ics`)
//! - `GET|POST /{username}/appointment/track` (`booking_track`)
//! - `POST /{username}/appointment/cancel` (`booking_cancel`)

use std::collections::{HashMap, HashSet};

use laravel::axum::http::header;
use laravel::db;
use laravel::http::{IntoResponse, Json, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::http::handlers::microsite::is_reserved_slug;
use crate::support::jalali::{
    contains_persian, english_weekday_from_iso, format_jalali_iso, format_jalali_long_fa,
    gregorian_month_days, gregorian_to_jalali, jalali_month_name, normalize_digits,
    normalize_iran_mobile, parse_iso_date, persian_weekday, to_persian_digits,
};
use crate::support::ssr::esc;
use crate::support::{helpers, mail, permissions};

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ProviderUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    city: Option<String>,
    address: Option<String>,
    photo: Option<String>,
    specialty: Option<String>,
    service_type: Option<String>,
    status: i64,
    online_status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ProviderBsRow {
    id: i64,
    base_color: Option<String>,
    website_title: Option<String>,
    base_currency_symbol: Option<String>,
    base_currency_symbol_position: Option<String>,
    appointment_category: Option<i64>,
    appointment_price: Option<f64>,
    guest_checkout: Option<i64>,
    serial_reset: Option<String>,
    appointment_enabled: i64,
    clinic_address: Option<String>,
    appointment_notes: Option<String>,
    booking_window_days: i64,
    default_slot_duration: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ServiceCategoryRow {
    id: i64,
    name: Option<String>,
    appointment_price: Option<f64>,
    duration_minutes: i64,
    description: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SlotRow {
    id: i64,
    user_id: Option<i64>,
    day: Option<String>,
    start: Option<String>,
    end: Option<String>,
    max_booking: Option<i64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct DayWeekendRow {
    day: Option<String>,
    weekend: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct HolidayDateRow {
    date: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct BookingCountRow {
    time: Option<String>,
    cnt: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TehranNowRow {
    today: Option<String>,
    now_mins: Option<i64>,
}

#[derive(Debug, db::FromRow)]
struct SerialLockRow {
    id: i64,
    serial_reset: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct ReceiptRow {
    id: i64,
    user_id: Option<i64>,
    serial_number: Option<String>,
    tracking_code: Option<String>,
    name: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    date: Option<String>,
    time: Option<String>,
    service_name: Option<String>,
    duration_minutes: i64,
    total_amount: Option<String>,
    due_amount: Option<String>,
    currency: Option<String>,
    notes: Option<String>,
    cancel_reason: Option<String>,
    status: Option<i64>,
    payment_status: i64,
    created_at: Option<String>,
}

#[laravel::query]
#[derive(Default)]
pub struct FrontSlotsQuery {
    pub date: Option<String>,
}

#[laravel::query]
#[derive(Default)]
pub struct ReceiptQuery {
    pub phone: Option<String>,
}

#[laravel::query]
#[derive(Default)]
pub struct TrackQuery {
    pub code: Option<String>,
    pub phone: Option<String>,
}

#[laravel::query]
#[derive(Default)]
pub struct BookingPageQuery {
    pub date: Option<String>,
}

/// Legacy slots may have `max_booking = 0` or `NULL`; treat `<= 0` as capacity `1`.
pub fn effective_capacity(max_booking: Option<i64>) -> i64 {
    max_booking.filter(|&n| n > 0).unwrap_or(1)
}

/// Parse `"09:00"`, `"14:30"`, `"03:30 PM"`, `"12:00 AM"` into minutes since midnight (`0..1440`).
pub fn parse_time_to_minutes(raw: &str) -> Option<u32> {
    let norm = normalize_digits(raw).trim().to_uppercase();
    if norm.is_empty() {
        return None;
    }
    let is_pm = norm.ends_with("PM");
    let is_am = norm.ends_with("AM");
    let time_part = norm
        .trim_end_matches("PM")
        .trim_end_matches("AM")
        .trim();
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

/// Add `offset_days` (>= 0) to an ISO `"YYYY-MM-DD"` date.
pub fn add_days_iso(iso_date: &str, offset_days: u32) -> Option<String> {
    let (mut y, mut m, mut d) = parse_iso_date(iso_date)?;
    let mut rem = offset_days;
    while rem > 0 {
        let md = gregorian_month_days(y, m);
        let left_in_month = md.saturating_sub(d);
        if rem <= left_in_month {
            d += rem;
            rem = 0;
        } else {
            rem -= left_in_month + 1;
            d = 1;
            m += 1;
            if m > 12 {
                m = 1;
                y += 1;
            }
        }
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

fn generate_tracking_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let seed = laravel::str::random(12);
    let mut out = String::from("PR-");
    for b in seed.bytes().take(6) {
        let idx = (b as usize) % ALPHABET.len();
        out.push(ALPHABET[idx] as char);
    }
    out
}

pub fn mask_phone(raw: &str) -> String {
    let clean = normalize_digits(raw).trim().to_string();
    let chars: Vec<char> = clean.chars().collect();
    if chars.len() <= 6 {
        return "****".to_string();
    }
    let head: String = chars.iter().take(4).collect();
    let tail: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{head}***{tail}")
}

pub fn mask_email(raw: &str) -> String {
    let trimmed = raw.trim();
    let Some((local, domain)) = trimmed.split_once('@') else {
        return "***".to_string();
    };
    let first = local.chars().next().unwrap_or('*');
    format!("{first}***@{domain}")
}

fn color_css(raw: Option<&str>) -> String {
    helpers::normalize_hex_color(raw.unwrap_or(""), "#0f766e")
}

/// Escape RFC 5545 TEXT values and neutralize CR/LF property injection.
pub fn ics_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_cr = false;
    for ch in raw.chars() {
        match ch {
            '\r' => {
                out.push_str("\\n");
                prev_cr = true;
            }
            '\n' => {
                if !prev_cr {
                    out.push_str("\\n");
                }
                prev_cr = false;
            }
            '\\' => {
                out.push_str("\\\\");
                prev_cr = false;
            }
            ';' => {
                out.push_str("\\;");
                prev_cr = false;
            }
            ',' => {
                out.push_str("\\,");
                prev_cr = false;
            }
            c if c.is_ascii_control() => {
                prev_cr = false;
            }
            c => {
                out.push(c);
                prev_cr = false;
            }
        }
    }
    out
}

pub fn safe_ics_filename(code: &str) -> String {
    let clean: String = code
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(40)
        .collect();
    if clean.is_empty() {
        "appointment".to_string()
    } else {
        clean
    }
}

fn prev_day_iso(iso_date: &str) -> Option<String> {
    let (mut y, mut m, mut d) = parse_iso_date(iso_date)?;
    if d > 1 {
        d -= 1;
    } else if m > 1 {
        m -= 1;
        d = gregorian_month_days(y, m);
    } else {
        y -= 1;
        m = 12;
        d = 31;
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

fn format_utc_ics_stamp(iso_date: &str, total_mins: i64) -> Option<String> {
    let mut date = iso_date.to_string();
    let mut mins = total_mins;
    while mins < 0 {
        date = prev_day_iso(&date)?;
        mins += 1440;
    }
    while mins >= 1440 {
        date = add_days_iso(&date, 1)?;
        mins -= 1440;
    }
    let (y, m, d) = parse_iso_date(&date)?;
    let hh = mins / 60;
    let mm = mins % 60;
    Some(format!("{y:04}{m:02}{d:02}T{hh:02}{mm:02}00Z"))
}

/// Convert a Tehran (`+03:30`) date & time slot (`"09:00 - 09:30"`) + duration to UTC RFC 5545 `(DTSTART, DTEND)`.
pub fn tehran_slot_to_utc_ics(iso_date: &str, time_str: &str, duration_mins: i64) -> Option<(String, String)> {
    let start_part = time_str.split('-').next().unwrap_or(time_str).trim();
    let start_local_mins = parse_time_to_minutes(start_part)? as i64;
    let dur = duration_mins.clamp(5, 480);
    let start_utc_mins = start_local_mins - 210;
    let end_utc_mins = start_utc_mins + dur;
    let dt_start = format_utc_ics_stamp(iso_date, start_utc_mins)?;
    let dt_end = format_utc_ics_stamp(iso_date, end_utc_mins)?;
    Some((dt_start, dt_end))
}

pub fn build_ics_payload(
    tracking_code: &str,
    iso_date: &str,
    time_str: &str,
    duration_mins: i64,
    summary: &str,
    description: &str,
    location: &str,
    cancelled: bool,
) -> Option<String> {
    let (dtstart, dtend) = tehran_slot_to_utc_ics(iso_date, time_str, duration_mins)?;
    let uid = format!("{}@proresume", safe_ics_filename(tracking_code));
    let status = if cancelled { "CANCELLED" } else { "CONFIRMED" };
    let lines = [
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//ProResume//Appointment//EN".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "METHOD:PUBLISH".to_string(),
        "BEGIN:VEVENT".to_string(),
        format!("UID:{uid}"),
        format!("DTSTAMP:{dtstart}"),
        format!("DTSTART:{dtstart}"),
        format!("DTEND:{dtend}"),
        format!("SUMMARY:{}", ics_escape(summary)),
        format!("DESCRIPTION:{}", ics_escape(description)),
        format!("LOCATION:{}", ics_escape(location)),
        format!("STATUS:{status}"),
        "END:VEVENT".to_string(),
        "END:VCALENDAR".to_string(),
    ];
    Some(format!("{}\r\n", lines.join("\r\n")))
}

fn format_price(amount: f64, symbol: &str, pos: &str, rtl: bool) -> String {
    if amount <= 0.0 {
        return if rtl { "رایگان / تماس بگیرید".to_string() } else { "Free / Contact".to_string() };
    }
    let whole = amount.round() as i64;
    let num_str = if (amount - whole as f64).abs() < 0.005 {
        format_with_commas(whole)
    } else {
        format!("{amount:.2}")
    };
    let display_num = if rtl { to_persian_digits(&num_str) } else { num_str };
    let sym = symbol.trim();
    if sym.is_empty() {
        display_num
    } else if pos.eq_ignore_ascii_case("right") || rtl {
        format!("{display_num} {sym}")
    } else {
        format!("{sym}{display_num}")
    }
}

fn format_with_commas(n: i64) -> String {
    let neg = n < 0;
    let s = n.abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        out.push('-');
    }
    out.chars().rev().collect()
}

fn status_label(status: i64, rtl: bool) -> (&'static str, &'static str) {
    match status {
        1 => (if rtl { "در انتظار تایید" } else { "Pending" }, "badge-warn"),
        2 => (if rtl { "تایید شده" } else { "Approved" }, "badge-ok"),
        3 => (if rtl { "تکمیل شده" } else { "Completed" }, "badge-info"),
        _ => (if rtl { "لغو شده" } else { "Cancelled" }, "badge-err"),
    }
}

async fn load_provider(username: &str) -> laravel::Result<Option<(ProviderUserRow, ProviderBsRow)>> {
    if is_reserved_slug(username) {
        return Ok(None);
    }
    let user = db::query!(
        "SELECT id, first_name, last_name, username, email, phone, city, address, photo, specialty, service_type, status, online_status \
         FROM users WHERE username = {username} AND status = 1 AND online_status = 1 LIMIT 1"
    )
    .select_one_as::<ProviderUserRow>()
    .await?;
    let Some(u) = user else {
        return Ok(None);
    };
    let uid = u.id;
    if permissions::require_user_feature(uid, "Appointment").await.is_err() {
        return Ok(None);
    }
    let bs = db::query!(
        "SELECT id, base_color, website_title, base_currency_symbol, base_currency_symbol_position, \
                appointment_category, CAST(appointment_price AS DOUBLE) AS appointment_price, \
                guest_checkout, CAST(serial_reset AS CHAR) AS serial_reset, \
                COALESCE(appointment_enabled, 1) AS appointment_enabled, \
                clinic_address, CAST(appointment_notes AS CHAR) AS appointment_notes, \
                COALESCE(booking_window_days, 30) AS booking_window_days, \
                COALESCE(default_slot_duration, 30) AS default_slot_duration \
         FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .select_one_as::<ProviderBsRow>()
    .await?;
    let bs = bs.unwrap_or(ProviderBsRow {
        id: 0,
        base_color: Some("0f766e".to_string()),
        website_title: None,
        base_currency_symbol: Some("$".to_string()),
        base_currency_symbol_position: Some("left".to_string()),
        appointment_category: Some(0),
        appointment_price: Some(0.0),
        guest_checkout: Some(1),
        serial_reset: Some("0".to_string()),
        appointment_enabled: 1,
        clinic_address: None,
        appointment_notes: None,
        booking_window_days: 30,
        default_slot_duration: 30,
    });
    if bs.appointment_enabled == 0 {
        return Ok(None);
    }
    Ok(Some((u, bs)))
}

async fn tehran_now() -> laravel::Result<(String, u32)> {
    // UTC + 210 minutes = Asia/Tehran (+03:30) without relying on MySQL timezone tables.
    let row = db::query!(
        "SELECT DATE_FORMAT(DATE_ADD(UTC_TIMESTAMP(), INTERVAL 210 MINUTE), '%Y-%m-%d') AS today, \
                (HOUR(DATE_ADD(UTC_TIMESTAMP(), INTERVAL 210 MINUTE)) * 60 + MINUTE(DATE_ADD(UTC_TIMESTAMP(), INTERVAL 210 MINUTE))) AS now_mins"
    )
    .select_one_as::<TehranNowRow>()
    .await?;
    let today = row
        .as_ref()
        .and_then(|r| r.today.clone())
        .unwrap_or_else(|| "2026-12-22".to_string());
    let now_mins = row
        .and_then(|r| r.now_mins)
        .unwrap_or(0)
        .clamp(0, 1439) as u32;
    Ok((today, now_mins))
}

async fn detect_rtl(session: &Session, u: &ProviderUserRow, bs: &ProviderBsRow, cats: &[ServiceCategoryRow]) -> bool {
    if let Some(code) = session.get::<String>("lang") {
        let low = code.trim().to_lowercase();
        if matches!(low.as_str(), "fa" | "ar" | "he" | "ur") {
            return true;
        }
        if low == "en" {
            // Still switch to RTL if the provider's own profile/services are written in Persian.
            let sample_fa = contains_persian(u.first_name.as_deref().unwrap_or(""))
                || contains_persian(u.last_name.as_deref().unwrap_or(""))
                || contains_persian(bs.website_title.as_deref().unwrap_or(""))
                || contains_persian(bs.clinic_address.as_deref().unwrap_or(""))
                || contains_persian(bs.appointment_notes.as_deref().unwrap_or(""))
                || cats.iter().any(|c| contains_persian(c.name.as_deref().unwrap_or("")));
            return sample_fa;
        }
    }
    let sample_fa = contains_persian(u.first_name.as_deref().unwrap_or(""))
        || contains_persian(u.last_name.as_deref().unwrap_or(""))
        || contains_persian(bs.website_title.as_deref().unwrap_or(""))
        || contains_persian(bs.clinic_address.as_deref().unwrap_or(""))
        || contains_persian(bs.appointment_notes.as_deref().unwrap_or(""))
        || cats.iter().any(|c| contains_persian(c.name.as_deref().unwrap_or("")));
    if sample_fa {
        return true;
    }
    let uid = u.id;
    let user_rtl = db::query!("SELECT rtl FROM user_languages WHERE user_id = {uid} AND is_default = 1 LIMIT 1")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    if user_rtl == 1 {
        return true;
    }
    db::query!("SELECT rtl FROM languages WHERE is_default = 1 LIMIT 1")
        .scalar::<i64>()
        .await
        .ok()
        .flatten()
        .unwrap_or(0) == 1
}

fn push_receipt_proof(session: &Session, code: &str) {
    let existing = session.get::<String>("receipt_codes").unwrap_or_default();
    let mut codes: Vec<String> = existing
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != code)
        .collect();
    codes.insert(0, code.to_string());
    codes.truncate(20);
    session.put("receipt_codes", codes.join(","));
}

fn has_receipt_proof(session: &Session, code: &str) -> bool {
    let existing = session.get::<String>("receipt_codes").unwrap_or_default();
    existing.split(',').any(|s| s.trim().eq_ignore_ascii_case(code))
}

fn booking_shell(title: &str, accent: &str, rtl: bool, body: &str) -> Response {
    let dir = if rtl { "rtl" } else { "ltr" };
    let lang = if rtl { "fa" } else { "en" };
    let font_family = if rtl {
        "'Vazirmatn',system-ui,-apple-system,sans-serif"
    } else {
        "'Plus Jakarta Sans','Vazirmatn',system-ui,-apple-system,sans-serif"
    };
    let html = format!(
        r#"<!doctype html>
<html lang="{lang}" dir="{dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;500;600;700;800&family=Vazirmatn:wght@400;500;600;700;800&display=swap" rel="stylesheet">
<style>
:root{{--accent:{accent};--bg:#f5f7fa;--card:#ffffff;--ink:#0f172a;--muted:#64748b;--border:#e2e8f0;--soft:#f8fafc}}
*{{box-sizing:border-box}}
body{{margin:0;font-family:{font_family};background:radial-gradient(circle at top right,rgba(15,118,110,.07),transparent 42%),var(--bg);color:var(--ink);line-height:1.65;-webkit-font-smoothing:antialiased}}
[dir="rtl"] body,[dir="rtl"] input,[dir="rtl"] select,[dir="rtl"] textarea,[dir="rtl"] button{{letter-spacing:0}}
.topbar{{position:sticky;top:0;z-index:30;background:rgba(255,255,255,.82);backdrop-filter:blur(18px) saturate(180%);-webkit-backdrop-filter:blur(18px) saturate(180%);border-bottom:1px solid rgba(226,232,240,.85)}}
.topbar-in{{max-width:980px;margin:0 auto;padding:12px 18px;display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap}}
.wrap{{max-width:980px;margin:0 auto;padding:22px 18px 56px}}
.card{{background:var(--card);border:1px solid var(--border);border-radius:18px;padding:20px;box-shadow:0 6px 24px rgba(15,23,42,.04);margin-bottom:18px}}
.hero-card{{display:flex;gap:18px;align-items:center;flex-wrap:wrap}}
.avatar{{width:76px;height:76px;border-radius:20px;object-fit:cover;background:linear-gradient(135deg,var(--accent),#1e293b);color:#fff;display:flex;align-items:center;justify-content:center;font-size:26px;font-weight:800;flex-shrink:0;box-shadow:0 8px 20px rgba(15,23,42,.12)}}
.meta-pills{{display:flex;flex-wrap:wrap;gap:8px;margin-top:10px}}
.pill{{display:inline-flex;align-items:center;gap:6px;padding:5px 11px;border-radius:999px;background:var(--soft);border:1px solid var(--border);font-size:12.5px;color:#334155;font-weight:500}}
.sec-title{{margin:0 0 12px;font-size:16px;font-weight:700;display:flex;align-items:center;justify-content:space-between;gap:8px}}
.date-strip{{display:flex;gap:10px;overflow-x:auto;padding:4px 2px 10px;scroll-snap-type:x proximity;-webkit-overflow-scrolling:touch}}
.date-card{{min-width:98px;flex:0 0 auto;scroll-snap-align:start;background:#fff;border:1.5px solid var(--border);border-radius:14px;padding:10px 12px;text-align:center;cursor:pointer;font:inherit;color:var(--ink);transition:transform 100ms ease-out,border-color 140ms ease,background 140ms ease;min-height:44px}}
.date-card:hover:not(:disabled){{border-color:var(--accent);background:var(--soft)}}
.date-card:active:not(:disabled){{transform:scale(0.97)}}
.date-card.active{{border-color:var(--accent);background:color-mix(in srgb,var(--accent) 10%,#fff);box-shadow:0 0 0 3px color-mix(in srgb,var(--accent) 18%,transparent)}}
.date-card.closed{{opacity:.58;background:#f8fafc}}
.date-wd{{font-size:12px;color:var(--muted);font-weight:600}}
.date-jd{{font-size:14.5px;font-weight:800;margin:2px 0}}
.date-st{{font-size:11px;font-weight:600}}
.slot-grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(160px,1fr));gap:10px}}
.slot-btn{{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:4px;min-height:58px;padding:10px 12px;border-radius:14px;border:1.5px solid var(--border);background:#fff;color:var(--ink);font:inherit;cursor:pointer;transition:transform 100ms ease-out,border-color 140ms ease,background 140ms ease}}
.slot-btn:hover:not(:disabled){{border-color:var(--accent);background:var(--soft)}}
.slot-btn:active:not(:disabled){{transform:scale(0.97)}}
.slot-btn.active{{border-color:var(--accent);background:var(--accent);color:#fff;box-shadow:0 6px 16px color-mix(in srgb,var(--accent) 30%,transparent)}}
.slot-btn.active .slot-cap{{color:rgba(255,255,255,.92)}}
.slot-btn:disabled{{opacity:.46;cursor:not-allowed;background:#f1f5f9}}
.slot-time{{font-size:14px;font-weight:700;direction:ltr}}
.slot-cap{{font-size:11.5px;color:var(--muted);font-weight:500}}
.srv-grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:10px}}
.srv-card{{border:1.5px solid var(--border);border-radius:14px;padding:12px 14px;cursor:pointer;transition:border-color 140ms ease,transform 100ms ease-out;display:flex;flex-direction:column;gap:4px;background:#fff}}
.srv-card:active{{transform:scale(0.98)}}
.srv-card.active{{border-color:var(--accent);background:color-mix(in srgb,var(--accent) 8%,#fff)}}
.form-grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:14px}}
.field{{display:flex;flex-direction:column;gap:6px;margin-bottom:12px}}
.field label{{font-size:13px;font-weight:600;color:#1e293b}}
.field input,.field textarea,.field select{{width:100%;min-height:44px;padding:10px 12px;border:1px solid #cbd5e1;border-radius:11px;font:inherit;background:#fff;transition:border-color 120ms ease,box-shadow 120ms ease}}
.field input:focus,.field textarea:focus,.field select:focus{{outline:none;border-color:var(--accent);box-shadow:0 0 0 3px color-mix(in srgb,var(--accent) 18%,transparent)}}
.btn{{display:inline-flex;align-items:center;justify-content:center;gap:8px;min-height:44px;padding:10px 20px;border-radius:12px;border:0;background:var(--accent);color:#fff;font:inherit;font-size:14.5px;font-weight:700;cursor:pointer;text-decoration:none;transition:transform 100ms ease-out,opacity 120ms ease}}
.btn:hover{{opacity:.94}}
.btn:active{{transform:scale(0.97)}}
.btn-outline{{background:#fff;color:var(--ink);border:1px solid var(--border)}}
.btn-outline:hover{{background:var(--soft)}}
.btn-danger{{background:#dc2626;color:#fff}}
.badge{{display:inline-flex;align-items:center;padding:4px 11px;border-radius:999px;font-size:12px;font-weight:700}}
.badge-ok{{background:#dcfce7;color:#166534}}
.badge-warn{{background:#fef3c7;color:#92400e}}
.badge-info{{background:#e0f2fe;color:#075985}}
.badge-err{{background:#fee2e2;color:#991b1b}}
.alert{{padding:12px 16px;border-radius:12px;margin-bottom:16px;font-size:14px;font-weight:500}}
.alert-ok{{background:#dcfce7;color:#166534;border:1px solid #86efac}}
.alert-err{{background:#fee2e2;color:#991b1b;border:1px solid #fca5a5}}
.note-box{{background:var(--soft);border-inline-start:4px solid var(--accent);padding:12px 14px;border-radius:10px;font-size:13.5px;color:#334155;margin-top:12px}}
.kv{{display:grid;grid-template-columns:repeat(auto-fit,minmax(190px,1fr));gap:12px}}
.kv-item{{background:var(--soft);border:1px solid var(--border);border-radius:12px;padding:11px 14px}}
.kv-k{{font-size:12px;color:var(--muted);margin-bottom:2px}}
.kv-v{{font-size:14.5px;font-weight:700;word-break:break-word}}
.timeline{{display:flex;gap:8px;flex-wrap:wrap;margin:14px 0}}
.step{{flex:1;min-width:110px;padding:10px 12px;border-radius:12px;border:1px solid var(--border);background:#fff;text-align:center;font-size:12.5px;font-weight:600;color:var(--muted)}}
.step.done{{border-color:var(--accent);background:color-mix(in srgb,var(--accent) 10%,#fff);color:var(--accent)}}
.step.cancelled{{border-color:#dc2626;background:#fef2f2;color:#991b1b}}
@media print{{.topbar,.no-print{{display:none!important}}body{{background:#fff}}.card{{box-shadow:none;border-color:#cbd5e1}}}}
@media(prefers-reduced-motion:reduce){{.date-card,.slot-btn,.srv-card,.btn,.field input,.field textarea,.field select{{transition:none!important;transform:none!important}}}}
</style>
</head>
<body>
{body}
</body>
</html>"#,
        lang = lang,
        dir = dir,
        title = esc(title),
        accent = accent,
        font_family = font_family,
        body = body,
    );
    ([(laravel::axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
}

/// `GET /{username}/appointment` — Public microsite booking page.
pub async fn booking_page(
    session: Session,
    Params(username): Params<String>,
    Query(query): Query<BookingPageQuery>,
) -> laravel::Result<Response> {
    let Some((u, bs)) = load_provider(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let cats = db::query!(
        "SELECT id, name, CAST(appointment_price AS DOUBLE) AS appointment_price, \
                COALESCE(duration_minutes, 30) AS duration_minutes, CAST(description AS CHAR) AS description \
         FROM categories WHERE user_id = {uid} ORDER BY id ASC"
    )
    .select_as::<ServiceCategoryRow>()
    .await?;

    let rtl = detect_rtl(&session, &u, &bs, &cats).await;
    let accent = color_css(bs.base_color.as_deref());
    let csrf = session.token();
    let (today, _) = tehran_now().await?;
    let window_days = bs.booking_window_days.clamp(1, 90) as u32;
    let max_date = add_days_iso(&today, window_days).unwrap_or_else(|| today.clone());

    let selected_date = query
        .date
        .as_deref()
        .map(|s| normalize_digits(s).trim().to_string())
        .filter(|d| parse_iso_date(d).is_some() && d.as_str() >= today.as_str() && d.as_str() <= max_date.as_str())
        .unwrap_or_else(|| today.clone());

    let days_rows = db::query!("SELECT day, weekend FROM user_days WHERE user_id = {uid}")
        .select_as::<DayWeekendRow>()
        .await?;
    let mut weekend_map: HashMap<String, i64> = HashMap::new();
    for d in days_rows {
        if let Some(name) = d.day {
            weekend_map.insert(name.trim().to_lowercase(), d.weekend);
        }
    }

    let holiday_rows = db::query!("SELECT CAST(date AS CHAR) AS date FROM user_holidays WHERE user_id = {uid}")
        .select_as::<HolidayDateRow>()
        .await?;
    let holidays: HashSet<String> = holiday_rows
        .into_iter()
        .filter_map(|h| h.date.map(|d| d.trim().to_string()))
        .collect();

    let slot_rows = db::query!("SELECT id, user_id, day, start, end, max_booking FROM user_time_slots WHERE user_id = {uid}")
        .select_as::<SlotRow>()
        .await?;
    let mut active_weekdays: HashSet<String> = HashSet::new();
    for s in &slot_rows {
        if let Some(d) = &s.day {
            active_weekdays.insert(d.trim().to_lowercase());
        }
    }

    let strip_days = window_days.min(14);
    let mut strip_html = String::new();
    for offset in 0..strip_days {
        let Some(iso) = add_days_iso(&today, offset) else {
            continue;
        };
        let en_wd = english_weekday_from_iso(&iso).unwrap_or("");
        let en_low = en_wd.to_lowercase();
        let is_hol = holidays.contains(&iso);
        let is_wknd = weekend_map.get(&en_low).copied() == Some(1);
        let has_slots = active_weekdays.contains(&en_low);
        let is_open = !is_hol && !is_wknd && has_slots;

        let (gy, gm, gd) = parse_iso_date(&iso).unwrap_or((2026, 12, 22));
        let (_, jm, jd) = gregorian_to_jalali(gy, gm, gd).unwrap_or((1405, 10, 1));
        let jd_label = if rtl {
            to_persian_digits(&format!("{jd} {}", jalali_month_name(jm)))
        } else {
            format!("{jd} {} ({})", jalali_month_name(jm), &iso[5..])
        };
        let wd_label = if rtl { persian_weekday(en_wd) } else { &en_wd[..3.min(en_wd.len())] };
        let st_label = if is_hol {
            if rtl { "تعطیل رسمی" } else { "Holiday" }
        } else if is_wknd {
            if rtl { "تعطیل هفتگی" } else { "Closed" }
        } else if !has_slots {
            if rtl { "بدون نوبت" } else { "No slots" }
        } else if offset == 0 {
            if rtl { "امروز • باز" } else { "Today • Open" }
        } else if rtl {
            "باز"
        } else {
            "Open"
        };
        let st_color = if is_open { "#15803d" } else { "#94a3b8" };
        let active_cls = if iso == selected_date { " active" } else { "" };
        let closed_cls = if !is_open { " closed" } else { "" };
        strip_html.push_str(&format!(
            "<button type=\"button\" class=\"date-card{active_cls}{closed_cls}\" data-date=\"{iso}\" onclick=\"selectDate('{iso}')\">\
             <div class=\"date-wd\">{wd}</div>\
             <div class=\"date-jd\">{jd}</div>\
             <div class=\"date-st\" style=\"color:{st_color}\">{st}</div>\
             </button>",
            active_cls = active_cls,
            closed_cls = closed_cls,
            iso = esc(&iso),
            wd = esc(wd_label),
            jd = esc(&jd_label),
            st_color = st_color,
            st = esc(st_label),
        ));
    }

    let full_name = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    )
    .trim()
    .to_string();
    let display_name = bs
        .website_title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&full_name);
    let initials: String = display_name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect();
    let avatar_html = match u.photo.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(ph) => format!(
            "<img class=\"avatar\" src=\"/assets/front/img/user/{}\" alt=\"{}\">",
            esc(ph),
            esc(display_name)
        ),
        None => format!(
            "<div class=\"avatar\">{}</div>",
            esc(if initials.is_empty() { "PR" } else { &initials })
        ),
    };

    let currency_sym = bs.base_currency_symbol.as_deref().unwrap_or("$");
    let currency_pos = bs.base_currency_symbol_position.as_deref().unwrap_or("left");
    let base_price = bs.appointment_price.unwrap_or(0.0);
    let default_dur = bs.default_slot_duration.max(5);
    let base_price_str = format_price(base_price, currency_sym, currency_pos, rtl);

    let addr = bs
        .clinic_address
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| u.address.as_deref().filter(|s| !s.trim().is_empty()))
        .or_else(|| u.city.as_deref().filter(|s| !s.trim().is_empty()))
        .unwrap_or("");
    let specialty = u
        .specialty
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| u.service_type.as_deref().filter(|s| !s.trim().is_empty()))
        .unwrap_or("");

    let mut pills = String::new();
    if !specialty.is_empty() {
        pills.push_str(&format!("<span class=\"pill\">{}</span>", esc(specialty)));
    }
    if !addr.is_empty() {
        pills.push_str(&format!(
            "<span class=\"pill\">{} {}</span>",
            if rtl { "آدرس:" } else { "Address:" },
            esc(addr)
        ));
    }
    pills.push_str(&format!(
        "<span class=\"pill\" id=\"fee-pill\">{} <strong id=\"fee-val\">{}</strong></span>",
        if rtl { "تعرفه:" } else { "Fee:" },
        esc(&base_price_str)
    ));

    let notes_html = match bs.appointment_notes.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(n) => format!("<div class=\"note-box\">{}</div>", esc(n)),
        None => String::new(),
    };

    let mut service_sec = String::new();
    if !cats.is_empty() || bs.appointment_category.unwrap_or(0) == 1 {
        let mut srv_cards = String::new();
        for (idx, c) in cats.iter().enumerate() {
            let cname = c.name.as_deref().unwrap_or("Service");
            let cprice = c.appointment_price.unwrap_or(base_price);
            let cdur = if c.duration_minutes > 0 { c.duration_minutes } else { default_dur };
            let price_txt = format_price(cprice, currency_sym, currency_pos, rtl);
            let dur_txt = if rtl {
                format!("{} دقیقه", to_persian_digits(&cdur.to_string()))
            } else {
                format!("{cdur} min")
            };
            let active_cls = if idx == 0 { " active" } else { "" };
            let checked = if idx == 0 { " checked" } else { "" };
            let desc = c.description.as_deref().unwrap_or("");
            srv_cards.push_str(&format!(
                "<label class=\"srv-card{active_cls}\" data-price=\"{price_fmt}\" data-dur=\"{dur_txt}\" onclick=\"pickService(this)\">\
                 <div style=\"display:flex;align-items:center;justify-content:space-between;gap:8px\">\
                   <span style=\"font-weight:700;font-size:14px\"><input type=\"radio\" name=\"category_id\" value=\"{cid}\"{checked} style=\"margin-inline-end:6px\">{cname}</span>\
                   <span class=\"badge badge-info\">{dur_txt}</span>\
                 </div>\
                 <div style=\"font-size:13px;font-weight:700;color:var(--accent)\">{price_fmt}</div>\
                 {desc_html}\
                 </label>",
                active_cls = active_cls,
                price_fmt = esc(&price_txt),
                dur_txt = esc(&dur_txt),
                cid = c.id,
                checked = checked,
                cname = esc(cname),
                desc_html = if desc.is_empty() { String::new() } else { format!("<small style=\"color:var(--muted)\">{}</small>", esc(desc)) },
            ));
        }
        if !srv_cards.is_empty() {
            service_sec = format!(
                "<div class=\"card\"><h2 class=\"sec-title\"><span>{}</span></h2><div class=\"srv-grid\">{}</div></div>",
                if rtl { "۱. انتخاب خدمت" } else { "1. Select Service" },
                srv_cards
            );
        }
    }

    let flash_ok = session.get::<String>("success").unwrap_or_default();
    let flash_err = session.get::<String>("error").unwrap_or_default();
    let mut alert_html = String::new();
    if !flash_ok.is_empty() {
        alert_html.push_str(&format!("<div class=\"alert alert-ok\">{}</div>", esc(&flash_ok)));
    }
    if !flash_err.is_empty() {
        alert_html.push_str(&format!("<div class=\"alert alert-err\">{}</div>", esc(&flash_err)));
    }

    let email_required = if bs.guest_checkout.unwrap_or(1) == 1 { "" } else { " required" };
    let email_label = if bs.guest_checkout.unwrap_or(1) == 1 {
        if rtl { "ایمیل (اختیاری)" } else { "Email (optional)" }
    } else if rtl {
        "ایمیل *"
    } else {
        "Email *"
    };

    let uname_esc = esc(&username);
    let body = format!(
        r##"<header class="topbar">
  <div class="topbar-in">
    <a class="btn btn-outline" href="/{uname_esc}" style="min-height:38px;padding:6px 14px;font-size:13px">{back_lbl}</a>
    <strong style="font-size:15px">{page_title}</strong>
    <a class="btn btn-outline" href="/{uname_esc}/appointment/track" style="min-height:38px;padding:6px 14px;font-size:13px">{track_lbl}</a>
  </div>
</header>
<main class="wrap">
  {alert_html}
  <section class="card">
    <div class="hero-card">
      {avatar_html}
      <div style="flex:1;min-width:220px">
        <h1 style="margin:0;font-size:22px;font-weight:800">{display_name}</h1>
        <div class="meta-pills">{pills}</div>
      </div>
    </div>
    {notes_html}
  </section>

  <form method="post" action="/{uname_esc}/appointment/book" id="booking-form">
    <input type="hidden" name="_token" value="{csrf}">
    <input type="hidden" name="date" id="selected-date" value="{selected_date}">
    <input type="hidden" name="slot_id" id="selected-slot-id" value="">

    {service_sec}

    <section class="card">
      <div class="sec-title">
        <span>{date_heading}</span>
        <input type="date" id="date-fallback" value="{selected_date}" min="{today}" max="{max_date}"
               style="padding:7px 10px;border:1px solid var(--border);border-radius:10px;font:inherit;font-size:13px"
               onchange="selectDate(this.value)">
      </div>
      <div class="date-strip" id="date-strip">{strip_html}</div>
      <div id="jalali-banner" style="margin-top:8px;font-size:13.5px;font-weight:600;color:var(--accent)"></div>
    </section>

    <section class="card">
      <div class="sec-title">
        <span>{slot_heading}</span>
        <span id="slot-summary" style="font-size:12.5px;color:var(--muted);font-weight:500"></span>
      </div>
      <div id="slots-box" class="slot-grid"></div>
    </section>

    <section class="card">
      <h2 class="sec-title"><span>{cust_heading}</span></h2>
      <div class="form-grid">
        <div class="field">
          <label for="f-name">{name_lbl}</label>
          <input id="f-name" name="name" required placeholder="{name_ph}">
        </div>
        <div class="field">
          <label for="f-phone">{phone_lbl}</label>
          <input id="f-phone" name="phone" required inputmode="tel" dir="ltr" placeholder="09123456789">
        </div>
        <div class="field">
          <label for="f-email">{email_label}</label>
          <input id="f-email" type="email" name="email" dir="ltr" placeholder="name@example.com"{email_required}>
        </div>
      </div>
      <div class="field">
        <label for="f-notes">{notes_lbl}</label>
        <textarea id="f-notes" name="notes" rows="2" placeholder="{notes_ph}"></textarea>
      </div>
      <div style="display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:12px;margin-top:6px">
        <div style="font-size:13px;color:var(--muted)" id="chosen-slot-preview">{pick_hint}</div>
        <button class="btn" type="submit" id="submit-btn">{submit_lbl}</button>
      </div>
    </section>
  </form>

  <section class="card" style="display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:12px">
    <div>
      <strong style="font-size:14.5px">{track_bar_title}</strong>
      <div style="font-size:13px;color:var(--muted)">{track_bar_sub}</div>
    </div>
    <a class="btn btn-outline" href="/{uname_esc}/appointment/track">{track_lbl}</a>
  </section>
</main>
<script>
(function(){{
  const isRtl = {is_rtl};
  const baseUrl = "/{uname_esc}/appointment/slots";
  const slotsBox = document.getElementById("slots-box");
  const dateInput = document.getElementById("selected-date");
  const dateFallback = document.getElementById("date-fallback");
  const slotIdInput = document.getElementById("selected-slot-id");
  const banner = document.getElementById("jalali-banner");
  const summary = document.getElementById("slot-summary");
  const chosenPreview = document.getElementById("chosen-slot-preview");
  const feeVal = document.getElementById("fee-val");

  function faDigits(s){{
    if(!isRtl) return String(s);
    const map = ['۰','۱','۲','۳','۴','۵','۶','۷','۸','۹'];
    return String(s).replace(/[0-9]/g, d => map[+d]);
  }}

  window.pickService = function(el){{
    document.querySelectorAll('.srv-card').forEach(c => c.classList.remove('active'));
    el.classList.add('active');
    const p = el.getAttribute('data-price');
    if(p && feeVal) feeVal.textContent = p;
  }};

  window.selectSlot = function(btn, id, label){{
    document.querySelectorAll('.slot-btn').forEach(b => {{
      b.classList.remove('active');
      b.setAttribute('aria-pressed', 'false');
    }});
    btn.classList.add('active');
    btn.setAttribute('aria-pressed', 'true');
    slotIdInput.value = String(id);
    if(chosenPreview){{
      chosenPreview.textContent = (isRtl ? 'بازه انتخاب‌شده: ' : 'Selected slot: ') + label;
    }}
  }};

  window.selectDate = async function(iso){{
    if(!iso) return;
    dateInput.value = iso;
    if(dateFallback && dateFallback.value !== iso) dateFallback.value = iso;
    slotIdInput.value = '';
    if(chosenPreview) chosenPreview.textContent = isRtl ? 'لطفاً یک بازه زمانی را انتخاب کنید.' : 'Please select an available time slot.';
    document.querySelectorAll('.date-card').forEach(c => {{
      c.classList.toggle('active', c.getAttribute('data-date') === iso);
    }});
    slotsBox.innerHTML = '<div style="grid-column:1/-1;color:var(--muted);padding:10px">' + (isRtl ? 'در حال بارگذاری بازه‌ها...' : 'Loading slots...') + '</div>';
    try {{
      const res = await fetch(baseUrl + '?date=' + encodeURIComponent(iso));
      const data = await res.json();
      if(!data.ok){{
        slotsBox.innerHTML = '<div style="grid-column:1/-1;color:#991b1b">' + (data.message || 'Error') + '</div>';
        return;
      }}
      banner.textContent = (data.weekday_fa || data.weekday || '') + ' — ' + faDigits(data.jalali_date || '') + ' (' + iso + ')';
      if(data.is_holiday){{
        summary.textContent = isRtl ? 'تعطیل رسمی' : 'Holiday';
        slotsBox.innerHTML = '<div class="alert alert-err" style="grid-column:1/-1;margin:0">' + (isRtl ? 'این تاریخ توسط ارائه‌دهنده به عنوان تعطیل ثبت شده است.' : 'This date is marked as a holiday.') + '</div>';
        return;
      }}
      if(data.is_weekend){{
        summary.textContent = isRtl ? 'تعطیل هفتگی' : 'Closed';
        slotsBox.innerHTML = '<div class="alert alert-err" style="grid-column:1/-1;margin:0">' + (isRtl ? 'این روز هفته تعطیل است.' : 'Provider is closed on this weekday.') + '</div>';
        return;
      }}
      const slots = Array.isArray(data.slots) ? data.slots : [];
      if(slots.length === 0){{
        summary.textContent = '0';
        slotsBox.innerHTML = '<div style="grid-column:1/-1;color:var(--muted);padding:10px">' + (isRtl ? 'برای این تاریخ بازه زمانی فعالی تعریف نشده است.' : 'No time slots available for this date.') + '</div>';
        return;
      }}
      const openCount = slots.filter(s => s.is_available).length;
      summary.textContent = isRtl ? (faDigits(openCount) + ' بازه باز') : (openCount + ' open');
      slotsBox.innerHTML = '';
      let autoPicked = false;
      slots.forEach(s => {{
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'slot-btn';
        btn.disabled = !s.is_available;
        btn.setAttribute('aria-pressed', 'false');
        const capText = !s.is_available
          ? (s.remaining === 0 ? (isRtl ? 'تکمیل' : 'Full') : (isRtl ? 'گذشته' : 'Unavailable'))
          : (isRtl ? (faDigits(s.remaining) + ' ظرفیت خالی') : (s.remaining + ' spot(s) left'));
        const t = document.createElement('span');
        t.className = 'slot-time';
        t.textContent = s.label;
        const c = document.createElement('span');
        c.className = 'slot-cap';
        c.textContent = capText;
        btn.appendChild(t);
        btn.appendChild(c);
        if(s.is_available){{
          btn.onclick = () => selectSlot(btn, s.id, s.label);
          if(!autoPicked){{
            autoPicked = true;
            selectSlot(btn, s.id, s.label);
          }}
        }}
        slotsBox.appendChild(btn);
      }});
    }} catch(e) {{
      slotsBox.innerHTML = '<div style="grid-column:1/-1;color:#991b1b">' + (isRtl ? 'خطا در دریافت بازه‌ها' : 'Failed to load slots') + '</div>';
    }}
  }};

  document.getElementById('booking-form').addEventListener('submit', function(ev){{
    if(!slotIdInput.value){{
      ev.preventDefault();
      alert(isRtl ? 'لطفاً ابتدا یک بازه زمانی آزاد انتخاب کنید.' : 'Please select an available time slot first.');
    }}
  }});

  const firstSrv = document.querySelector('.srv-card');
  if(firstSrv && feeVal){{
    const p = firstSrv.getAttribute('data-price');
    if(p) feeVal.textContent = p;
  }}
  selectDate(dateInput.value);
}})();
</script>"##,
        back_lbl = if rtl { "← پروفایل" } else { "← Profile" },
        page_title = if rtl { "رزرو نوبت آنلاین" } else { "Online Appointment Booking" },
        track_lbl = if rtl { "پیگیری و لغو نوبت" } else { "Track / Cancel" },
        display_name = esc(display_name),
        csrf = esc(&csrf),
        date_heading = if rtl { "انتخاب تاریخ (تقویم شمسی)" } else { "Select Date" },
        slot_heading = if rtl { "انتخاب ساعت حضور" } else { "Select Time Slot" },
        cust_heading = if rtl { "مشخصات مراجعه‌کننده" } else { "Your Details" },
        name_lbl = if rtl { "نام و نام خانوادگی *" } else { "Full Name *" },
        name_ph = if rtl { "مثلاً سارا محمدی" } else { "e.g. Sara Mohammadi" },
        phone_lbl = if rtl { "شماره موبایل (ایران) *" } else { "Mobile Number *" },
        notes_lbl = if rtl { "توضیحات یا یادداشت (اختیاری)" } else { "Notes (optional)" },
        notes_ph = if rtl { "توضیح کوتاه درباره درخواست شما..." } else { "Any notes for the provider..." },
        pick_hint = if rtl { "لطفاً یک بازه زمانی انتخاب کنید." } else { "Please select an available time slot." },
        submit_lbl = if rtl { "تایید و ثبت نوبت" } else { "Confirm Booking" },
        track_bar_title = if rtl { "قبلاً نوبت گرفته‌اید؟" } else { "Already booked an appointment?" },
        track_bar_sub = if rtl { "با کد پیگیری و شماره موبایل وضعیت نوبت خود را ببینید یا لغو کنید." } else { "Check status or cancel using your tracking code and phone number." },
        is_rtl = if rtl { "true" } else { "false" },
    );

    Ok(booking_shell(
        &format!("{} — {}", display_name, if rtl { "رزرو نوبت" } else { "Book Appointment" }),
        &accent,
        rtl,
        &body,
    ))
}

/// `GET /{username}/appointment/slots?date=YYYY-MM-DD` — JSON available slots.
pub async fn booking_slots(
    Params(username): Params<String>,
    Query(query): Query<FrontSlotsQuery>,
) -> laravel::Result<Response> {
    let Some((u, bs)) = load_provider(&username).await? else {
        return Ok(Json(json!({"ok": false, "message": "Provider not found or booking disabled."}))
            .into_response()
            .with_status(StatusCode::NOT_FOUND));
    };
    let raw_date = query.date.unwrap_or_default();
    let date = normalize_digits(raw_date.trim());
    if parse_iso_date(&date).is_none() {
        return Ok(Json(json!({"ok": false, "message": "Invalid date format (expected YYYY-MM-DD)."}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let Some(weekday) = english_weekday_from_iso(&date) else {
        return Ok(Json(json!({"ok": false, "message": "Invalid date."}))
            .into_response()
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    };
    let weekday_fa = persian_weekday(weekday);
    let jalali_date = format_jalali_iso(&date).unwrap_or_default();
    let jalali_long = format_jalali_long_fa(&date).unwrap_or_default();

    let (today, now_mins) = tehran_now().await?;
    let window_days = bs.booking_window_days.clamp(1, 90) as u32;
    let max_date = add_days_iso(&today, window_days).unwrap_or_else(|| today.clone());
    if date < today || date > max_date {
        return Ok(Json(json!({
            "ok": true,
            "date": date,
            "jalali_date": jalali_date,
            "jalali_long": jalali_long,
            "weekday": weekday,
            "weekday_fa": weekday_fa,
            "is_holiday": false,
            "is_weekend": false,
            "slots": [],
        }))
        .into_response());
    }

    let uid = u.id;
    let is_holiday = db::query!(
        "SELECT COUNT(*) FROM user_holidays WHERE user_id = {uid} AND date = {date}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0) > 0;

    let wd_low = weekday.to_lowercase();
    let is_weekend = db::query!(
        "SELECT weekend FROM user_days WHERE user_id = {uid} AND LOWER(day) = {wd_low} LIMIT 1"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0) == 1;

    if is_holiday || is_weekend {
        return Ok(Json(json!({
            "ok": true,
            "date": date,
            "jalali_date": jalali_date,
            "jalali_long": jalali_long,
            "weekday": weekday,
            "weekday_fa": weekday_fa,
            "is_holiday": is_holiday,
            "is_weekend": is_weekend,
            "slots": [],
        }))
        .into_response());
    }

    let slot_rows = db::query!(
        "SELECT id, user_id, day, start, end, max_booking \
         FROM user_time_slots WHERE user_id = {uid} AND LOWER(day) = {wd_low} ORDER BY start ASC, id ASC"
    )
    .select_as::<SlotRow>()
    .await?;

    let booked_rows = db::query!(
        "SELECT time, COUNT(*) AS cnt FROM appointment_bookings \
         WHERE user_id = {uid} AND date = {date} AND status IN (1, 2, 3) GROUP BY time"
    )
    .select_as::<BookingCountRow>()
    .await?;
    let mut booked_map: HashMap<String, i64> = HashMap::new();
    for b in booked_rows {
        if let Some(t) = b.time {
            booked_map.insert(t, b.cnt);
        }
    }

    let is_today = date == today;
    let mut slots = Vec::new();
    for s in slot_rows {
        let start = s.start.clone().unwrap_or_default();
        let end = s.end.clone().unwrap_or_default();
        let label = format!("{start} - {end}");
        let cap = effective_capacity(s.max_booking);
        let booked_count = *booked_map.get(&label).unwrap_or(&0);
        let remaining = (cap - booked_count).max(0);
        let past_today = is_today
            && parse_time_to_minutes(&start)
                .map(|m| m <= now_mins)
                .unwrap_or(false);
        let is_available = remaining > 0 && !past_today;
        slots.push(json!({
            "id": s.id,
            "start": start,
            "end": end,
            "label": label,
            "max_booking": cap,
            "booked_count": booked_count,
            "remaining": remaining,
            "is_available": is_available,
        }));
    }

    Ok(Json(json!({
        "ok": true,
        "date": date,
        "jalali_date": jalali_date,
        "jalali_long": jalali_long,
        "weekday": weekday,
        "weekday_fa": weekday_fa,
        "is_holiday": false,
        "is_weekend": false,
        "slots": slots,
    }))
    .into_response())
}

/// `POST /{username}/appointment/book` — CSRF-protected transactional microsite booking.
pub async fn booking_submit(
    session: Session,
    Params(username): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let Some((u, bs)) = load_provider(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let wants_json = request
        .header("accept")
        .map(|s| s.contains("application/json"))
        .unwrap_or(false);

    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("").to_string();
    let raw_phone = f.get("phone").map(|s| s.trim()).unwrap_or("");
    let email = f.get("email").map(|s| s.trim()).unwrap_or("").to_string();
    let notes = f.get("notes").map(|s| s.trim()).unwrap_or("").to_string();
    let date = normalize_digits(f.get("date").map(|s| s.trim()).unwrap_or(""));
    let slot_id: i64 = f
        .get("slot_id")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(0);
    let category_id: Option<i64> = f
        .get("category_id")
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|&id| id > 0);

    let back_url = if parse_iso_date(&date).is_some() {
        format!("/{username}/appointment?date={date}")
    } else {
        format!("/{username}/appointment")
    };

    let err_resp = |msg: &str, status: StatusCode| -> Response {
        if wants_json {
            Json(json!({"ok": false, "message": msg}))
                .into_response()
                .with_status(status)
        } else {
            session.flash("error", msg);
            Redirect::to(&back_url).into_response()
        }
    };

    if name.is_empty() || name.chars().count() > 200 {
        return Ok(err_resp("لطفاً نام و نام خانوادگی معتبر وارد کنید / Valid full name is required.", StatusCode::UNPROCESSABLE_ENTITY));
    }
    let Some(norm_phone) = normalize_iran_mobile(raw_phone) else {
        return Ok(err_resp("شماره موبایل باید ۱۱ رقم و با 09 شروع شود / Enter a valid Iranian mobile (09XXXXXXXXX).", StatusCode::UNPROCESSABLE_ENTITY));
    };
    if bs.guest_checkout.unwrap_or(1) == 0 && email.is_empty() {
        return Ok(err_resp("وارد کردن ایمیل الزامی است / Email is required.", StatusCode::UNPROCESSABLE_ENTITY));
    }
    if !email.is_empty() && !helpers::is_valid_email(&email) {
        return Ok(err_resp("فرمت ایمیل معتبر نیست / Invalid email address.", StatusCode::UNPROCESSABLE_ENTITY));
    }
    if parse_iso_date(&date).is_none() || slot_id <= 0 {
        return Ok(err_resp("تاریخ و بازه زمانی معتبر الزامی است / Valid date and time slot are required.", StatusCode::UNPROCESSABLE_ENTITY));
    }

    let (today, now_mins) = tehran_now().await?;
    let window_days = bs.booking_window_days.clamp(1, 90) as u32;
    let max_date = add_days_iso(&today, window_days).unwrap_or_else(|| today.clone());
    if date < today || date > max_date {
        return Ok(err_resp("تاریخ انتخاب‌شده خارج از بازه مجاز رزرو است / Selected date is out of booking window.", StatusCode::UNPROCESSABLE_ENTITY));
    }
    let Some(weekday) = english_weekday_from_iso(&date) else {
        return Ok(err_resp("تاریخ نامعتبر است / Invalid date.", StatusCode::UNPROCESSABLE_ENTITY));
    };
    let wd_low = weekday.to_lowercase();

    // Server-side service/category lookup & pricing (never trust client-sent price).
    let mut price = bs.appointment_price.unwrap_or(0.0);
    let mut service_name: Option<String> = None;
    let mut duration_minutes: i64 = bs.default_slot_duration.max(5);
    if let Some(cid) = category_id {
        let cat = db::query!(
            "SELECT id, name, CAST(appointment_price AS DOUBLE) AS appointment_price, \
                    COALESCE(duration_minutes, 30) AS duration_minutes, CAST(description AS CHAR) AS description \
             FROM categories WHERE id = {cid} AND user_id = {uid} LIMIT 1"
        )
        .select_one_as::<ServiceCategoryRow>()
        .await?;
        let Some(cat) = cat else {
            return Ok(err_resp("خدمت انتخاب‌شده معتبر نیست / Invalid service selected.", StatusCode::UNPROCESSABLE_ENTITY));
        };
        price = cat.appointment_price.unwrap_or(price);
        service_name = cat.name;
        if cat.duration_minutes > 0 {
            duration_minutes = cat.duration_minutes;
        }
    }

    let currency = bs.base_currency_symbol.clone().unwrap_or_else(|| "$".to_string());
    let email_opt: Option<String> = if email.is_empty() { None } else { Some(email.clone()) };
    let notes_opt: Option<String> = if notes.is_empty() { None } else { Some(notes) };
    let total_amount_str = format!("{price:.2}");
    let due_decimal = price.clamp(0.0, 999_999.99);
    let srv_name_for_mail = service_name.clone();

    enum TxOutcome {
        Booked(String, String),
        Unavailable(&'static str),
        Duplicate,
    }

    let outcome = db::transaction(async |tx| -> laravel::Result<TxOutcome> {
        let is_hol = db::query!(
            tx,
            "SELECT COUNT(*) FROM user_holidays WHERE user_id = {uid} AND date = {date}"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0) > 0;
        if is_hol {
            return Ok(TxOutcome::Unavailable("این تاریخ تعطیل است / Selected date is a holiday."));
        }

        let is_wknd = db::query!(
            tx,
            "SELECT weekend FROM user_days WHERE user_id = {uid} AND LOWER(day) = {wd_low} LIMIT 1"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0) == 1;
        if is_wknd {
            return Ok(TxOutcome::Unavailable("این روز هفته تعطیل است / Selected weekday is closed."));
        }

        let slot = db::query!(
            tx,
            "SELECT id, user_id, day, start, end, max_booking \
             FROM user_time_slots WHERE id = {slot_id} AND user_id = {uid} LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<SlotRow>()
        .await?;
        let Some(slot) = slot else {
            return Ok(TxOutcome::Unavailable("بازه زمانی انتخاب‌شده یافت نشد / Time slot not found."));
        };
        if slot.day.as_deref().unwrap_or("").trim().to_lowercase() != wd_low {
            return Ok(TxOutcome::Unavailable("بازه زمانی با روز هفته مطابقت ندارد / Slot does not match weekday."));
        }

        let start = slot.start.clone().unwrap_or_default();
        let end = slot.end.clone().unwrap_or_default();
        if date == today
            && parse_time_to_minutes(&start)
                .map(|m| m <= now_mins)
                .unwrap_or(false)
        {
            return Ok(TxOutcome::Unavailable("زمان این نوبت گذشته است / Selected slot time has already passed."));
        }

        let slot_label = format!("{start} - {end}");
        let dup = db::query!(
            tx,
            "SELECT COUNT(*) FROM appointment_bookings \
             WHERE user_id = {uid} AND phone = {norm_phone} AND date = {date} AND time = {slot_label} AND status IN (1, 2, 3)"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        if dup > 0 {
            return Ok(TxOutcome::Duplicate);
        }

        let taken = db::query!(
            tx,
            "SELECT COUNT(*) FROM appointment_bookings \
             WHERE user_id = {uid} AND date = {date} AND time = {slot_label} AND status IN (1, 2, 3)"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        if taken >= effective_capacity(slot.max_booking) {
            return Ok(TxOutcome::Unavailable("ظرفیت این بازه تکمیل شده است / This time slot is fully booked."));
        }

        // Deterministic latest settings row lock + atomic serial increment.
        let bs_lock = db::query!(
            tx,
            "SELECT id, CAST(serial_reset AS CHAR) AS serial_reset \
             FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<SerialLockRow>()
        .await?;

        let next_serial_num: i64 = bs_lock
            .as_ref()
            .and_then(|r| r.serial_reset.as_deref())
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(0)
            + 1;
        let serial_number = format!("{next_serial_num:05}");
        if let Some(lock_row) = bs_lock {
            let bs_id = lock_row.id;
            let next_str = next_serial_num.to_string();
            db::query!(
                tx,
                "UPDATE user_basic_settings SET serial_reset = {next_str} WHERE id = {bs_id}"
            )
            .update()
            .await?;
        }

        let mut tracking_code = generate_tracking_code();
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
            tracking_code = generate_tracking_code();
        }

        let cat_id_str = category_id.map(|c| c.to_string());
        let notes_opt2 = notes_opt.clone();
        db::query!(
            tx,
            "INSERT INTO appointment_bookings \
             (customer_id, user_id, serial_number, tracking_code, name, phone, email, date, time, category_id, service_name, duration_minutes, amount, total_amount, due_amount, details, notes, currency, payment_method, status, payment_status, created_at, updated_at) \
             VALUES (NULL, {uid}, {serial_number}, {tracking_code}, {name}, {norm_phone}, {email_opt}, {date}, {slot_label}, {cat_id_str}, {service_name}, {duration_minutes}, 0, {total_amount_str}, {due_decimal}, {notes_opt}, {notes_opt2}, {currency}, 'microsite', 1, 1, NOW(), NOW())"
        )
        .insert()
        .await?;

        Ok(TxOutcome::Booked(tracking_code, slot_label))
    })
    .await?;

    match outcome {
        TxOutcome::Booked(code, slot_label) => {
            push_receipt_proof(&session, &code);
            if let Some(ref to_email) = email_opt {
                let provider_label = bs
                    .website_title
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        helpers::full_name(u.first_name.as_deref(), u.last_name.as_deref())
                    });
                let srv_label = srv_name_for_mail.as_deref().unwrap_or("Appointment");
                let subj = format!("Appointment Confirmed — {} ({})", provider_label, code);
                let body_html = format!(
                    "<p>Hello {},</p>\
                     <p>Your appointment with <strong>{}</strong> is confirmed.</p>\
                     <ul>\
                       <li><strong>Tracking Code:</strong> {}</li>\
                       <li><strong>Service:</strong> {}</li>\
                       <li><strong>Date:</strong> {}</li>\
                       <li><strong>Time:</strong> {}</li>\
                     </ul>",
                    esc(&name),
                    esc(&provider_label),
                    esc(&code),
                    esc(srv_label),
                    esc(&date),
                    esc(&slot_label),
                );
                let _ = mail::enqueue_email(None, to_email, Some(&name), None, &subj, &body_html, None).await;
            }
            if wants_json {
                Ok(Json(json!({
                    "ok": true,
                    "tracking_code": code,
                    "redirect": format!("/{username}/appointment/receipt/{code}"),
                }))
                .into_response()
                .with_status(StatusCode::CREATED))
            } else {
                Ok(Redirect::to(&format!("/{username}/appointment/receipt/{code}")).into_response())
            }
        }
        TxOutcome::Duplicate => Ok(err_resp(
            "شما قبلاً این بازه را با همین شماره موبایل رزرو کرده‌اید / Duplicate booking for this phone and slot.",
            StatusCode::CONFLICT,
        )),
        TxOutcome::Unavailable(msg) => Ok(err_resp(msg, StatusCode::CONFLICT)),
    }
}

/// `GET /{username}/appointment/receipt/{code}` — Confirmation receipt (masks PII if unverified).
pub async fn booking_receipt(
    session: Session,
    Params((username, code)): Params<(String, String)>,
    Query(query): Query<ReceiptQuery>,
) -> laravel::Result<Response> {
    let Some((u, bs)) = load_provider(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let clean_code = code.trim().to_uppercase();
    let row = db::query!(
        "SELECT id, user_id, serial_number, tracking_code, name, phone, email, CAST(date AS CHAR) AS date, time, \
                service_name, COALESCE(duration_minutes, 30) AS duration_minutes, \
                CAST(total_amount AS CHAR) AS total_amount, CAST(due_amount AS CHAR) AS due_amount, \
                currency, CAST(notes AS CHAR) AS notes, cancel_reason, status, payment_status, \
                DATE_FORMAT(created_at, '%Y-%m-%d %H:%i') AS created_at \
         FROM appointment_bookings WHERE user_id = {uid} AND tracking_code = {clean_code} LIMIT 1"
    )
    .select_one_as::<ReceiptRow>()
    .await?;
    let Some(b) = row else {
        return Err(laravel::abort(404));
    };

    let rtl = detect_rtl(&session, &u, &bs, &[]).await;
    let accent = color_css(bs.base_color.as_deref());
    let booking_phone = b.phone.as_deref().unwrap_or("");
    let norm_booking_phone = normalize_iran_mobile(booking_phone).unwrap_or_else(|| normalize_digits(booking_phone));
    let query_phone_ok = query
        .phone
        .as_deref()
        .map(|p| {
            let qp = normalize_iran_mobile(p).unwrap_or_else(|| normalize_digits(p.trim()));
            !qp.is_empty() && qp == norm_booking_phone
        })
        .unwrap_or(false);
    let is_owner = session.get::<i64>("user_id") == Some(uid);
    let verified = is_owner || query_phone_ok || has_receipt_proof(&session, &clean_code);

    let shown_phone = if verified {
        booking_phone.to_string()
    } else {
        mask_phone(booking_phone)
    };
    let shown_email = match b.email.as_deref().filter(|s| !s.is_empty()) {
        Some(em) if verified => em.to_string(),
        Some(em) => mask_email(em),
        None => "—".to_string(),
    };

    let iso_date = b.date.as_deref().unwrap_or("");
    let jalali_long = format_jalali_long_fa(iso_date).unwrap_or_else(|| iso_date.to_string());
    let wd_fa = persian_weekday(iso_date);
    let date_display = if rtl {
        format!("{wd_fa}، {jalali_long} ({iso_date})")
    } else {
        format!("{iso_date} ({jalali_long})")
    };

    let price_num: f64 = b
        .total_amount
        .as_deref()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    let sym = b
        .currency
        .as_deref()
        .or(bs.base_currency_symbol.as_deref())
        .unwrap_or("$");
    let pos = bs.base_currency_symbol_position.as_deref().unwrap_or("left");
    let price_str = format_price(price_num, sym, pos, rtl);

    let st_val = b.status.unwrap_or(1);
    let (st_text, st_cls) = status_label(st_val, rtl);
    let pay_text = if b.payment_status == 2 {
        if rtl { "پرداخت شده" } else { "Paid" }
    } else if rtl {
        "پرداخت در محل / در انتظار"
    } else {
        "Pending / Pay at Clinic"
    };

    let provider_name = bs
        .website_title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            format!(
                "{} {}",
                u.first_name.as_deref().unwrap_or(""),
                u.last_name.as_deref().unwrap_or("")
            )
            .trim()
            .to_string()
        });
    let clinic_addr = bs
        .clinic_address
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| u.address.as_deref())
        .unwrap_or("—");

    let verify_box = if !verified {
        format!(
            "<div class=\"card no-print\" style=\"border-style:dashed\">\
             <p style=\"margin:0 0 10px;font-size:13.5px;color:var(--muted)\">{}</p>\
             <form method=\"get\" action=\"/{uname}/appointment/receipt/{code}\" style=\"display:flex;gap:10px;flex-wrap:wrap\">\
               <input name=\"phone\" dir=\"ltr\" placeholder=\"09123456789\" required style=\"flex:1;min-width:200px;min-height:44px;padding:8px 12px;border:1px solid var(--border);border-radius:10px\">\
               <button class=\"btn\" type=\"submit\">{}</button>\
             </form></div>",
            if rtl {
                "برای حفظ حریم خصوصی، اطلاعات تماس به صورت نیمه‌مخفی نمایش داده شده است. برای مشاهده کامل، شماره موبایل خود را وارد کنید:"
            } else {
                "Contact details are masked for privacy. Enter your booking mobile number to reveal full details:"
            },
            if rtl { "تایید شماره" } else { "Verify Phone" },
            uname = esc(&username),
            code = esc(&clean_code),
        )
    } else {
        String::new()
    };

    let uname_esc = esc(&username);
    let body = format!(
        r#"<header class="topbar no-print">
  <div class="topbar-in">
    <a class="btn btn-outline" href="/{uname_esc}/appointment" style="min-height:38px;padding:6px 14px;font-size:13px">{new_lbl}</a>
    <strong>{title_lbl}</strong>
    <button type="button" class="btn" onclick="window.print()" style="min-height:38px;padding:6px 14px;font-size:13px">{print_lbl}</button>
  </div>
</header>
<main class="wrap" style="max-width:760px">
  <section class="card">
    <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:12px;margin-bottom:16px">
      <div>
        <div style="font-size:13px;color:var(--muted)">{provider_name}</div>
        <h1 style="margin:2px 0 0;font-size:22px;font-weight:800">{receipt_hdr}</h1>
      </div>
      <span class="badge {st_cls}">{st_text}</span>
    </div>
    <div class="kv">
      <div class="kv-item"><div class="kv-k">{code_lbl}</div><div class="kv-v" dir="ltr">{code}</div></div>
      <div class="kv-item"><div class="kv-k">{serial_lbl}</div><div class="kv-v" dir="ltr">#{serial}</div></div>
      <div class="kv-item"><div class="kv-k">{date_lbl}</div><div class="kv-v">{date_display}</div></div>
      <div class="kv-item"><div class="kv-k">{slot_lbl}</div><div class="kv-v" dir="ltr">{slot}</div></div>
      <div class="kv-item"><div class="kv-k">{srv_lbl}</div><div class="kv-v">{srv} ({dur})</div></div>
      <div class="kv-item"><div class="kv-k">{fee_lbl}</div><div class="kv-v">{price_str} · {pay_text}</div></div>
      <div class="kv-item"><div class="kv-k">{name_lbl}</div><div class="kv-v">{cust_name}</div></div>
      <div class="kv-item"><div class="kv-k">{phone_lbl}</div><div class="kv-v" dir="ltr">{shown_phone}</div></div>
      <div class="kv-item"><div class="kv-k">{email_lbl}</div><div class="kv-v" dir="ltr">{shown_email}</div></div>
      <div class="kv-item"><div class="kv-k">{addr_lbl}</div><div class="kv-v">{clinic_addr}</div></div>
    </div>
    <div class="no-print" style="display:flex;gap:10px;flex-wrap:wrap;margin-top:18px">
      <a class="btn" href="/{uname_esc}/appointment/ics/{code}">{ics_lbl}</a>
      <a class="btn btn-outline" href="/{uname_esc}/appointment/track?code={code}">{track_lbl}</a>
      <a class="btn btn-outline" href="/{uname_esc}">{profile_lbl}</a>
    </div>
  </section>
  {verify_box}
</main>"#,
        new_lbl = if rtl { "رزرو جدید" } else { "New Booking" },
        title_lbl = if rtl { "رسید نوبت" } else { "Appointment Receipt" },
        print_lbl = if rtl { "چاپ / ذخیره PDF" } else { "Print / Save PDF" },
        provider_name = esc(&provider_name),
        receipt_hdr = if rtl { "رسید ثبت نوبت آنلاین" } else { "Booking Confirmation" },
        st_cls = st_cls,
        st_text = esc(st_text),
        code_lbl = if rtl { "کد پیگیری" } else { "Tracking Code" },
        code = esc(&clean_code),
        serial_lbl = if rtl { "شماره نوبت" } else { "Serial" },
        serial = esc(b.serial_number.as_deref().unwrap_or("00001")),
        date_lbl = if rtl { "تاریخ" } else { "Date" },
        date_display = esc(&date_display),
        slot_lbl = if rtl { "بازه زمانی" } else { "Time Slot" },
        slot = esc(b.time.as_deref().unwrap_or("—")),
        srv_lbl = if rtl { "خدمت" } else { "Service" },
        srv = esc(b.service_name.as_deref().unwrap_or(if rtl { "ویزیت / مشاوره" } else { "Appointment" })),
        dur = if rtl {
            format!("{} دقیقه", to_persian_digits(&b.duration_minutes.to_string()))
        } else {
            format!("{} min", b.duration_minutes)
        },
        fee_lbl = if rtl { "هزینه و وضعیت پرداخت" } else { "Fee & Payment" },
        price_str = esc(&price_str),
        pay_text = esc(pay_text),
        name_lbl = if rtl { "مراجعه‌کننده" } else { "Customer" },
        cust_name = esc(b.name.as_deref().unwrap_or("—")),
        phone_lbl = if rtl { "موبایل" } else { "Mobile" },
        shown_phone = esc(&shown_phone),
        email_lbl = if rtl { "ایمیل" } else { "Email" },
        shown_email = esc(&shown_email),
        addr_lbl = if rtl { "نشانی" } else { "Address" },
        clinic_addr = esc(clinic_addr),
        ics_lbl = if rtl { "افزودن به تقویم (.ics)" } else { "Add to Calendar (.ics)" },
        track_lbl = if rtl { "پیگیری یا لغو نوبت" } else { "Track or Cancel" },
        profile_lbl = if rtl { "بازگشت به پروفایل" } else { "Back to Profile" },
        verify_box = verify_box,
    );

    Ok(booking_shell(
        &format!("{} {}", if rtl { "رسید نوبت" } else { "Receipt" }, clean_code),
        &accent,
        rtl,
        &body,
    ))
}

/// `GET /{username}/appointment/ics/{tracking_code}` — RFC 5545 `.ics` calendar export.
pub async fn appointment_ics(
    Params((username, tracking_code)): Params<(String, String)>,
) -> laravel::Result<Response> {
    let Some((u, bs)) = load_provider(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let clean_code = tracking_code.trim().to_uppercase();
    if clean_code.is_empty() {
        return Err(laravel::abort(404));
    }
    let row = db::query!(
        "SELECT id, user_id, serial_number, tracking_code, name, phone, email, CAST(date AS CHAR) AS date, time, \
                service_name, COALESCE(duration_minutes, 30) AS duration_minutes, \
                CAST(total_amount AS CHAR) AS total_amount, CAST(due_amount AS CHAR) AS due_amount, \
                currency, CAST(notes AS CHAR) AS notes, cancel_reason, status, payment_status, \
                DATE_FORMAT(created_at, '%Y-%m-%d %H:%i') AS created_at \
         FROM appointment_bookings WHERE user_id = {uid} AND tracking_code = {clean_code} LIMIT 1"
    )
    .select_one_as::<ReceiptRow>()
    .await?;
    let Some(b) = row else {
        return Err(laravel::abort(404));
    };

    let provider_name = bs
        .website_title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| helpers::full_name(u.first_name.as_deref(), u.last_name.as_deref()));
    let srv = b.service_name.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("Appointment");
    let summary = format!("{} — {}", srv, provider_name);
    let description = format!(
        "Tracking Code: {} | Serial: #{}",
        clean_code,
        b.serial_number.as_deref().unwrap_or("00001")
    );
    let location = bs
        .clinic_address
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| u.address.as_deref())
        .or_else(|| u.city.as_deref())
        .unwrap_or("");
    let iso_date = b.date.as_deref().unwrap_or("");
    let time_str = b.time.as_deref().unwrap_or("");
    let Some(ics) = build_ics_payload(
        &clean_code,
        iso_date,
        time_str,
        b.duration_minutes,
        &summary,
        &description,
        location,
        b.status == Some(4),
    ) else {
        return Err(laravel::abort(404));
    };

    let fname = safe_ics_filename(&clean_code);
    Ok((
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"appointment-{fname}.ics\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        ics,
    )
        .into_response())
}

/// `GET|POST /{username}/appointment/track` — Self-service booking lookup by `code` + `phone`.
pub async fn booking_track(
    session: Session,
    Params(username): Params<String>,
    Query(query): Query<TrackQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let Some((u, bs)) = load_provider(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let rtl = detect_rtl(&session, &u, &bs, &[]).await;
    let accent = color_css(bs.base_color.as_deref());
    let csrf = session.token();

    let form_body = if request.method().as_str().eq_ignore_ascii_case("POST") {
        request.parse::<HashMap<String, String>>().unwrap_or_default()
    } else {
        HashMap::new()
    };
    let code_q = form_body
        .get("code")
        .map(|s| s.as_str())
        .or(query.code.as_deref())
        .unwrap_or("")
        .trim()
        .to_uppercase();
    let phone_q = form_body
        .get("phone")
        .map(|s| s.as_str())
        .or(query.phone.as_deref())
        .unwrap_or("")
        .trim()
        .to_string();

    let flash_ok = session.get::<String>("success").unwrap_or_default();
    let flash_err = session.get::<String>("error").unwrap_or_default();
    let mut alert_html = String::new();
    if !flash_ok.is_empty() {
        alert_html.push_str(&format!("<div class=\"alert alert-ok\">{}</div>", esc(&flash_ok)));
    }
    if !flash_err.is_empty() {
        alert_html.push_str(&format!("<div class=\"alert alert-err\">{}</div>", esc(&flash_err)));
    }

    let mut result_html = String::new();
    if !code_q.is_empty() || !phone_q.is_empty() {
        let Some(norm_phone) = normalize_iran_mobile(&phone_q) else {
            result_html.push_str(&format!(
                "<div class=\"alert alert-err\">{}</div>",
                if rtl {
                    "برای پیگیری نوبت، کد پیگیری و شماره موبایل معتبر (09XXXXXXXXX) را وارد کنید."
                } else {
                    "Enter both a valid tracking code and mobile number (09XXXXXXXXX)."
                }
            ));
            let uname_esc = esc(&username);
            let body = track_page_body(&uname_esc, &code_q, &phone_q, &alert_html, &result_html, rtl);
            return Ok(booking_shell(if rtl { "پیگیری نوبت" } else { "Track Appointment" }, &accent, rtl, &body));
        };

        let found = db::query!(
            "SELECT id, user_id, serial_number, tracking_code, name, phone, email, CAST(date AS CHAR) AS date, time, \
                    service_name, COALESCE(duration_minutes, 30) AS duration_minutes, \
                    CAST(total_amount AS CHAR) AS total_amount, CAST(due_amount AS CHAR) AS due_amount, \
                    currency, CAST(notes AS CHAR) AS notes, cancel_reason, status, payment_status, \
                    DATE_FORMAT(created_at, '%Y-%m-%d %H:%i') AS created_at \
             FROM appointment_bookings \
             WHERE user_id = {uid} AND tracking_code = {code_q} AND phone = {norm_phone} LIMIT 1"
        )
        .select_one_as::<ReceiptRow>()
        .await?;

        if let Some(b) = found {
            let st_val = b.status.unwrap_or(1);
            let (st_text, st_cls) = status_label(st_val, rtl);
            let iso_date = b.date.as_deref().unwrap_or("");
            let jalali = format_jalali_long_fa(iso_date).unwrap_or_else(|| iso_date.to_string());
            let timeline = if st_val == 4 {
                format!(
                    "<div class=\"timeline\">\
                       <div class=\"step done\">{}</div>\
                       <div class=\"step cancelled\">{}</div>\
                     </div>",
                    if rtl { "ثبت شده" } else { "Booked" },
                    if rtl { "لغو شده" } else { "Cancelled" },
                )
            } else {
                format!(
                    "<div class=\"timeline\">\
                       <div class=\"step {s1}\">{l1}</div>\
                       <div class=\"step {s2}\">{l2}</div>\
                       <div class=\"step {s3}\">{l3}</div>\
                     </div>",
                    s1 = if st_val >= 1 { "done" } else { "" },
                    s2 = if st_val >= 2 { "done" } else { "" },
                    s3 = if st_val >= 3 { "done" } else { "" },
                    l1 = if rtl { "در انتظار تایید" } else { "Pending" },
                    l2 = if rtl { "تایید شده" } else { "Approved" },
                    l3 = if rtl { "تکمیل شده" } else { "Completed" },
                )
            };

            let cancel_form = if matches!(st_val, 1 | 2) {
                format!(
                    "<form method=\"post\" action=\"/{uname}/appointment/cancel\" style=\"margin-top:16px;padding-top:14px;border-top:1px solid var(--border)\">\
                       <input type=\"hidden\" name=\"_token\" value=\"{csrf}\">\
                       <input type=\"hidden\" name=\"code\" value=\"{code}\">\
                       <input type=\"hidden\" name=\"phone\" value=\"{phone}\">\
                       <div class=\"field\">\
                         <label>{reason_lbl}</label>\
                         <input name=\"cancel_reason\" placeholder=\"{reason_ph}\">\
                       </div>\
                       <button class=\"btn btn-danger\" type=\"submit\">{cancel_btn}</button>\
                     </form>",
                    uname = esc(&username),
                    csrf = esc(&csrf),
                    code = esc(&code_q),
                    phone = esc(&norm_phone),
                    reason_lbl = if rtl { "دلیل لغو (اختیاری)" } else { "Cancellation reason (optional)" },
                    reason_ph = if rtl { "مثلاً تغییر برنامه..." } else { "Optional reason..." },
                    cancel_btn = if rtl { "لغو این نوبت" } else { "Cancel Appointment" },
                )
            } else {
                String::new()
            };

            result_html.push_str(&format!(
                "<section class=\"card\">\
                   <div style=\"display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px\">\
                     <h2 style=\"margin:0;font-size:18px\">{} <span dir=\"ltr\">{}</span></h2>\
                     <span class=\"badge {st_cls}\">{st_text}</span>\
                   </div>\
                   {timeline}\
                   <div class=\"kv\">\
                     <div class=\"kv-item\"><div class=\"kv-k\">{name_k}</div><div class=\"kv-v\">{cust}</div></div>\
                     <div class=\"kv-item\"><div class=\"kv-k\">{srv_k}</div><div class=\"kv-v\">{srv}</div></div>\
                     <div class=\"kv-item\"><div class=\"kv-k\">{date_k}</div><div class=\"kv-v\">{jalali} ({iso})</div></div>\
                     <div class=\"kv-item\"><div class=\"kv-k\">{slot_k}</div><div class=\"kv-v\" dir=\"ltr\">{slot}</div></div>\
                   </div>\
                   <div style=\"margin-top:12px\"><a class=\"btn btn-outline\" href=\"/{uname}/appointment/ics/{code_url}\">{ics_lbl}</a></div>\
                   {cancel_form}\
                 </section>",
                if rtl { "نوبت شماره" } else { "Booking" },
                esc(&code_q),
                st_cls = st_cls,
                st_text = esc(st_text),
                timeline = timeline,
                name_k = if rtl { "نام" } else { "Name" },
                cust = esc(b.name.as_deref().unwrap_or("—")),
                srv_k = if rtl { "خدمت" } else { "Service" },
                srv = esc(b.service_name.as_deref().unwrap_or("—")),
                date_k = if rtl { "تاریخ" } else { "Date" },
                jalali = esc(&jalali),
                iso = esc(iso_date),
                slot_k = if rtl { "ساعت" } else { "Slot" },
                slot = esc(b.time.as_deref().unwrap_or("—")),
                uname = esc(&username),
                code_url = esc(&code_q),
                ics_lbl = if rtl { "افزودن به تقویم (.ics)" } else { "Download Calendar (.ics)" },
                cancel_form = cancel_form,
            ));
        } else {
            result_html.push_str(&format!(
                "<div class=\"alert alert-err\">{}</div>",
                if rtl {
                    "نوبتی با این کد پیگیری و شماره موبایل یافت نشد."
                } else {
                    "No appointment found matching that tracking code and phone number."
                }
            ));
        }
    }

    let uname_esc = esc(&username);
    let body = track_page_body(&uname_esc, &code_q, &phone_q, &alert_html, &result_html, rtl);
    Ok(booking_shell(
        if rtl { "پیگیری و لغو نوبت" } else { "Track & Cancel Appointment" },
        &accent,
        rtl,
        &body,
    ))
}

fn track_page_body(uname_esc: &str, code_q: &str, phone_q: &str, alert_html: &str, result_html: &str, rtl: bool) -> String {
    format!(
        r#"<header class="topbar">
  <div class="topbar-in">
    <a class="btn btn-outline" href="/{uname_esc}/appointment" style="min-height:38px;padding:6px 14px;font-size:13px">{back_lbl}</a>
    <strong>{hdr_lbl}</strong>
    <a class="btn btn-outline" href="/{uname_esc}" style="min-height:38px;padding:6px 14px;font-size:13px">{prof_lbl}</a>
  </div>
</header>
<main class="wrap" style="max-width:740px">
  {alert_html}
  <section class="card">
    <h1 style="margin:0 0 8px;font-size:20px;font-weight:800">{hdr_lbl}</h1>
    <p style="margin:0 0 14px;font-size:13.5px;color:var(--muted)">{sub_lbl}</p>
    <form method="get" action="/{uname_esc}/appointment/track" class="form-grid">
      <div class="field">
        <label>{code_lbl}</label>
        <input name="code" dir="ltr" value="{code_val}" placeholder="PR-XXXXXX" required>
      </div>
      <div class="field">
        <label>{phone_lbl}</label>
        <input name="phone" dir="ltr" value="{phone_val}" placeholder="09123456789" required>
      </div>
      <div class="field" style="justify-content:flex-end">
        <button class="btn" type="submit">{search_lbl}</button>
      </div>
    </form>
  </section>
  {result_html}
</main>"#,
        back_lbl = if rtl { "← صفحه رزرو" } else { "← Booking" },
        hdr_lbl = if rtl { "پیگیری و لغو نوبت" } else { "Track & Cancel Appointment" },
        prof_lbl = if rtl { "پروفایل" } else { "Profile" },
        sub_lbl = if rtl {
            "کد پیگیری (مثلاً PR-ABC123) و شماره موبایل زمان ثبت نوبت را وارد کنید."
        } else {
            "Enter your tracking code and the mobile number used during booking."
        },
        code_lbl = if rtl { "کد پیگیری *" } else { "Tracking Code *" },
        code_val = esc(code_q),
        phone_lbl = if rtl { "شماره موبایل *" } else { "Mobile Number *" },
        phone_val = esc(phone_q),
        search_lbl = if rtl { "جستجوی نوبت" } else { "Find Appointment" },
    )
}

/// `POST /{username}/appointment/cancel` — Self-service cancellation (requires matching `code` + `phone`).
pub async fn booking_cancel(
    session: Session,
    Params(username): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let Some((u, _)) = load_provider(&username).await? else {
        return Err(laravel::abort(404));
    };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let code = f.get("code").map(|s| s.trim().to_uppercase()).unwrap_or_default();
    let raw_phone = f.get("phone").map(|s| s.trim()).unwrap_or("");
    let reason = f.get("cancel_reason").map(|s| s.trim()).unwrap_or("").to_string();
    let Some(norm_phone) = normalize_iran_mobile(raw_phone) else {
        session.flash("error", "شماره موبایل نامعتبر است / Invalid mobile number.");
        return Ok(Redirect::to(&format!("/{username}/appointment/track")).into_response());
    };
    if code.is_empty() {
        session.flash("error", "کد پیگیری الزامی است / Tracking code is required.");
        return Ok(Redirect::to(&format!("/{username}/appointment/track")).into_response());
    }
    let reason_opt: Option<String> = if reason.is_empty() { None } else { Some(reason) };
    let updated = db::query!(
        "UPDATE appointment_bookings \
         SET status = 4, cancel_reason = {reason_opt}, updated_at = NOW() \
         WHERE user_id = {uid} AND tracking_code = {code} AND phone = {norm_phone} AND status IN (1, 2)"
    )
    .update()
    .await?;

    if updated > 0 {
        session.flash("success", "نوبت شما با موفقیت لغو شد / Appointment cancelled.");
    } else {
        session.flash("error", "نوبت قابل لغو یافت نشد / Cancellable appointment not found.");
    }
    Ok(Redirect::to(&format!(
        "/{username}/appointment/track?code={}&phone={}",
        helpers::urlencode(&code),
        helpers::urlencode(&norm_phone),
    ))
    .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_capacity_treats_zero_and_none_as_one() {
        assert_eq!(effective_capacity(None), 1);
        assert_eq!(effective_capacity(Some(0)), 1);
        assert_eq!(effective_capacity(Some(-3)), 1);
        assert_eq!(effective_capacity(Some(4)), 4);
    }

    #[test]
    fn parse_time_handles_24h_and_12h_formats() {
        assert_eq!(parse_time_to_minutes("09:00"), Some(540));
        assert_eq!(parse_time_to_minutes("۱۴:۳۰"), Some(870));
        assert_eq!(parse_time_to_minutes("12:00 AM"), Some(0));
        assert_eq!(parse_time_to_minutes("12:30 PM"), Some(750));
        assert_eq!(parse_time_to_minutes("03:30 PM"), Some(930));
        assert_eq!(parse_time_to_minutes("bad"), None);
    }

    #[test]
    fn add_days_iso_crosses_month_and_leap_year() {
        assert_eq!(add_days_iso("2026-12-22", 14).as_deref(), Some("2027-01-05"));
        assert_eq!(add_days_iso("2024-02-28", 1).as_deref(), Some("2024-02-29"));
        assert_eq!(add_days_iso("2025-02-28", 1).as_deref(), Some("2025-03-01"));
    }

    #[test]
    fn masks_preserve_privacy() {
        assert_eq!(mask_phone("09123456789"), "0912***6789");
        assert_eq!(mask_email("sara@example.com"), "s***@example.com");
    }

    #[test]
    fn ics_escape_and_filename_prevent_crlf_injection() {
        let escaped = ics_escape("Visit; Clinic, Room 1\\A\r\nATTENDEE:evil@x.com\nLine3");
        assert!(!escaped.contains('\r'));
        assert!(!escaped.contains('\n'));
        assert_eq!(escaped, "Visit\\; Clinic\\, Room 1\\\\A\\nATTENDEE:evil@x.com\\nLine3");

        assert_eq!(safe_ics_filename("PR-ABC123\r\nX:bad"), "PR-ABC123Xbad");
        assert_eq!(safe_ics_filename(";;;"), "appointment");
    }

    #[test]
    fn build_ics_payload_converts_tehran_to_utc_and_emits_rfc5545() {
        // 01:00 Tehran (+03:30) -> previous day 21:30 UTC; 45 min duration -> 22:15 UTC
        let ics = build_ics_payload(
            "PR-XYZ999",
            "2026-03-01",
            "01:00 - 01:45",
            45,
            "Consultation; Dr. Ali\r\nEvil",
            "Notes, line 1\nline 2",
            "Tehran, Clinic 2",
            false,
        )
        .unwrap();
        assert!(ics.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"));
        assert!(ics.contains("DTSTART:20260228T213000Z\r\n"));
        assert!(ics.contains("DTEND:20260228T221500Z\r\n"));
        assert!(ics.contains("SUMMARY:Consultation\\; Dr. Ali\\nEvil\r\n"));
        assert!(ics.contains("DESCRIPTION:Notes\\, line 1\\nline 2\r\n"));
        assert!(ics.contains("LOCATION:Tehran\\, Clinic 2\r\n"));
        assert!(ics.contains("STATUS:CONFIRMED\r\n"));
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
    }
}
