//! User Panel End-to-End Appointment Management (`نوبت‌دهی`, SSR):
//! - `GET /user/appointments` (`appointments_index`)
//! - `GET /user/appointment/{id}` (`appointment_detail`)
//! - `POST /user/appointment/reschedule/{id}` (`appointment_reschedule`)
//! - `GET /user/appointments/export` (`appointments_export`)
//! - `POST /user/appointments/{id}/status` (`appointments_status`)
//! - `POST /user/appointments/{id}/payment` (`appointments_payment`)
//! - `GET /user/time-slots`, `POST /user/time-slots/store`, `POST /user/time-slots/update/{id}`, `POST /user/time-slots/generate`, `POST /user/time-slots/{id}/delete`
//! - `GET /user/appointment-settings`, `POST /user/appointment-settings/update`, `POST /user/appointment-settings/reset-serial`
//! - `POST /user/appointment-categories/store`, `POST /user/appointment-categories/{id}/delete`
//! - `GET /user/days`, `POST /user/days/{id}/toggle`
//! - `GET /user/holidays`, `POST /user/holidays/store`, `POST /user/holidays/{id}/delete`

use std::collections::HashMap;

use laravel::axum::http::header;
use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::site::Site;
use crate::support::helpers;
use crate::support::jalali::{
    english_weekday_from_iso, format_jalali_iso, format_jalali_long_fa, normalize_digits,
    parse_iso_date, persian_weekday, to_persian_digits,
};
use crate::support::ssr::{esc, panel_brand, render_panel, user_nav, PanelPage};

