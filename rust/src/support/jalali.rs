//! Pure-Rust Jalali (Shamsi) calendar, Persian digit/weekday helpers,
//! and Iranian mobile number validation.

/// Days in each Gregorian month (non-leap).
const G_DAYS_IN_MONTH: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
/// Days in each Jalali month (non-leap).
const J_DAYS_IN_MONTH: [u32; 12] = [31, 31, 31, 31, 31, 31, 30, 30, 30, 30, 30, 29];

pub fn is_gregorian_leap(gy: i32) -> bool {
    (gy % 4 == 0 && gy % 100 != 0) || (gy % 400 == 0)
}

pub fn gregorian_month_days(gy: i32, gm: u32) -> u32 {
    if !(1..=12).contains(&gm) {
        return 0;
    }
    if gm == 2 && is_gregorian_leap(gy) {
        29
    } else {
        G_DAYS_IN_MONTH[(gm - 1) as usize]
    }
}

/// Exact 33-year cycle Jalali leap year rule (valid for 1244..=1472 SH and wide range).
pub fn is_jalali_leap(jy: i32) -> bool {
    let r = jy.rem_euclid(33);
    matches!(r, 1 | 5 | 9 | 13 | 17 | 22 | 26 | 30)
}

pub fn jalali_month_days(jy: i32, jm: u32) -> u32 {
    if !(1..=12).contains(&jm) {
        return 0;
    }
    if jm == 12 && is_jalali_leap(jy) {
        30
    } else {
        J_DAYS_IN_MONTH[(jm - 1) as usize]
    }
}

/// Convert Gregorian `(year, month, day)` to Jalali `(year, month, day)`.
pub fn gregorian_to_jalali(gy: i32, gm: u32, gd: u32) -> Option<(i32, u32, u32)> {
    if !(1..=12).contains(&gm) || gd == 0 || gd > gregorian_month_days(gy, gm) {
        return None;
    }
    let gy2 = gy - 1600;
    let gm2 = gm as i32 - 1;
    let gd2 = gd as i32 - 1;

    let mut g_day_no =
        365 * gy2 + (gy2 + 3) / 4 - (gy2 + 99) / 100 + (gy2 + 399) / 400;
    for i in 0..gm2 {
        g_day_no += G_DAYS_IN_MONTH[i as usize] as i32;
    }
    if gm2 > 1 && is_gregorian_leap(gy) {
        g_day_no += 1;
    }
    g_day_no += gd2;

    let mut j_day_no = g_day_no - 79;
    let j_np = j_day_no / 12053;
    j_day_no %= 12053;

    let mut jy = 979 + 33 * j_np + 4 * (j_day_no / 1461);
    j_day_no %= 1461;
    if j_day_no >= 366 {
        jy += (j_day_no - 1) / 365;
        j_day_no = (j_day_no - 1) % 365;
    }

    let mut i = 0usize;
    while i < 11 && j_day_no >= J_DAYS_IN_MONTH[i] as i32 {
        j_day_no -= J_DAYS_IN_MONTH[i] as i32;
        i += 1;
    }
    let jm = (i + 1) as u32;
    let jd = (j_day_no + 1) as u32;
    Some((jy, jm, jd))
}

/// Convert Jalali `(year, month, day)` to Gregorian `(year, month, day)`.
pub fn jalali_to_gregorian(jy: i32, jm: u32, jd: u32) -> Option<(i32, u32, u32)> {
    if !(1..=12).contains(&jm) || jd == 0 || jd > jalali_month_days(jy, jm) {
        return None;
    }
    let jy2 = jy - 979;
    let jm2 = jm as i32 - 1;
    let jd2 = jd as i32 - 1;

    let mut j_day_no = 365 * jy2 + (jy2 / 33) * 8 + (jy2 % 33 + 3) / 4;
    for i in 0..jm2 {
        j_day_no += J_DAYS_IN_MONTH[i as usize] as i32;
    }
    j_day_no += jd2;

    let mut g_day_no = j_day_no + 79;
    let mut gy = 1600 + 400 * (g_day_no / 146097);
    g_day_no %= 146097;

    let mut leap = true;
    if g_day_no >= 36525 {
        g_day_no -= 1;
        gy += 100 * (g_day_no / 36524);
        g_day_no %= 36524;
        if g_day_no >= 365 {
            g_day_no += 1;
        } else {
            leap = false;
        }
    }

    gy += 4 * (g_day_no / 1461);
    g_day_no %= 1461;
    if g_day_no >= 366 {
        leap = false;
        g_day_no -= 1;
        gy += g_day_no / 365;
        g_day_no %= 365;
    }

    let mut gm_idx = 0usize;
    while gm_idx < 12 {
        let mut md = G_DAYS_IN_MONTH[gm_idx] as i32;
        if gm_idx == 1 && leap {
            md += 1;
        }
        if g_day_no < md {
            break;
        }
        g_day_no -= md;
        gm_idx += 1;
    }
    let gm = (gm_idx + 1) as u32;
    let gd = (g_day_no + 1) as u32;
    Some((gy, gm, gd))
}

/// Parse an ISO date `"YYYY-MM-DD"` (accepting Persian/Arabic digits too).
pub fn parse_iso_date(iso: &str) -> Option<(i32, u32, u32)> {
    let norm = normalize_digits(iso);
    let parts: Vec<&str> = norm.trim().split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let gy: i32 = parts[0].trim().parse().ok()?;
    let gm: u32 = parts[1].trim().parse().ok()?;
    let gd: u32 = parts[2].trim().parse().ok()?;
    if !(1..=12).contains(&gm) || gd == 0 || gd > gregorian_month_days(gy, gm) {
        return None;
    }
    Some((gy, gm, gd))
}

/// Format an ISO Gregorian date `"YYYY-MM-DD"` as `"YYYY/MM/DD"` Jalali (ASCII digits).
pub fn format_jalali_iso(iso_date: &str) -> Option<String> {
    let (gy, gm, gd) = parse_iso_date(iso_date)?;
    let (jy, jm, jd) = gregorian_to_jalali(gy, gm, gd)?;
    Some(format!("{jy:04}/{jm:02}/{jd:02}"))
}

/// Format an ISO Gregorian date `"YYYY-MM-DD"` as Persian long date, e.g. `"۱ دی ۱۴۰۵"`.
pub fn format_jalali_long_fa(iso_date: &str) -> Option<String> {
    let (gy, gm, gd) = parse_iso_date(iso_date)?;
    let (jy, jm, jd) = gregorian_to_jalali(gy, gm, gd)?;
    let raw = format!("{jd} {} {jy}", jalali_month_name(jm));
    Some(to_persian_digits(&raw))
}

pub fn jalali_month_name(m: u32) -> &'static str {
    match m {
        1 => "فروردین",
        2 => "اردیبهشت",
        3 => "خرداد",
        4 => "تیر",
        5 => "مرداد",
        6 => "شهریور",
        7 => "مهر",
        8 => "آبان",
        9 => "آذر",
        10 => "دی",
        11 => "بهمن",
        12 => "اسفند",
        _ => "",
    }
}

/// Day of week in Iranian order: 0 = Saturday .. 6 = Friday (Sakamoto algorithm).
pub fn iranian_weekday_index(gy: i32, gm: u32, gd: u32) -> Option<u8> {
    if !(1..=12).contains(&gm) || gd == 0 || gd > gregorian_month_days(gy, gm) {
        return None;
    }
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if gm < 3 { gy - 1 } else { gy };
    // Sakamoto: 0=Sunday, 1=Monday, ..., 6=Saturday
    let sun0 = (y + y / 4 - y / 100 + y / 400 + T[(gm - 1) as usize] + gd as i32).rem_euclid(7);
    // Shift so 0=Saturday, 1=Sunday, ..., 6=Friday
    Some(((sun0 + 1) % 7) as u8)
}

pub fn english_weekday_from_iso(iso_date: &str) -> Option<&'static str> {
    let (gy, gm, gd) = parse_iso_date(iso_date)?;
    let idx = iranian_weekday_index(gy, gm, gd)?;
    Some(match idx {
        0 => "Saturday",
        1 => "Sunday",
        2 => "Monday",
        3 => "Tuesday",
        4 => "Wednesday",
        5 => "Thursday",
        _ => "Friday",
    })
}

/// Accepts an English weekday name (`"Saturday"`..`"Friday"`, case-insensitive)
/// OR an ISO date `"YYYY-MM-DD"`, returning the Persian weekday name (`شنبه`..`جمعه`).
pub fn persian_weekday(name_or_iso: &str) -> &'static str {
    let trimmed = name_or_iso.trim();
    if let Some(en) = english_weekday_from_iso(trimmed) {
        return persian_weekday(en);
    }
    match trimmed.to_lowercase().as_str() {
        "saturday" | "sat" | "شنبه" => "شنبه",
        "sunday" | "sun" | "یکشنبه" | "یک‌شنبه" => "یک‌شنبه",
        "monday" | "mon" | "دوشنبه" => "دوشنبه",
        "tuesday" | "tue" | "سه‌شنبه" | "سه شنبه" => "سه‌شنبه",
        "wednesday" | "wed" | "چهارشنبه" => "چهارشنبه",
        "thursday" | "thu" | "پنج‌شنبه" | "پنجشنبه" => "پنج‌شنبه",
        "friday" | "fri" | "جمعه" => "جمعه",
        _ => "",
    }
}