pub const IRAN_WEEK_ORDER: [&str; 7] = [
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
];

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct SessionUserRow {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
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

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct DaySlotCountRow {
    day: Option<String>,
    cnt: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TimeSlotRow {
    id: i64,
    day: Option<String>,
    start: Option<String>,
    end: Option<String>,
    max_booking: Option<i64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AppointmentListRow {
    id: i64,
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
    currency: Option<String>,
    notes: Option<String>,
    status: i64,
    payment_status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct KpiSummaryRow {
    total: i64,
    pending: i64,
    approved: i64,
    completed: i64,
    today_cnt: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AppointmentSettingsRow {
    id: i64,
    appointment_enabled: i64,
    appointment_price: Option<f64>,
    appointment_category: Option<i64>,
    guest_checkout: Option<i64>,
    default_slot_duration: i64,
    booking_window_days: i64,
    clinic_address: Option<String>,
    appointment_notes: Option<String>,
    serial_reset: Option<String>,
    base_currency_symbol: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct CategoryItemRow {
    id: i64,
    name: Option<String>,
    appointment_price: Option<f64>,
    duration_minutes: i64,
    description: Option<String>,
}

#[laravel::query]
#[derive(Default)]
pub struct AppointmentsFilterQuery {
    pub status: Option<String>,
    pub date: Option<String>,
    pub q: Option<String>,
}

/// Legacy slots may have `max_booking = 0` or `NULL`; treat `<= 0` as capacity `1`.
pub fn effective_capacity(max_booking: Option<i64>) -> i64 {
    max_booking.filter(|&n| n > 0).unwrap_or(1)
}

/// Parse `"HH:MM"` into minutes since midnight (`0..1439`).
pub fn parse_hhmm_minutes(raw: &str) -> Option<i64> {
    let norm = normalize_digits(raw);
    let trimmed = norm.trim();
    let (h_str, m_str) = trimmed.split_once(':')?;
    let h: i64 = h_str.trim().parse().ok()?;
    let m: i64 = m_str.trim().parse().ok()?;
    if !(0..=23).contains(&h) || !(0..=59).contains(&m) {
        return None;
    }
    Some(h * 60 + m)
}

pub fn format_minutes_hhmm(mins: i64) -> String {
    let h = mins / 60;
    let m = mins % 60;
    format!("{h:02}:{m:02}")
}

/// Generate clean `("HH:MM", "HH:MM")` intervals from `start` to `end` in `interval_min` steps.
pub fn generate_slot_intervals(
    start_hhmm: &str,
    end_hhmm: &str,
    interval_min: i64,
) -> Result<Vec<(String, String)>, &'static str> {
    let Some(start_m) = parse_hhmm_minutes(start_hhmm) else {
        return Err("Invalid start time (expected HH:MM).");
    };
    let Some(end_m) = parse_hhmm_minutes(end_hhmm) else {
        return Err("Invalid end time (expected HH:MM).");
    };
    if end_m <= start_m {
        return Err("End time must be after start time.");
    }
    if !(5..=240).contains(&interval_min) {
        return Err("Interval must be between 5 and 240 minutes.");
    }
    let mut out = Vec::new();
    let mut cur = start_m;
    while cur + interval_min <= end_m {
        out.push((
            format_minutes_hhmm(cur),
            format_minutes_hhmm(cur + interval_min),
        ));
        cur += interval_min;
    }
    if out.is_empty() {
        return Err("Window is shorter than one interval.");
    }
    Ok(out)
}

/// Neutralize spreadsheet formula injection (`=`, `+`, `-`, `@`, `\t`, `\r`) and quote CSV fields.
pub fn csv_safe_cell(raw: &str) -> String {
    let trimmed_start = raw.trim_start();
    let neutralized = if raw.starts_with(['\t', '\r', '\n'])
        || trimmed_start.starts_with(['=', '+', '-', '@', '\t', '\r', '\n'])
    {
        format!("'{raw}")
    } else {
        raw.to_string()
    };
    let escaped = neutralized.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

pub fn is_valid_iso_date(raw: &str) -> bool {
    parse_iso_date(raw).is_some()
}

fn canonical_weekday(raw: &str) -> Option<&'static str> {
    match raw.trim().to_lowercase().as_str() {
        "saturday" | "sat" => Some("Saturday"),
        "sunday" | "sun" => Some("Sunday"),
        "monday" | "mon" => Some("Monday"),
        "tuesday" | "tue" => Some("Tuesday"),
        "wednesday" | "wed" => Some("Wednesday"),
        "thursday" | "thu" => Some("Thursday"),
        "friday" | "fri" => Some("Friday"),
        _ => None,
    }
}

fn weekday_rank(day: &str) -> usize {
    let low = day.trim().to_lowercase();
    IRAN_WEEK_ORDER
        .iter()
        .position(|w| w.eq_ignore_ascii_case(&low))
        .unwrap_or(99)
}

async fn require_user(session: &Session, site: &Site) -> Result<SessionUserRow, Response> {
    let Some(uid) = session.get::<i64>("user_id") else {
        return Err(Redirect::to(&format!("{}/login", site.base_url())).into_response());
    };
    let row = db::query!(
        "SELECT id, first_name, last_name, username FROM users WHERE id = {uid} AND status = 1 LIMIT 1"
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

fn user_display(u: &SessionUserRow) -> String {
    let name = format!(
        "{} {}",
        u.first_name.as_deref().unwrap_or(""),
        u.last_name.as_deref().unwrap_or("")
    )
    .trim()
    .to_string();
    if name.is_empty() {
        u.username.clone().unwrap_or_else(|| "User".to_string())
    } else {
        name
    }
}

async fn load_filtered_appointments(
    uid: i64,
    status_filter: &str,
    date_filter: &str,
    q_filter: &str,
) -> laravel::Result<Vec<AppointmentListRow>> {
    let status_int: i64 = status_filter.parse().unwrap_or(0);
    let date_clean = date_filter.to_string();
    let date_clean2 = date_clean.clone();
    let q_clean = q_filter.to_string();
    let q_like = format!("%{q_filter}%");
    let q_like2 = q_like.clone();
    let q_like3 = q_like.clone();
    let q_like4 = q_like.clone();

    db::query!(
        "SELECT ab.id, ab.serial_number, ab.tracking_code, ab.name, \
                COALESCE(NULLIF(ab.phone, ''), c.contact_number, '') AS phone, \
                ab.email, CAST(ab.date AS CHAR) AS date, ab.time, \
                COALESCE(NULLIF(ab.service_name, ''), cat.name, '') AS service_name, \
                COALESCE(ab.duration_minutes, 30) AS duration_minutes, \
                CAST(ab.total_amount AS CHAR) AS total_amount, ab.currency, \
                COALESCE(NULLIF(CAST(ab.notes AS CHAR), ''), CAST(ab.details AS CHAR), '') AS notes, \
                COALESCE(ab.status, 1) AS status, ab.payment_status \
         FROM appointment_bookings ab \
         LEFT JOIN customers c ON c.id = ab.customer_id \
         LEFT JOIN categories cat ON cat.id = CAST(NULLIF(ab.category_id, '') AS UNSIGNED) \
         WHERE ab.user_id = {uid} \
           AND ({status_int} = 0 OR ab.status = {status_int}) \
           AND ({date_clean} = '' OR ab.date = {date_clean2}) \
           AND ({q_clean} = '' OR ab.name LIKE {q_like} OR COALESCE(ab.phone, c.contact_number, '') LIKE {q_like2} OR COALESCE(ab.tracking_code, '') LIKE {q_like3} OR COALESCE(ab.serial_number, '') LIKE {q_like4}) \
         ORDER BY ab.id DESC LIMIT 300"
    )
    .select_as::<AppointmentListRow>()
    .await
}

/// `GET /user/appointments`
pub async fn appointments_index(
    session: Session,
    site: Section<Site>,
    Query(query): Query<AppointmentsFilterQuery>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();

    let status_f = query.status.as_deref().unwrap_or("all").trim().to_string();
    let date_f = normalize_digits(query.date.as_deref().unwrap_or("").trim());
    let q_f = query.q.as_deref().unwrap_or("").trim().to_string();

    let kpi = db::query!(
        "SELECT COUNT(*) AS total, \
                COALESCE(SUM(CASE WHEN status = 1 THEN 1 ELSE 0 END), 0) AS pending, \
                COALESCE(SUM(CASE WHEN status = 2 THEN 1 ELSE 0 END), 0) AS approved, \
                COALESCE(SUM(CASE WHEN status = 3 THEN 1 ELSE 0 END), 0) AS completed, \
                COALESCE(SUM(CASE WHEN date = DATE_FORMAT(DATE_ADD(UTC_TIMESTAMP(), INTERVAL 210 MINUTE), '%Y-%m-%d') THEN 1 ELSE 0 END), 0) AS today_cnt \
         FROM appointment_bookings WHERE user_id = {uid}"
    )
    .select_one_as::<KpiSummaryRow>()
    .await?
    .unwrap_or(KpiSummaryRow {
        total: 0,
        pending: 0,
        approved: 0,
        completed: 0,
        today_cnt: 0,
    });

    let rows = load_filtered_appointments(uid, &status_f, &date_f, &q_f).await?;
    let mut tr_html = String::new();
    for r in &rows {
        let code = r.tracking_code.as_deref().filter(|s| !s.is_empty()).unwrap_or("—");
        let serial = r.serial_number.as_deref().filter(|s| !s.is_empty()).unwrap_or("—");
        let iso_date = r.date.as_deref().unwrap_or("");
        let jalali = format_jalali_iso(iso_date).unwrap_or_default();
        let date_cell = if jalali.is_empty() {
            esc(iso_date)
        } else {
            format!("{}<br><small style=\"color:var(--muted)\">{}</small>", esc(&jalali), esc(iso_date))
        };
        let status_badge = match r.status {
            1 => format!("<span class=\"badge badge-warn\">{}</span>", if rtl { "در انتظار" } else { "Pending" }),
            2 => format!("<span class=\"badge badge-ok\">{}</span>", if rtl { "تایید شده" } else { "Approved" }),
            3 => format!("<span class=\"badge badge-ok\">{}</span>", if rtl { "تکمیل شده" } else { "Completed" }),
            _ => format!("<span class=\"badge badge-err\">{}</span>", if rtl { "لغو شده" } else { "Cancelled" }),
        };
        let is_paid = r.payment_status == 2;
        let pay_badge = if is_paid {
            format!("<span class=\"badge badge-ok\">{}</span>", if rtl { "پرداخت شده" } else { "Paid" })
        } else {
            format!("<span class=\"badge badge-warn\">{}</span>", if rtl { "پرداخت نشده" } else { "Unpaid" })
        };
        let next_pay = if is_paid { 1 } else { 2 };
        let pay_btn_lbl = if is_paid {
            if rtl { "تغییر به پرداخت‌نشده" } else { "Mark Unpaid" }
        } else if rtl {
            "ثبت پرداخت"
        } else {
            "Mark Paid"
        };

        let fee = format!(
            "{} {}",
            esc(r.total_amount.as_deref().unwrap_or("0")),
            esc(r.currency.as_deref().unwrap_or(""))
        );
        let srv = r.service_name.as_deref().filter(|s| !s.is_empty()).unwrap_or("—");
        let notes = r.notes.as_deref().filter(|s| !s.is_empty()).unwrap_or("—");

        tr_html.push_str(&format!(
            "<tr>\
               <td><a href=\"/user/appointment/{id}\" style=\"color:var(--accent);text-decoration:none\"><strong dir=\"ltr\">{code}</strong></a><br><small style=\"color:var(--muted)\">#{serial}</small></td>\
               <td><strong>{cname}</strong><br><small dir=\"ltr\">{phone}</small></td>\
               <td>{srv}</td>\
               <td>{date_cell}<div dir=\"ltr\" style=\"font-weight:600;margin-top:2px\">{slot}</div></td>\
               <td><div>{fee}</div>{pay_badge}<form method=\"post\" action=\"/user/appointments/{id}/payment\" style=\"margin-top:4px\"><input type=\"hidden\" name=\"_token\" value=\"{csrf}\"><input type=\"hidden\" name=\"payment_status\" value=\"{next_pay}\"><button class=\"btn btn-outline\" style=\"padding:3px 8px;font-size:11.5px\" type=\"submit\">{pay_btn_lbl}</button></form></td>\
               <td>{status_badge}<div style=\"display:flex;gap:4px;flex-wrap:wrap;margin-top:6px\">\
                 <a class=\"btn btn-outline\" style=\"padding:4px 8px;font-size:11.5px\" href=\"/user/appointment/{id}\">{detail_lbl}</a>\
                 <form method=\"post\" action=\"/user/appointments/{id}/status\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{csrf}\"><input type=\"hidden\" name=\"status\" value=\"2\"><button class=\"btn\" style=\"padding:4px 8px;font-size:11.5px\" type=\"submit\">{approve_lbl}</button></form>\
                 <form method=\"post\" action=\"/user/appointments/{id}/status\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{csrf}\"><input type=\"hidden\" name=\"status\" value=\"3\"><button class=\"btn btn-outline\" style=\"padding:4px 8px;font-size:11.5px\" type=\"submit\">{done_lbl}</button></form>\
                 <form method=\"post\" action=\"/user/appointments/{id}/status\" style=\"display:inline\"><input type=\"hidden\" name=\"_token\" value=\"{csrf}\"><input type=\"hidden\" name=\"status\" value=\"4\"><button class=\"btn btn-outline\" style=\"padding:4px 8px;font-size:11.5px;color:#b91c1c\" type=\"submit\">{cancel_lbl}</button></form>\
               </div></td>\
               <td style=\"max-width:180px;font-size:12.5px;color:var(--muted)\">{notes}</td>\
             </tr>",
            code = esc(code),
            serial = esc(serial),
            cname = esc(r.name.as_deref().unwrap_or("—")),
            phone = esc(r.phone.as_deref().unwrap_or("—")),
            srv = esc(srv),
            date_cell = date_cell,
            slot = esc(r.time.as_deref().unwrap_or("—")),
            fee = fee,
            pay_badge = pay_badge,
            id = r.id,
            csrf = esc(&csrf),
            next_pay = next_pay,
            pay_btn_lbl = esc(pay_btn_lbl),
            status_badge = status_badge,
            detail_lbl = if rtl { "جزئیات" } else { "Details" },
            approve_lbl = if rtl { "تایید" } else { "Approve" },
            done_lbl = if rtl { "تکمیل" } else { "Complete" },
            cancel_lbl = if rtl { "لغو" } else { "Cancel" },
            notes = esc(notes),
        ));
    }
    if tr_html.is_empty() {
        tr_html.push_str(&format!(
            "<tr><td colspan=\"7\">{}</td></tr>",
            if rtl { "نوبتی مطابق فیلترهای انتخاب‌شده یافت نشد." } else { "No appointments found." }
        ));
    }

    let export_href = format!(
        "/user/appointments/export?status={}&date={}&q={}",
        helpers::urlencode(&status_f),
        helpers::urlencode(&date_f),
        helpers::urlencode(&q_f),
    );
    let public_book_link = u
        .username
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|un| format!("/{un}/appointment"))
        .unwrap_or_else(|| "/".to_string());

    let fmt_k = |n: i64| if rtl { to_persian_digits(&n.to_string()) } else { n.to_string() };
    let sel = |v: &str| if status_f == v { " selected" } else { "" };

    let body = format!(
        r#"<div class="grid">
  <div class="card" style="margin:0"><div class="stat-label">{k_total}</div><div class="stat-val">{v_total}</div></div>
  <div class="card" style="margin:0"><div class="stat-label">{k_today}</div><div class="stat-val">{v_today}</div></div>
  <div class="card" style="margin:0"><div class="stat-label">{k_pend}</div><div class="stat-val">{v_pend}</div></div>
  <div class="card" style="margin:0"><div class="stat-label">{k_appr}</div><div class="stat-val">{v_appr}</div></div>
  <div class="card" style="margin:0"><div class="stat-label">{k_comp}</div><div class="stat-val">{v_comp}</div></div>
</div>
<div class="card">
  <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:10px;margin-bottom:14px">
    <div style="display:flex;gap:8px;flex-wrap:wrap">
      <a class="btn btn-outline" href="/user/time-slots">{slots_lbl}</a>
      <a class="btn btn-outline" href="/user/appointment-settings">{settings_lbl}</a>
      <a class="btn btn-outline" href="{public_book_link}" target="_blank">{preview_lbl}</a>
    </div>
    <a class="btn" href="{export_href}">{csv_lbl}</a>
  </div>
  <form method="get" action="/user/appointments" class="form-grid" style="align-items:end">
    <div class="field" style="margin:0"><label>{st_lbl}</label>
      <select name="status">
        <option value="all"{s_all}>{opt_all}</option>
        <option value="1"{s_1}>{opt_1}</option>
        <option value="2"{s_2}>{opt_2}</option>
        <option value="3"{s_3}>{opt_3}</option>
        <option value="4"{s_4}>{opt_4}</option>
      </select>
    </div>
    <div class="field" style="margin:0"><label>{dt_lbl}</label><input type="date" name="date" value="{date_f}"></div>
    <div class="field" style="margin:0"><label>{q_lbl}</label><input name="q" value="{q_f}" placeholder="{q_ph}"></div>
    <div style="display:flex;gap:8px">
      <button class="btn" type="submit">{filter_lbl}</button>
      <a class="btn btn-outline" href="/user/appointments">{reset_lbl}</a>
    </div>
  </form>
</div>
<div class="card"><div class="table-wrap"><table>
  <thead><tr><th>{th_code}</th><th>{th_cust}</th><th>{th_srv}</th><th>{th_slot}</th><th>{th_pay}</th><th>{th_st}</th><th>{th_notes}</th></tr></thead>
  <tbody>{tr_html}</tbody>
</table></div></div>"#,
        k_total = if rtl { "کل نوبت‌ها" } else { "Total Bookings" },
        v_total = fmt_k(kpi.total),
        k_today = if rtl { "نوبت‌های امروز" } else { "Today (Tehran)" },
        v_today = fmt_k(kpi.today_cnt),
        k_pend = if rtl { "در انتظار تایید" } else { "Pending" },
        v_pend = fmt_k(kpi.pending),
        k_appr = if rtl { "تایید شده" } else { "Approved" },
        v_appr = fmt_k(kpi.approved),
        k_comp = if rtl { "تکمیل شده" } else { "Completed" },
        v_comp = fmt_k(kpi.completed),
        slots_lbl = if rtl { "مدیریت بازه‌های زمانی" } else { "Time Slots" },
        settings_lbl = if rtl { "تنظیمات و خدمات" } else { "Settings & Services" },
        preview_lbl = if rtl { "صفحه رزرو عمومی" } else { "Public Booking Page" },
        public_book_link = esc(&public_book_link),
        export_href = esc(&export_href),
        csv_lbl = if rtl { "خروجی CSV" } else { "Export CSV" },
        st_lbl = if rtl { "وضعیت" } else { "Status" },
        s_all = sel("all"),
        s_1 = sel("1"),
        s_2 = sel("2"),
        s_3 = sel("3"),
        s_4 = sel("4"),
        opt_all = if rtl { "همه" } else { "All" },
        opt_1 = if rtl { "در انتظار تایید" } else { "Pending" },
        opt_2 = if rtl { "تایید شده" } else { "Approved" },
        opt_3 = if rtl { "تکمیل شده" } else { "Completed" },
        opt_4 = if rtl { "لغو شده" } else { "Cancelled" },
        dt_lbl = if rtl { "تاریخ" } else { "Date" },
        date_f = esc(&date_f),
        q_lbl = if rtl { "جستجو" } else { "Search" },
        q_f = esc(&q_f),
        q_ph = if rtl { "نام، موبایل یا کد پیگیری" } else { "Name, phone, code, serial" },
        filter_lbl = if rtl { "اعمال فیلتر" } else { "Filter" },
        reset_lbl = if rtl { "پاک کردن" } else { "Reset" },
        th_code = if rtl { "کد پیگیری / نوبت" } else { "Tracking / Serial" },
        th_cust = if rtl { "مراجعه‌کننده" } else { "Customer" },
        th_srv = if rtl { "خدمت" } else { "Service" },
        th_slot = if rtl { "تاریخ و ساعت" } else { "Date & Slot" },
        th_pay = if rtl { "هزینه و پرداخت" } else { "Fee & Payment" },
        th_st = if rtl { "وضعیت و عملیات" } else { "Status & Actions" },
        th_notes = if rtl { "یادداشت" } else { "Notes" },
        tr_html = tr_html,
    );

    let nav = user_nav("appointments", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "مدیریت نوبت‌ها" } else { "Appointments" },
        brand: &brand,
        user_name: &user_display(&u),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `GET /user/appointments/export` — CSV download with formula-injection protection.
pub async fn appointments_export(
    session: Session,
    site: Section<Site>,
    Query(query): Query<AppointmentsFilterQuery>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let status_f = query.status.as_deref().unwrap_or("all").trim().to_string();
    let date_f = normalize_digits(query.date.as_deref().unwrap_or("").trim());
    let q_f = query.q.as_deref().unwrap_or("").trim().to_string();

    let rows = load_filtered_appointments(uid, &status_f, &date_f, &q_f).await?;
    let mut csv = String::from("\u{FEFF}tracking_code,serial_number,name,phone,email,service,date_iso,date_jalali,slot,amount,currency,payment_status,status,notes\r\n");
    for r in rows {
        let iso = r.date.as_deref().unwrap_or("");
        let jalali = format_jalali_iso(iso).unwrap_or_default();
        let st_lbl = match r.status {
            1 => "Pending",
            2 => "Approved",
            3 => "Completed",
            _ => "Cancelled",
        };
        let pay_lbl = if r.payment_status == 2 { "Paid" } else { "Unpaid" };
        let cells = [
            csv_safe_cell(r.tracking_code.as_deref().unwrap_or("")),
            csv_safe_cell(r.serial_number.as_deref().unwrap_or("")),
            csv_safe_cell(r.name.as_deref().unwrap_or("")),
            csv_safe_cell(r.phone.as_deref().unwrap_or("")),
            csv_safe_cell(r.email.as_deref().unwrap_or("")),
            csv_safe_cell(r.service_name.as_deref().unwrap_or("")),
            csv_safe_cell(iso),
            csv_safe_cell(&jalali),
            csv_safe_cell(r.time.as_deref().unwrap_or("")),
            csv_safe_cell(r.total_amount.as_deref().unwrap_or("0")),
            csv_safe_cell(r.currency.as_deref().unwrap_or("")),
            csv_safe_cell(pay_lbl),
            csv_safe_cell(st_lbl),
            csv_safe_cell(r.notes.as_deref().unwrap_or("")),
        ];
        csv.push_str(&cells.join(","));
        csv.push_str("\r\n");
    }

    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"appointments.csv\""),
        ],
        csv,
    )
        .into_response())
}

/// `POST /user/appointments/{id}/status`
pub async fn appointments_status(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let status: i64 = f
        .get("status")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1)
        .clamp(1, 4);
    db::query!(
        "UPDATE appointment_bookings SET status = {status}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Appointment status updated.");
    Ok(Redirect::to("/user/appointments").into_response())
}

/// `POST /user/appointments/{id}/payment`
pub async fn appointments_payment(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let pay_status: i64 = match f.get("payment_status").and_then(|s| s.trim().parse::<i64>().ok()) {
        Some(2) => 2,
        _ => 1,
    };

    if pay_status == 2 {
        db::query!(
            "UPDATE appointment_bookings \
             SET payment_status = 2, due_amount = NULL, \
                 amount = LEAST(COALESCE(CAST(NULLIF(total_amount, '') AS DECIMAL(12,2)), amount, 0), 999999.99), \
                 updated_at = NOW() \
             WHERE id = {id} AND user_id = {uid}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "UPDATE appointment_bookings \
             SET payment_status = 1, amount = 0, \
                 due_amount = LEAST(COALESCE(CAST(NULLIF(total_amount, '') AS DECIMAL(12,2)), 0), 999999.99), \
                 updated_at = NOW() \
             WHERE id = {id} AND user_id = {uid}"
        )
        .update()
        .await?;
    }
    session.flash("success", "Payment status updated.");
    Ok(Redirect::to("/user/appointments").into_response())
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AppointmentDetailRow {
    id: i64,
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
    status: i64,
    payment_status: i64,
    created_at: Option<String>,
    updated_at: Option<String>,
}

/// `GET /user/appointment/{id}` — Provider Appointment Details & Reschedule view.
pub async fn appointment_detail(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();

    let row = db::query!(
        "SELECT ab.id, ab.serial_number, ab.tracking_code, ab.name, \
                COALESCE(NULLIF(ab.phone, ''), c.contact_number, '') AS phone, \
                ab.email, CAST(ab.date AS CHAR) AS date, ab.time, \
                COALESCE(NULLIF(ab.service_name, ''), cat.name, '') AS service_name, \
                COALESCE(ab.duration_minutes, 30) AS duration_minutes, \
                CAST(ab.total_amount AS CHAR) AS total_amount, \
                CAST(ab.due_amount AS CHAR) AS due_amount, \
                ab.currency, \
                COALESCE(NULLIF(CAST(ab.notes AS CHAR), ''), CAST(ab.details AS CHAR), '') AS notes, \
                ab.cancel_reason, COALESCE(ab.status, 1) AS status, ab.payment_status, \
                DATE_FORMAT(ab.created_at, '%Y-%m-%d %H:%i') AS created_at, \
                DATE_FORMAT(ab.updated_at, '%Y-%m-%d %H:%i') AS updated_at \
         FROM appointment_bookings ab \
         LEFT JOIN customers c ON c.id = ab.customer_id \
         LEFT JOIN categories cat ON cat.id = CAST(NULLIF(ab.category_id, '') AS UNSIGNED) \
         WHERE ab.id = {id} AND ab.user_id = {uid} LIMIT 1"
    )
    .select_one_as::<AppointmentDetailRow>()
    .await?;
    let Some(b) = row else {
        return Err(laravel::abort(404));
    };

    let mut slots = db::query!(
        "SELECT id, day, start, end, max_booking FROM user_time_slots WHERE user_id = {uid} ORDER BY start ASC, id ASC"
    )
    .select_as::<TimeSlotRow>()
    .await
    .unwrap_or_default();
    slots.sort_by_key(|s| (weekday_rank(s.day.as_deref().unwrap_or("")), s.start.clone().unwrap_or_default(), s.id));

    let mut slot_opts = String::new();
    for s in &slots {
        let day_en = s.day.as_deref().unwrap_or("");
        let st = s.start.as_deref().unwrap_or("");
        let en = s.end.as_deref().unwrap_or("");
        let cap = effective_capacity(s.max_booking);
        let label = format!("{day_en}: {st} - {en} (cap {cap})");
        slot_opts.push_str(&format!("<option value=\"{}\">{}</option>", s.id, esc(&label)));
    }

    let code = b.tracking_code.as_deref().filter(|s| !s.is_empty()).unwrap_or("—");
    let serial = b.serial_number.as_deref().filter(|s| !s.is_empty()).unwrap_or("—");
    let iso_date = b.date.as_deref().unwrap_or("");
    let jalali = format_jalali_long_fa(iso_date).unwrap_or_default();
    let date_display = if jalali.is_empty() {
        iso_date.to_string()
    } else {
        format!("{jalali} ({iso_date})")
    };

    let status_badge = match b.status {
        1 => format!("<span class=\"badge badge-warn\">{}</span>", if rtl { "در انتظار تایید" } else { "Pending" }),
        2 => format!("<span class=\"badge badge-ok\">{}</span>", if rtl { "تایید شده" } else { "Approved" }),
        3 => format!("<span class=\"badge badge-ok\">{}</span>", if rtl { "تکمیل شده" } else { "Completed" }),
        _ => format!("<span class=\"badge badge-err\">{}</span>", if rtl { "لغو شده" } else { "Cancelled" }),
    };
    let pay_badge = if b.payment_status == 2 {
        format!("<span class=\"badge badge-ok\">{}</span>", if rtl { "پرداخت شده" } else { "Paid" })
    } else {
        format!("<span class=\"badge badge-warn\">{}</span>", if rtl { "پرداخت نشده" } else { "Unpaid" })
    };

    let ics_link = match (u.username.as_deref().filter(|s| !s.is_empty()), b.tracking_code.as_deref().filter(|s| !s.is_empty())) {
        (Some(un), Some(tc)) => format!(
            "<a class=\"btn btn-outline\" href=\"/{}/appointment/ics/{}\">{}</a>",
            esc(un),
            esc(tc),
            if rtl { "دانلود تقویم (.ics)" } else { "Download .ics" }
        ),
        _ => String::new(),
    };

    let resched_card = if slots.is_empty() {
        format!(
            "<div class=\"card\"><p>{}</p></div>",
            if rtl { "برای جابجایی نوبت، ابتدا بازه زمانی تعریف کنید." } else { "Configure time slots first to reschedule." }
        )
    } else {
        format!(
            r#"<div class="card">
  <h3 style="margin-top:0">{resched_h}</h3>
  <form method="post" action="/user/appointment/reschedule/{id}">
    <input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>{new_dt_lbl}</label><input type="date" name="date" value="{iso_date}" required></div>
      <div class="field"><label>{new_sl_lbl}</label><select name="slot_id" required>{slot_opts}</select></div>
    </div>
    <button class="btn" type="submit">{resched_btn}</button>
  </form>
</div>"#,
            resched_h = if rtl { "تغییر زمان نوبت (Reschedule)" } else { "Reschedule Appointment" },
            id = b.id,
            csrf = esc(&csrf),
            new_dt_lbl = if rtl { "تاریخ جدید *" } else { "New Date *" },
            iso_date = esc(iso_date),
            new_sl_lbl = if rtl { "بازه زمانی جدید (مطابق روز هفته) *" } else { "New Time Slot (must match weekday) *" },
            slot_opts = slot_opts,
            resched_btn = if rtl { "ذخیره زمان جدید" } else { "Save New Schedule" },
        )
    };

    let body = format!(
        r#"<div class="card">
  <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:10px;margin-bottom:14px">
    <div>
      <a class="btn btn-outline" href="/user/appointments">{back_lbl}</a>
      {ics_link}
    </div>
    <div style="display:flex;gap:8px;align-items:center">{status_badge}{pay_badge}</div>
  </div>
  <h2 style="margin:0 0 14px">{hdr_lbl} <span dir="ltr">{code}</span> (#{serial})</h2>
  <div class="form-grid">
    <div><strong>{k_name}:</strong> {v_name}</div>
    <div><strong>{k_phone}:</strong> <span dir="ltr">{v_phone}</span></div>
    <div><strong>{k_email}:</strong> <span dir="ltr">{v_email}</span></div>
    <div><strong>{k_srv}:</strong> {v_srv} ({dur} min)</div>
    <div><strong>{k_date}:</strong> {v_date}</div>
    <div><strong>{k_slot}:</strong> <span dir="ltr">{v_slot}</span></div>
    <div><strong>{k_fee}:</strong> {v_fee} {v_cur}</div>
    <div><strong>{k_created}:</strong> <span dir="ltr">{v_created}</span></div>
  </div>
  <p style="margin-top:12px"><strong>{k_notes}:</strong> {v_notes}</p>
  {cancel_p}
  <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:14px">
    <form method="post" action="/user/appointments/{id}/status" style="display:inline"><input type="hidden" name="_token" value="{csrf}"><input type="hidden" name="status" value="2"><button class="btn" type="submit">{approve_lbl}</button></form>
    <form method="post" action="/user/appointments/{id}/status" style="display:inline"><input type="hidden" name="_token" value="{csrf}"><input type="hidden" name="status" value="3"><button class="btn btn-outline" type="submit">{done_lbl}</button></form>
    <form method="post" action="/user/appointments/{id}/status" style="display:inline"><input type="hidden" name="_token" value="{csrf}"><input type="hidden" name="status" value="4"><button class="btn btn-outline" style="color:#b91c1c" type="submit">{cancel_lbl}</button></form>
  </div>
</div>
{resched_card}"#,
        back_lbl = if rtl { "← بازگشت به نوبت‌ها" } else { "← Back to Appointments" },
        ics_link = ics_link,
        status_badge = status_badge,
        pay_badge = pay_badge,
        hdr_lbl = if rtl { "جزئیات نوبت" } else { "Appointment" },
        code = esc(code),
        serial = esc(serial),
        k_name = if rtl { "نام" } else { "Customer" },
        v_name = esc(b.name.as_deref().unwrap_or("—")),
        k_phone = if rtl { "موبایل" } else { "Phone" },
        v_phone = esc(b.phone.as_deref().unwrap_or("—")),
        k_email = if rtl { "ایمیل" } else { "Email" },
        v_email = esc(b.email.as_deref().unwrap_or("—")),
        k_srv = if rtl { "خدمت" } else { "Service" },
        v_srv = esc(b.service_name.as_deref().filter(|s| !s.is_empty()).unwrap_or("—")),
        dur = b.duration_minutes,
        k_date = if rtl { "تاریخ" } else { "Date" },
        v_date = esc(&date_display),
        k_slot = if rtl { "ساعت" } else { "Time Slot" },
        v_slot = esc(b.time.as_deref().unwrap_or("—")),
        k_fee = if rtl { "مبلغ" } else { "Amount" },
        v_fee = esc(b.total_amount.as_deref().unwrap_or("0")),
        v_cur = esc(b.currency.as_deref().unwrap_or("")),
        k_created = if rtl { "تاریخ ثبت" } else { "Created" },
        v_created = esc(b.created_at.as_deref().unwrap_or("—")),
        k_notes = if rtl { "یادداشت" } else { "Notes" },
        v_notes = esc(b.notes.as_deref().filter(|s| !s.is_empty()).unwrap_or("—")),
        cancel_p = b.cancel_reason.as_deref().filter(|s| !s.trim().is_empty()).map(|r| format!("<p><strong>{}:</strong> {}</p>", if rtl { "دلیل لغو" } else { "Cancel Reason" }, esc(r))).unwrap_or_default(),
        id = b.id,
        csrf = esc(&csrf),
        approve_lbl = if rtl { "تایید" } else { "Approve" },
        done_lbl = if rtl { "تکمیل" } else { "Complete" },
        cancel_lbl = if rtl { "لغو" } else { "Cancel" },
        resched_card = resched_card,
    );

    let nav = user_nav("appointments", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "جزئیات نوبت" } else { "Appointment Details" },
        brand: &brand,
        user_name: &user_display(&u),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /user/appointment/reschedule/{id}` — Reschedule booking with weekday & capacity check.
pub async fn appointment_reschedule(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let owns = db::query!("SELECT id FROM appointment_bookings WHERE id = {id} AND user_id = {uid} LIMIT 1")
        .scalar::<i64>()
        .await?;
    if owns.is_none() {
        return Err(laravel::abort(404));
    }

    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let date = normalize_digits(f.get("date").map(|s| s.trim()).unwrap_or(""));
    let slot_id: i64 = f
        .get("slot_id")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(0);
    let back_url = format!("/user/appointment/{id}");

    if !is_valid_iso_date(&date) || slot_id <= 0 {
        session.flash("error", "Valid date (YYYY-MM-DD) and time slot are required.");
        return Ok(Redirect::to(&back_url).into_response());
    }
    let Some(wd) = english_weekday_from_iso(&date) else {
        session.flash("error", "Invalid date.");
        return Ok(Redirect::to(&back_url).into_response());
    };
    let wd_low = wd.to_lowercase();

    enum ReschedOutcome {
        Ok,
        Err(&'static str),
    }

    let outcome = db::transaction(async |tx| -> laravel::Result<ReschedOutcome> {
        let is_hol = db::query!(
            tx,
            "SELECT COUNT(*) FROM user_holidays WHERE user_id = {uid} AND date = {date}"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0) > 0;
        if is_hol {
            return Ok(ReschedOutcome::Err("Selected date is marked as a holiday."));
        }
        let is_wknd = db::query!(
            tx,
            "SELECT weekend FROM user_days WHERE user_id = {uid} AND LOWER(day) = {wd_low} LIMIT 1"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0) == 1;
        if is_wknd {
            return Ok(ReschedOutcome::Err("Selected weekday is closed (weekend)."));
        }

        let slot = db::query!(
            tx,
            "SELECT id, day, start, end, max_booking FROM user_time_slots WHERE id = {slot_id} AND user_id = {uid} LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<TimeSlotRow>()
        .await?;
        let Some(slot) = slot else {
            return Ok(ReschedOutcome::Err("Time slot not found."));
        };
        if slot.day.as_deref().unwrap_or("").trim().to_lowercase() != wd_low {
            return Ok(ReschedOutcome::Err("Selected time slot does not belong to that weekday."));
        }
        let slot_label = format!(
            "{} - {}",
            slot.start.as_deref().unwrap_or(""),
            slot.end.as_deref().unwrap_or("")
        );
        let taken = db::query!(
            tx,
            "SELECT COUNT(*) FROM appointment_bookings \
             WHERE user_id = {uid} AND date = {date} AND time = {slot_label} AND status IN (1, 2, 3) AND id <> {id}"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        if taken >= effective_capacity(slot.max_booking) {
            return Ok(ReschedOutcome::Err("Target slot is already at full capacity."));
        }
        db::query!(
            tx,
            "UPDATE appointment_bookings SET date = {date}, time = {slot_label}, updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
        )
        .update()
        .await?;
        Ok(ReschedOutcome::Ok)
    })
    .await?;

    match outcome {
        ReschedOutcome::Ok => session.flash("success", "Appointment rescheduled."),
        ReschedOutcome::Err(msg) => session.flash("error", msg),
    }
    Ok(Redirect::to(&back_url).into_response())
}

/// Pure overlap predicate for half-open `[start, end)` minute intervals.
pub fn ranges_overlap(a_start: i64, a_end: i64, b_start: i64, b_end: i64) -> bool {
    a_start < b_end && a_end > b_start
}

/// `GET /user/time-slots`
pub async fn time_slots_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();

    let mut slots = db::query!(
        "SELECT id, day, start, end, max_booking FROM user_time_slots WHERE user_id = {uid} ORDER BY start ASC, id ASC"
    )
    .select_as::<TimeSlotRow>()
    .await?;

    slots.sort_by_key(|s| {
        (
            weekday_rank(s.day.as_deref().unwrap_or("")),
            s.start.clone().unwrap_or_default(),
            s.id,
        )
    });

    let mut grouped: HashMap<&'static str, Vec<&TimeSlotRow>> = HashMap::new();
    for s in &slots {
        if let Some(wd) = canonical_weekday(s.day.as_deref().unwrap_or("")) {
            grouped.entry(wd).or_default().push(s);
        }
    }

    let mut day_opts = String::new();
    for wd in IRAN_WEEK_ORDER {
        let lbl = if rtl {
            format!("{} ({})", persian_weekday(wd), wd)
        } else {
            format!("{} ({})", wd, persian_weekday(wd))
        };
        day_opts.push_str(&format!("<option value=\"{wd}\">{}</option>", esc(&lbl)));
    }

    let mut groups_html = String::new();
    for wd in IRAN_WEEK_ORDER {
        let list = grouped.get(wd).map(|v| v.as_slice()).unwrap_or(&[]);
        let mut items = String::new();
        for s in list {
            let cap = effective_capacity(s.max_booking);
            let cap_lbl = if rtl {
                format!("ظرفیت: {}", to_persian_digits(&cap.to_string()))
            } else {
                format!("Cap: {cap}")
            };
            items.push_str(&format!(
                "<div style=\"display:inline-flex;flex-wrap:wrap;align-items:center;gap:8px;padding:7px 11px;border:1px solid var(--border);border-radius:10px;background:#f8fafc\">\
                   <span dir=\"ltr\" style=\"font-weight:700\">{} - {}</span>\
                   <span class=\"badge badge-ok\">{cap_lbl}</span>\
                   <details style=\"display:inline-block\">\
                     <summary style=\"cursor:pointer;font-size:11.5px;font-weight:600;color:var(--accent)\">{edit_lbl}</summary>\
                     <form method=\"post\" action=\"/user/time-slots/update/{sid}\" style=\"display:flex;flex-wrap:wrap;gap:6px;margin-top:6px;align-items:center\">\
                       <input type=\"hidden\" name=\"_token\" value=\"{csrf}\">\
                       <input type=\"hidden\" name=\"day\" value=\"{wd_val}\">\
                       <input type=\"time\" name=\"start\" value=\"{st_val}\" required style=\"padding:3px 6px\">\
                       <input type=\"time\" name=\"end\" value=\"{en_val}\" required style=\"padding:3px 6px\">\
                       <input type=\"number\" name=\"max_booking\" value=\"{cap}\" min=\"1\" max=\"500\" style=\"width:62px;padding:3px 6px\" required>\
                       <button type=\"submit\" class=\"btn\" style=\"padding:3px 8px;font-size:11.5px\">{save_lbl}</button>\
                     </form>\
                   </details>\
                   <form method=\"post\" action=\"/user/time-slots/{sid}/delete\" style=\"display:inline\">\
                     <input type=\"hidden\" name=\"_token\" value=\"{csrf}\">\
                     <button type=\"submit\" class=\"btn btn-outline\" style=\"padding:2px 8px;font-size:11.5px;color:#b91c1c\">{del_lbl}</button>\
                   </form>\
                 </div>",
                esc(s.start.as_deref().unwrap_or("")),
                esc(s.end.as_deref().unwrap_or("")),
                sid = s.id,
                csrf = esc(&csrf),
                wd_val = esc(wd),
                st_val = esc(s.start.as_deref().unwrap_or("09:00")),
                en_val = esc(s.end.as_deref().unwrap_or("09:30")),
                cap = cap,
                edit_lbl = if rtl { "ویرایش" } else { "Edit" },
                save_lbl = if rtl { "ذخیره" } else { "Save" },
                del_lbl = if rtl { "حذف" } else { "Delete" },
            ));
        }
        if items.is_empty() {
            items = format!(
                "<span style=\"color:var(--muted);font-size:13px\">{}</span>",
                if rtl { "بازه‌ای ثبت نشده است." } else { "No slots configured." }
            );
        }
        groups_html.push_str(&format!(
            "<div style=\"padding:12px 0;border-bottom:1px solid var(--border)\">\
               <div style=\"font-weight:700;margin-bottom:8px\">{} <small style=\"color:var(--muted);font-weight:500\">({})</small></div>\
               <div style=\"display:flex;flex-wrap:wrap;gap:8px\">{items}</div>\
             </div>",
            esc(persian_weekday(wd)),
            esc(wd),
        ));
    }

    let body = format!(
        r#"<div class="form-grid">
  <div class="card">
    <h3 style="margin-top:0">{bulk_title}</h3>
    <form method="post" action="/user/time-slots/generate"><input type="hidden" name="_token" value="{csrf}">
      <div class="field"><label>{day_lbl}</label><select name="day">{day_opts}</select></div>
      <div class="form-grid">
        <div class="field"><label>{start_lbl}</label><input type="time" name="start" value="09:00" required></div>
        <div class="field"><label>{end_lbl}</label><input type="time" name="end" value="17:00" required></div>
        <div class="field"><label>{int_lbl}</label>
          <select name="interval_minutes">
            <option value="15">15 min / ۱۵ دقیقه</option>
            <option value="20">20 min / ۲۰ دقیقه</option>
            <option value="30" selected>30 min / ۳۰ دقیقه</option>
            <option value="45">45 min / ۴۵ دقیقه</option>
            <option value="60">60 min / ۶۰ دقیقه</option>
          </select>
        </div>
        <div class="field"><label>{cap_lbl}</label><input type="number" name="max_booking" value="1" min="1" max="50" required></div>
      </div>
      <button class="btn" type="submit">{bulk_btn}</button>
    </form>
  </div>
  <div class="card">
    <h3 style="margin-top:0">{add_title}</h3>
    <form method="post" action="/user/time-slots/store"><input type="hidden" name="_token" value="{csrf}">
      <div class="field"><label>{day_lbl}</label><select name="day">{day_opts}</select></div>
      <div class="form-grid">
        <div class="field"><label>{start_lbl}</label><input type="time" name="start" value="09:00" required></div>
        <div class="field"><label>{end_lbl}</label><input type="time" name="end" value="09:30" required></div>
        <div class="field"><label>{cap_lbl}</label><input type="number" name="max_booking" value="1" min="1" max="50" required></div>
      </div>
      <button class="btn btn-outline" type="submit">{add_btn}</button>
    </form>
  </div>
</div>
<div class="card">
  <h3 style="margin-top:0">{sched_title}</h3>
  {groups_html}
</div>"#,
        bulk_title = if rtl { "ساخت گروهی بازه‌های زمانی" } else { "Bulk Interval Generator" },
        day_lbl = if rtl { "روز هفته" } else { "Weekday" },
        start_lbl = if rtl { "ساعت شروع" } else { "Start Time" },
        end_lbl = if rtl { "ساعت پایان" } else { "End Time" },
        int_lbl = if rtl { "مدت هر نوبت" } else { "Interval" },
        cap_lbl = if rtl { "ظرفیت هر بازه" } else { "Capacity" },
        bulk_btn = if rtl { "تولید بازه‌ها" } else { "Generate Slots" },
        add_title = if rtl { "افزودن یک بازه تکی" } else { "Add Single Time Slot" },
        add_btn = if rtl { "افزودن بازه" } else { "Add Slot" },
        sched_title = if rtl { "برنامه هفتگی (شنبه تا جمعه)" } else { "Weekly Schedule (Saturday–Friday)" },
        csrf = esc(&csrf),
    );

    let nav = user_nav("time-slots", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "بازه‌های زمانی نوبت" } else { "Time Slots" },
        brand: &brand,
        user_name: &user_display(&u),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /user/time-slots/store`
pub async fn time_slots_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let Some(day) = f.get("day").and_then(|d| canonical_weekday(d)) else {
        session.flash("error", "Invalid weekday.");
        return Ok(Redirect::to("/user/time-slots").into_response());
    };
    let start_raw = f.get("start").map(|s| s.trim()).unwrap_or("");
    let end_raw = f.get("end").map(|s| s.trim()).unwrap_or("");
    let (Some(sm), Some(em)) = (parse_hhmm_minutes(start_raw), parse_hhmm_minutes(end_raw)) else {
        session.flash("error", "Invalid start or end time (expected HH:MM).");
        return Ok(Redirect::to("/user/time-slots").into_response());
    };
    if em <= sm {
        session.flash("error", "End time must be after start time.");
        return Ok(Redirect::to("/user/time-slots").into_response());
    }
    let start = format_minutes_hhmm(sm);
    let end = format_minutes_hhmm(em);
    let max_booking: i64 = f
        .get("max_booking")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(1)
        .clamp(1, 500);

    let day_low = day.to_lowercase();
    let existing = db::query!(
        "SELECT id, day, start, end, max_booking FROM user_time_slots WHERE user_id = {uid} AND LOWER(day) = {day_low}"
    )
    .select_as::<TimeSlotRow>()
    .await?;
    let overlaps = existing.iter().any(|s| {
        match (
            s.start.as_deref().and_then(parse_hhmm_minutes),
            s.end.as_deref().and_then(parse_hhmm_minutes),
        ) {
            (Some(ea), Some(eb)) => ranges_overlap(sm, em, ea, eb),
            _ => false,
        }
    });
    if overlaps {
        session.flash("error", "Time slot overlaps with an existing slot on this day.");
        return Ok(Redirect::to("/user/time-slots").into_response());
    }

    db::query!(
        "INSERT INTO user_time_slots (user_id, day, start, end, max_booking, created_at, updated_at) \
         VALUES ({uid}, {day}, {start}, {end}, {max_booking}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Time slot added.");
    Ok(Redirect::to("/user/time-slots").into_response())
}

/// `POST /user/time-slots/update/{id}` — Edit time slot with overlap guard.
pub async fn time_slots_update(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let owns = db::query!("SELECT id FROM user_time_slots WHERE id = {id} AND user_id = {uid} LIMIT 1")
        .scalar::<i64>()
        .await?;
    if owns.is_none() {
        session.flash("error", "Time slot not found.");
        return Ok(Redirect::to("/user/time-slots").into_response());
    }

    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let Some(day) = f.get("day").and_then(|d| canonical_weekday(d)) else {
        session.flash("error", "Invalid weekday.");
        return Ok(Redirect::to("/user/time-slots").into_response());
    };
    let start_raw = f.get("start").map(|s| s.trim()).unwrap_or("");
    let end_raw = f.get("end").map(|s| s.trim()).unwrap_or("");
    let (Some(sm), Some(em)) = (parse_hhmm_minutes(start_raw), parse_hhmm_minutes(end_raw)) else {
        session.flash("error", "Invalid start or end time (expected HH:MM).");
        return Ok(Redirect::to("/user/time-slots").into_response());
    };
    if em <= sm {
        session.flash("error", "End time must be after start time.");
        return Ok(Redirect::to("/user/time-slots").into_response());
    }
    let start = format_minutes_hhmm(sm);
    let end = format_minutes_hhmm(em);
    let max_booking: i64 = f
        .get("max_booking")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(1)
        .clamp(1, 500);

    let day_low = day.to_lowercase();
    let existing = db::query!(
        "SELECT id, day, start, end, max_booking FROM user_time_slots \
         WHERE user_id = {uid} AND LOWER(day) = {day_low} AND id <> {id}"
    )
    .select_as::<TimeSlotRow>()
    .await?;
    let overlaps = existing.iter().any(|s| {
        match (
            s.start.as_deref().and_then(parse_hhmm_minutes),
            s.end.as_deref().and_then(parse_hhmm_minutes),
        ) {
            (Some(ea), Some(eb)) => ranges_overlap(sm, em, ea, eb),
            _ => false,
        }
    });
    if overlaps {
        session.flash("error", "Updated slot overlaps with an existing slot on this day.");
        return Ok(Redirect::to("/user/time-slots").into_response());
    }

    db::query!(
        "UPDATE user_time_slots SET day = {day}, start = {start}, end = {end}, max_booking = {max_booking}, updated_at = NOW() \
         WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
    session.flash("success", "Time slot updated.");
    Ok(Redirect::to("/user/time-slots").into_response())
}

/// `POST /user/time-slots/generate` — Bulk interval generator skipping overlaps.
pub async fn time_slots_generate(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let Some(day) = f.get("day").and_then(|d| canonical_weekday(d)) else {
        session.flash("error", "Invalid weekday.");
        return Ok(Redirect::to("/user/time-slots").into_response());
    };
    let start_raw = f.get("start").map(|s| s.trim()).unwrap_or("");
    let end_raw = f.get("end").map(|s| s.trim()).unwrap_or("");
    let interval_min: i64 = f
        .get("interval_minutes")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(30);
    let max_booking: i64 = f
        .get("max_booking")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(1)
        .clamp(1, 500);

    let intervals = match generate_slot_intervals(start_raw, end_raw, interval_min) {
        Ok(v) => v,
        Err(msg) => {
            session.flash("error", msg);
            return Ok(Redirect::to("/user/time-slots").into_response());
        }
    };

    let day_low = day.to_lowercase();
    let existing = db::query!(
        "SELECT id, day, start, end, max_booking FROM user_time_slots WHERE user_id = {uid} AND LOWER(day) = {day_low}"
    )
    .select_as::<TimeSlotRow>()
    .await?;
    let existing_ranges: Vec<(i64, i64)> = existing
        .iter()
        .filter_map(|s| {
            let a = parse_hhmm_minutes(s.start.as_deref()?)?;
            let b = parse_hhmm_minutes(s.end.as_deref()?)?;
            Some((a, b))
        })
        .collect();

    let mut created = 0i64;
    for (st, en) in intervals {
        let Some(a) = parse_hhmm_minutes(&st) else { continue };
        let Some(b) = parse_hhmm_minutes(&en) else { continue };
        let overlaps = existing_ranges.iter().any(|&(ea, eb)| a < eb && b > ea);
        if overlaps {
            continue;
        }
        db::query!(
            "INSERT INTO user_time_slots (user_id, day, start, end, max_booking, created_at, updated_at) \
             VALUES ({uid}, {day}, {st}, {en}, {max_booking}, NOW(), NOW())"
        )
        .insert()
        .await?;
        created += 1;
    }

    session.flash("success", &format!("Generated {created} non-overlapping time slot(s)."));
    Ok(Redirect::to("/user/time-slots").into_response())
}

/// `POST /user/time-slots/{id}/delete`
pub async fn time_slots_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    db::query!("DELETE FROM user_time_slots WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await?;
    session.flash("success", "Time slot deleted.");
    Ok(Redirect::to("/user/time-slots").into_response())
}

/// `GET /user/appointment-settings`
pub async fn appointment_settings(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();

    let bs = db::query!(
        "SELECT id, COALESCE(appointment_enabled, 1) AS appointment_enabled, \
                CAST(appointment_price AS DOUBLE) AS appointment_price, \
                appointment_category, guest_checkout, \
                COALESCE(default_slot_duration, 30) AS default_slot_duration, \
                COALESCE(booking_window_days, 30) AS booking_window_days, \
                clinic_address, CAST(appointment_notes AS CHAR) AS appointment_notes, \
                CAST(serial_reset AS CHAR) AS serial_reset, base_currency_symbol \
         FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .select_one_as::<AppointmentSettingsRow>()
    .await?
    .unwrap_or(AppointmentSettingsRow {
        id: 0,
        appointment_enabled: 1,
        appointment_price: Some(0.0),
        appointment_category: Some(0),
        guest_checkout: Some(1),
        default_slot_duration: 30,
        booking_window_days: 30,
        clinic_address: None,
        appointment_notes: None,
        serial_reset: Some("0".to_string()),
        base_currency_symbol: Some("$".to_string()),
    });

    let cats = db::query!(
        "SELECT id, name, CAST(appointment_price AS DOUBLE) AS appointment_price, \
                COALESCE(duration_minutes, 30) AS duration_minutes, CAST(description AS CHAR) AS description \
         FROM categories WHERE user_id = {uid} ORDER BY id ASC"
    )
    .select_as::<CategoryItemRow>()
    .await?;

    let mut cat_rows = String::new();
    for c in &cats {
        cat_rows.push_str(&format!(
            "<tr><td><strong>{}</strong><br><small style=\"color:var(--muted)\">{}</small></td>\
             <td>{}</td><td>{} min</td>\
             <td><form method=\"post\" action=\"/user/appointment-categories/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\">\
             <button class=\"btn btn-outline\" type=\"submit\" style=\"color:#b91c1c\">{}</button></form></td></tr>",
            esc(c.name.as_deref().unwrap_or("")),
            esc(c.description.as_deref().unwrap_or("")),
            c.appointment_price.unwrap_or(0.0),
            c.duration_minutes,
            c.id,
            esc(&csrf),
            if rtl { "حذف" } else { "Delete" },
        ));
    }
    if cat_rows.is_empty() {
        cat_rows.push_str(&format!(
            "<tr><td colspan=\"4\">{}</td></tr>",
            if rtl { "هنوز خدمتی ثبت نشده است." } else { "No appointment services configured yet." }
        ));
    }

    let en_chk = if bs.appointment_enabled == 1 { " checked" } else { "" };
    let cat_chk = if bs.appointment_category.unwrap_or(0) == 1 { " checked" } else { "" };
    let guest_chk = if bs.guest_checkout.unwrap_or(1) == 1 { " checked" } else { "" };

    let body = format!(
        r#"<div class="card">
  <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:10px;margin-bottom:14px">
    <h3 style="margin:0">{cfg_title}</h3>
    <form method="post" action="/user/appointment-settings/reset-serial" style="display:inline">
      <input type="hidden" name="_token" value="{csrf}">
      <button class="btn btn-outline" type="submit">{reset_lbl} (#{serial_val})</button>
    </form>
  </div>
  <form method="post" action="/user/appointment-settings/update"><input type="hidden" name="_token" value="{csrf}">
    <div style="display:flex;flex-wrap:wrap;gap:18px;margin-bottom:14px">
      <label style="display:flex;align-items:center;gap:6px;font-weight:600"><input type="checkbox" name="appointment_enabled" value="1"{en_chk}> {en_lbl}</label>
      <label style="display:flex;align-items:center;gap:6px;font-weight:600"><input type="checkbox" name="appointment_category" value="1"{cat_chk}> {cat_lbl}</label>
      <label style="display:flex;align-items:center;gap:6px;font-weight:600"><input type="checkbox" name="guest_checkout" value="1"{guest_chk}> {guest_lbl}</label>
    </div>
    <div class="form-grid">
      <div class="field"><label>{price_lbl}</label><input type="number" step="0.01" min="0" name="appointment_price" value="{price_val}"></div>
      <div class="field"><label>{cur_lbl}</label><input name="base_currency_symbol" value="{cur_val}" placeholder="تومان / $"></div>
      <div class="field"><label>{dur_lbl}</label><input type="number" min="5" max="240" name="default_slot_duration" value="{dur_val}"></div>
      <div class="field"><label>{win_lbl}</label><input type="number" min="1" max="90" name="booking_window_days" value="{win_val}"></div>
    </div>
    <div class="field"><label>{addr_lbl}</label><input name="clinic_address" value="{addr_val}"></div>
    <div class="field"><label>{notes_lbl}</label><textarea name="appointment_notes" rows="3">{notes_val}</textarea></div>
    <button class="btn" type="submit">{save_lbl}</button>
  </form>
</div>
<div class="card">
  <h3 style="margin-top:0">{srv_add_title}</h3>
  <form method="post" action="/user/appointment-categories/store"><input type="hidden" name="_token" value="{csrf}">
    <div class="form-grid">
      <div class="field"><label>{srv_name_lbl}</label><input name="name" required></div>
      <div class="field"><label>{srv_price_lbl}</label><input type="number" step="0.01" min="0" name="appointment_price" value="0"></div>
      <div class="field"><label>{srv_dur_lbl}</label><input type="number" min="5" max="240" name="duration_minutes" value="30"></div>
    </div>
    <div class="field"><label>{srv_desc_lbl}</label><input name="description"></div>
    <button class="btn" type="submit">{srv_btn}</button>
  </form>
</div>
<div class="card"><div class="table-wrap"><table>
  <thead><tr><th>{th_srv}</th><th>{th_price}</th><th>{th_dur}</th><th>{th_act}</th></tr></thead>
  <tbody>{cat_rows}</tbody>
</table></div></div>"#,
        cfg_title = if rtl { "تنظیمات عمومی نوبت‌دهی" } else { "Appointment Booking Settings" },
        csrf = esc(&csrf),
        reset_lbl = if rtl { "بازنشانی شمارنده نوبت" } else { "Reset Serial Counter" },
        serial_val = esc(bs.serial_reset.as_deref().unwrap_or("0")),
        en_lbl = if rtl { "فعال‌سازی نوبت‌دهی آنلاین" } else { "Enable Online Booking" },
        cat_lbl = if rtl { "نمایش انتخاب خدمت / دسته‌بندی" } else { "Show Service Selector" },
        guest_lbl = if rtl { "امکان رزرو مهمان (ایمیل اختیاری)" } else { "Allow Guest Checkout (optional email)" },
        price_lbl = if rtl { "تعرفه پایه" } else { "Base Fee" },
        price_val = bs.appointment_price.unwrap_or(0.0),
        cur_lbl = if rtl { "واحد پول" } else { "Currency Symbol" },
        cur_val = esc(bs.base_currency_symbol.as_deref().unwrap_or("$")),
        dur_lbl = if rtl { "مدت پیش‌فرض هر نوبت (دقیقه)" } else { "Default Slot Duration (min)" },
        dur_val = bs.default_slot_duration.max(5),
        win_lbl = if rtl { "پنجره رزرو (روز)" } else { "Booking Window (days)" },
        win_val = bs.booking_window_days.clamp(1, 90),
        addr_lbl = if rtl { "نشانی مطب / سالن" } else { "Clinic / Salon Address" },
        addr_val = esc(bs.clinic_address.as_deref().unwrap_or("")),
        notes_lbl = if rtl { "توضیحات و قوانین قبل از رزرو" } else { "Booking Instructions / Notes" },
        notes_val = esc(bs.appointment_notes.as_deref().unwrap_or("")),
        save_lbl = if rtl { "ذخیره تنظیمات" } else { "Save Settings" },
        srv_add_title = if rtl { "افزودن خدمت / ویزیت" } else { "Add Service / Category" },
        srv_name_lbl = if rtl { "عنوان خدمت *" } else { "Service Name *" },
        srv_price_lbl = if rtl { "تعرفه" } else { "Fee" },
        srv_dur_lbl = if rtl { "مدت (دقیقه)" } else { "Duration (min)" },
        srv_desc_lbl = if rtl { "توضیح کوتاه" } else { "Description" },
        srv_btn = if rtl { "افزودن خدمت" } else { "Add Service" },
        th_srv = if rtl { "خدمت" } else { "Service" },
        th_price = if rtl { "تعرفه" } else { "Fee" },
        th_dur = if rtl { "مدت" } else { "Duration" },
        th_act = if rtl { "عملیات" } else { "Action" },
        cat_rows = cat_rows,
    );

    let nav = user_nav("appointment-settings", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "تنظیمات نوبت‌دهی" } else { "Booking Settings" },
        brand: &brand,
        user_name: &user_display(&u),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /user/appointment-settings/update`
pub async fn appointment_settings_update(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let enabled: i64 = if f.get("appointment_enabled").map(|s| s.as_str()) == Some("1") { 1 } else { 0 };
    let category: i64 = if f.get("appointment_category").map(|s| s.as_str()) == Some("1") { 1 } else { 0 };
    let guest: i64 = if f.get("guest_checkout").map(|s| s.as_str()) == Some("1") { 1 } else { 0 };
    let price: f64 = f
        .get("appointment_price")
        .and_then(|s| normalize_digits(s.trim()).parse::<f64>().ok())
        .unwrap_or(0.0)
        .clamp(0.0, 999_999.99);
    let dur: i64 = f
        .get("default_slot_duration")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(30)
        .clamp(5, 240);
    let window: i64 = f
        .get("booking_window_days")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(30)
        .clamp(1, 90);
    let clinic_address = f.get("clinic_address").map(|s| s.trim()).unwrap_or("");
    let notes = f.get("appointment_notes").map(|s| s.trim()).unwrap_or("");
    let currency = f
        .get("base_currency_symbol")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("$");

    let latest_id = db::query!(
        "SELECT id FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .scalar::<i64>()
    .await?;

    if let Some(bs_id) = latest_id {
        db::query!(
            "UPDATE user_basic_settings \
             SET appointment_enabled = {enabled}, appointment_category = {category}, guest_checkout = {guest}, \
                 appointment_price = {price}, default_slot_duration = {dur}, booking_window_days = {window}, \
                 clinic_address = {clinic_address}, appointment_notes = {notes}, base_currency_symbol = {currency}, \
                 updated_at = NOW() \
             WHERE id = {bs_id}"
        )
        .update()
        .await?;
    } else {
        db::query!(
            "INSERT INTO user_basic_settings \
             (user_id, appointment_enabled, appointment_category, guest_checkout, appointment_price, default_slot_duration, booking_window_days, clinic_address, appointment_notes, base_currency_symbol, created_at, updated_at) \
             VALUES ({uid}, {enabled}, {category}, {guest}, {price}, {dur}, {window}, {clinic_address}, {notes}, {currency}, NOW(), NOW())"
        )
        .insert()
        .await?;
    }

    session.flash("success", "Appointment settings saved.");
    Ok(Redirect::to("/user/appointment-settings").into_response())
}

/// `POST /user/appointment-settings/reset-serial`
pub async fn appointment_settings_reset_serial(
    session: Session,
    site: Section<Site>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let latest_id = db::query!(
        "SELECT id FROM user_basic_settings WHERE user_id = {uid} ORDER BY id DESC LIMIT 1"
    )
    .scalar::<i64>()
    .await?;
    if let Some(bs_id) = latest_id {
        db::query!("UPDATE user_basic_settings SET serial_reset = '0', updated_at = NOW() WHERE id = {bs_id}")
            .update()
            .await?;
    }
    session.flash("success", "Serial counter reset to 0.");
    Ok(Redirect::to("/user/appointment-settings").into_response())
}

/// `POST /user/appointment-categories/store`
pub async fn appointment_categories_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let name = f.get("name").map(|s| s.trim()).unwrap_or("");
    if name.is_empty() {
        session.flash("error", "Service name is required.");
        return Ok(Redirect::to("/user/appointment-settings").into_response());
    }
    let price: f64 = f
        .get("appointment_price")
        .and_then(|s| normalize_digits(s.trim()).parse::<f64>().ok())
        .unwrap_or(0.0)
        .clamp(0.0, 999_999.99);
    let dur: i64 = f
        .get("duration_minutes")
        .and_then(|s| normalize_digits(s.trim()).parse().ok())
        .unwrap_or(30)
        .clamp(5, 240);
    let desc = f.get("description").map(|s| s.trim()).unwrap_or("");

    db::query!(
        "INSERT INTO categories (user_id, name, appointment_price, duration_minutes, description, is_featured, created_at, updated_at) \
         VALUES ({uid}, {name}, {price}, {dur}, {desc}, 0, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Service added.");
    Ok(Redirect::to("/user/appointment-settings").into_response())
}

/// `POST /user/appointment-categories/{id}/delete`
pub async fn appointment_categories_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    db::query!("DELETE FROM categories WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await?;
    session.flash("success", "Service deleted.");
    Ok(Redirect::to("/user/appointment-settings").into_response())
}

/// `GET /user/holidays`
pub async fn holidays_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT id, CAST(date AS CHAR) AS date FROM user_holidays WHERE user_id = {uid} ORDER BY date DESC"
    )
    .select_as::<HolidayRow>()
    .await?;
    let mut html = String::new();
    for h in &rows {
        let iso = h.date.as_deref().unwrap_or("");
        let jalali = format_jalali_long_fa(iso).unwrap_or_default();
        let wd = persian_weekday(iso);
        html.push_str(&format!(
            "<tr><td>{} {}</td><td dir=\"ltr\">{}</td><td><form method=\"post\" action=\"/user/holidays/{}/delete\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">{}</button></form></td></tr>",
            esc(wd),
            esc(&jalali),
            esc(iso),
            h.id,
            esc(&csrf),
            if rtl { "حذف" } else { "Delete" },
        ));
    }
    if html.is_empty() {
        html.push_str(&format!(
            "<tr><td colspan=\"3\">{}</td></tr>",
            if rtl { "هیچ روز تعطیلی ثبت نشده است." } else { "No holidays configured." }
        ));
    }
    let body = format!(
        r#"<div class="card"><h3>{add_h}</h3>
<form method="post" action="/user/holidays/store"><input type="hidden" name="_token" value="{csrf}">
  <div class="field" style="max-width:280px"><label>{date_lbl}</label><input type="date" name="date" required></div>
  <button class="btn" type="submit">{add_btn}</button>
</form></div>
<div class="card"><div class="table-wrap"><table><thead><tr><th>{shamsi_th}</th><th>{iso_th}</th><th>{act_th}</th></tr></thead><tbody>{html}</tbody></table></div></div>"#,
        add_h = if rtl { "افزودن روز تعطیل" } else { "Add Holiday" },
        csrf = esc(&csrf),
        date_lbl = if rtl { "تاریخ *" } else { "Date *" },
        add_btn = if rtl { "ثبت تعطیلی" } else { "Add Holiday" },
        shamsi_th = if rtl { "تاریخ شمسی" } else { "Shamsi Date" },
        iso_th = if rtl { "تاریخ میلادی" } else { "ISO Date" },
        act_th = if rtl { "عملیات" } else { "Action" },
    );
    let nav = user_nav("holidays", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "روزهای تعطیل" } else { "Holidays" },
        brand: &brand,
        user_name: &user_display(&u),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /user/holidays/store`
pub async fn holidays_store(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let date = normalize_digits(f.get("date").map(|s| s.trim()).unwrap_or(""));
    if !is_valid_iso_date(&date) {
        session.flash("error", "Please enter a valid date (YYYY-MM-DD).");
        return Ok(Redirect::to("/user/holidays").into_response());
    }
    db::query!(
        "INSERT INTO user_holidays (user_id, date, created_at, updated_at) VALUES ({uid}, {date}, NOW(), NOW())"
    )
    .insert()
    .await?;
    session.flash("success", "Holiday added.");
    Ok(Redirect::to("/user/holidays").into_response())
}

/// `POST /user/holidays/{id}/delete`
pub async fn holidays_delete(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    db::query!("DELETE FROM user_holidays WHERE id = {id} AND user_id = {uid}")
        .delete()
        .await?;
    session.flash("success", "Holiday deleted.");
    Ok(Redirect::to("/user/holidays").into_response())
}

/// `GET /user/days`
pub async fn days_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();

    let mut rows = db::query!(
        "SELECT id, day, weekend FROM user_days WHERE user_id = {uid} ORDER BY id ASC"
    )
    .select_as::<DayRow>()
    .await?;
    if rows.is_empty() {
        for (idx, wd) in IRAN_WEEK_ORDER.iter().enumerate() {
            let wd = *wd;
            let order_i = (idx + 1) as i64;
            let _ = db::query!(
                "INSERT INTO user_days (user_id, day, weekend, `index`, created_at, updated_at) \
                 VALUES ({uid}, {wd}, 0, {order_i}, NOW(), NOW())"
            )
            .insert()
            .await;
        }
        rows = db::query!("SELECT id, day, weekend FROM user_days WHERE user_id = {uid} ORDER BY id ASC")
            .select_as::<DayRow>()
            .await?;
    }
    rows.sort_by_key(|d| weekday_rank(d.day.as_deref().unwrap_or("")));

    let slot_counts = db::query!(
        "SELECT day, COUNT(*) AS cnt FROM user_time_slots WHERE user_id = {uid} GROUP BY day"
    )
    .select_as::<DaySlotCountRow>()
    .await?;
    let mut count_map: HashMap<String, i64> = HashMap::new();
    for sc in slot_counts {
        if let Some(d) = sc.day {
            count_map.insert(d.trim().to_lowercase(), sc.cnt);
        }
    }

    let mut html = String::new();
    for d in &rows {
        let day_en = d.day.as_deref().unwrap_or("");
        let day_fa = persian_weekday(day_en);
        let cnt = *count_map.get(&day_en.trim().to_lowercase()).unwrap_or(&0);
        let badge = if d.weekend == 1 {
            format!("<span class=\"badge badge-warn\">{}</span>", if rtl { "تعطیل هفتگی" } else { "Weekend / Closed" })
        } else {
            format!("<span class=\"badge badge-ok\">{}</span>", if rtl { "باز" } else { "Open" })
        };
        html.push_str(&format!(
            "<tr><td><strong>{}</strong> <small style=\"color:var(--muted)\">({})</small></td>\
             <td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/user/days/{}/toggle\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"_token\" value=\"{}\"><button class=\"btn btn-outline\" type=\"submit\">{}</button></form></td></tr>",
            esc(day_fa),
            esc(day_en),
            if rtl { to_persian_digits(&cnt.to_string()) } else { cnt.to_string() },
            badge,
            d.id,
            esc(&csrf),
            if rtl { "تغییر وضعیت" } else { "Toggle" },
        ));
    }

    let body = format!(
        "<div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>{}</tbody></table></div></div>",
        if rtl { "روز هفته" } else { "Day" },
        if rtl { "تعداد بازه‌ها" } else { "Time Slots" },
        if rtl { "وضعیت" } else { "Status" },
        if rtl { "عملیات" } else { "Action" },
        html,
    );
    let nav = user_nav("days", rtl);
    Ok(render_panel(&PanelPage {
        title: if rtl { "روزهای کاری هفته" } else { "Weekly Days" },
        brand: &brand,
        user_name: &user_display(&u),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `POST /user/days/{id}/toggle`
pub async fn days_toggle(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let u = match require_user(&session, &site).await {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let uid = u.id;
    db::query!(
        "UPDATE user_days SET weekend = IF(weekend = 1, 0, 1), updated_at = NOW() WHERE id = {id} AND user_id = {uid}"
    )
    .update()
    .await?;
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

    #[test]
    fn effective_capacity_handles_zero_and_positive() {
        assert_eq!(effective_capacity(None), 1);
        assert_eq!(effective_capacity(Some(0)), 1);
        assert_eq!(effective_capacity(Some(5)), 5);
    }

    #[test]
    fn generate_slot_intervals_builds_clean_steps() {
        let slots = generate_slot_intervals("09:00", "11:00", 30).unwrap();
        assert_eq!(
            slots,
            vec![
                ("09:00".into(), "09:30".into()),
                ("09:30".into(), "10:00".into()),
                ("10:00".into(), "10:30".into()),
                ("10:30".into(), "11:00".into()),
            ]
        );
        assert!(generate_slot_intervals("11:00", "09:00", 30).is_err());
        assert!(generate_slot_intervals("09:00", "09:15", 30).is_err());
    }

    #[test]
    fn csv_safe_cell_blocks_formula_injection() {
        assert_eq!(csv_safe_cell("=CMD()"), "\"'=CMD()\"");
        assert_eq!(csv_safe_cell("+123"), "\"'+123\"");
        assert_eq!(csv_safe_cell("\t=1+1"), "\"'\t=1+1\"");
        assert_eq!(csv_safe_cell("\n@SUM(A1)"), "\"'\n@SUM(A1)\"");
        assert_eq!(csv_safe_cell("Hello \"World\""), "\"Hello \"\"World\"\"\"");
    }

    #[test]
    fn ranges_overlap_detects_partial_and_full_overlaps_but_allows_adjacent() {
        // Adjacent slots do not overlap
        assert!(!ranges_overlap(540, 570, 570, 600));
        assert!(!ranges_overlap(570, 600, 540, 570));
        // Partial / contained overlaps
        assert!(ranges_overlap(540, 580, 570, 600));
        assert!(ranges_overlap(540, 600, 550, 580));
        assert!(ranges_overlap(550, 580, 540, 600));
    }
}