/// Convert ASCII digits `0-9` to Persian digits `۰-۹`.
pub fn to_persian_digits(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32(0x06F0 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// Normalize Persian (`۰-۹`) and Arabic-Indic (`٠-٩`) digits to ASCII `0-9`.
pub fn normalize_digits(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '\u{06F0}'..='\u{06F9}' => {
                char::from_u32('0' as u32 + (c as u32 - 0x06F0)).unwrap_or(c)
            }
            '\u{0660}'..='\u{0669}' => {
                char::from_u32('0' as u32 + (c as u32 - 0x0660)).unwrap_or(c)
            }
            _ => c,
        })
        .collect()
}

/// Normalize Iranian mobile numbers (`+989...`, `00989...`, `989...`, `09...`) to `09XXXXXXXXX`.
pub fn normalize_iran_mobile(raw: &str) -> Option<String> {
    let ascii = normalize_digits(raw);
    let cleaned: String = ascii
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    let digits = if let Some(rest) = cleaned.strip_prefix("+98") {
        format!("0{rest}")
    } else if let Some(rest) = cleaned.strip_prefix("0098") {
        format!("0{rest}")
    } else if cleaned.starts_with("98") && cleaned.len() == 12 {
        format!("0{}", &cleaned[2..])
    } else if cleaned.starts_with('9') && cleaned.len() == 10 {
        format!("0{cleaned}")
    } else {
        cleaned
    };

    if digits.len() == 11 && digits.starts_with("09") && digits.chars().all(|c| c.is_ascii_digit()) {
        Some(digits)
    } else {
        None
    }
}

pub fn is_valid_iran_mobile(raw: &str) -> bool {
    normalize_iran_mobile(raw).is_some()
}

pub fn contains_persian(input: &str) -> bool {
    input.chars().any(|c| {
        matches!(
            c as u32,
            0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gregorian_jalali_round_trip_known_dates() {
        let cases = [
            ((2025, 3, 20), (1403, 12, 30)), // Leap Esfand 30
            ((2025, 3, 21), (1404, 1, 1)),   // Nowruz 1404
            ((2026, 12, 22), (1405, 10, 1)), // Dey 1 1405
            ((2024, 2, 29), (1402, 12, 10)), // Gregorian leap day
            ((2024, 3, 20), (1403, 1, 1)),   // Nowruz 1403
            ((2000, 1, 1), (1378, 10, 11)),  // Y2K
        ];
        for ((gy, gm, gd), (jy, jm, jd)) in cases {
            assert_eq!(gregorian_to_jalali(gy, gm, gd), Some((jy, jm, jd)));
            assert_eq!(jalali_to_gregorian(jy, jm, jd), Some((gy, gm, gd)));
        }
        assert_eq!(format_jalali_iso("2025-03-20").as_deref(), Some("1403/12/30"));
        assert_eq!(format_jalali_iso("2025-03-21").as_deref(), Some("1404/01/01"));
        assert_eq!(format_jalali_iso("2026-12-22").as_deref(), Some("1405/10/01"));
        assert_eq!(format_jalali_long_fa("2026-12-22").as_deref(), Some("۱ دی ۱۴۰۵"));
        assert_eq!(gregorian_to_jalali(2025, 2, 29), None);
        assert_eq!(jalali_to_gregorian(1404, 12, 30), None);
    }

    #[test]
    fn weekdays_and_month_names_work() {
        assert_eq!(jalali_month_name(1), "فروردین");
        assert_eq!(jalali_month_name(10), "دی");
        assert_eq!(jalali_month_name(12), "اسفند");
        assert_eq!(english_weekday_from_iso("2026-12-22"), Some("Tuesday"));
        assert_eq!(persian_weekday("2026-12-22"), "سه‌شنبه");
        assert_eq!(persian_weekday("Saturday"), "شنبه");
        assert_eq!(persian_weekday("Friday"), "جمعه");
    }

    #[test]
    fn digits_and_iran_mobile_validation() {
        assert_eq!(normalize_digits("۰۹۱۲۳۴۵۶۷۸۹"), "09123456789");
        assert_eq!(normalize_digits("٠٩١٢"), "0912");
        assert_eq!(to_persian_digits("1405/10/01"), "۱۴۰۵/۱۰/۰۱");
        assert_eq!(normalize_iran_mobile("۰۹۱۲-۳۴۵-۶۷۸۹").as_deref(), Some("09123456789"));
        assert_eq!(normalize_iran_mobile("+989123456789").as_deref(), Some("09123456789"));
        assert_eq!(normalize_iran_mobile("00989123456789").as_deref(), Some("09123456789"));
        assert_eq!(normalize_iran_mobile("989123456789").as_deref(), Some("09123456789"));
        assert!(is_valid_iran_mobile("09121234567"));
        assert!(!is_valid_iran_mobile("08121234567"));
        assert!(!is_valid_iran_mobile("0912123"));
        assert!(contains_persian("دکتر رضایی"));
        assert!(!contains_persian("Dr. Rezaei"));
    }
}
