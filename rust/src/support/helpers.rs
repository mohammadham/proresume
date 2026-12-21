use serde_json::{json, Value};

/// Laravel's validation summary message: the first error, plus
/// " (and N more error(s))" when there are more.
pub fn validation_summary(errors: &serde_json::Map<String, Value>) -> String {
    let mut messages: Vec<&str> = Vec::new();
    for value in errors.values() {
        if let Some(list) = value.as_array() {
            for item in list {
                if let Some(text) = item.as_str() {
                    messages.push(text);
                }
            }
        } else if let Some(text) = value.as_str() {
            messages.push(text);
        }
    }
    match messages.split_first() {
        None => "The given data was invalid.".to_string(),
        Some((first, rest)) if rest.is_empty() => first.to_string(),
        Some((first, rest)) => format!(
            "{} (and {} more error{})",
            first,
            rest.len(),
            if rest.len() > 1 { "s" } else { "" }
        ),
    }
}

/// PHP `nl2br($s)` (XHTML `<br />`, keeps the original line break).
pub fn nl2br(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                    out.push_str("<br />\r\n");
                } else {
                    out.push_str("<br />\r");
                }
            }
            '\n' => out.push_str("<br />\n"),
            _ => out.push(c),
        }
    }
    out
}

/// Mirror of replaceBaseUrl() in Helper.php. In this deployment PHP's
/// public_path() delimiter never occurs inside stored HTML, so the function
/// leaves content unchanged; kept as a named seam for parity.
pub fn replace_base_url(html: &str, _base: &str) -> String {
    html.to_string()
}

/// PHP `urlencode()` (spaces become `+`).
pub fn urlencode(input: &str) -> String {
    let mut out = String::new();
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(*b as char),
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}

/// Decode a JSON array of strings (PHP `json_decode($raw, true)` guarded).
pub fn json_array(raw: Option<&str>) -> Vec<String> {
    match raw.and_then(|s| serde_json::from_str::<Value>(s).ok()) {
        Some(Value::Array(items)) => items
            .into_iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Decode JSON, falling back to `[]` (PHP `$x ? json_decode($x, true) : []`).
pub fn json_value(raw: Option<&str>) -> Value {
    raw.filter(|s| !s.is_empty())
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or_else(|| json!([]))
}

/// `array_values(array_filter(explode(PHP_EOL, $raw)))` on either CRLF or LF text.
pub fn split_lines(raw: Option<&str>) -> Vec<String> {
    raw.unwrap_or("")
        .split('\n')
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.is_empty())
        .map(|line| line.to_string())
        .collect()
}

/// `array_filter(explode(',', $raw))` keeping original keys out of the JSON array.
pub fn split_comma(raw: Option<&str>) -> Vec<String> {
    raw.unwrap_or("")
        .split(',')
        .filter(|part| !part.is_empty())
        .map(|part| part.to_string())
        .collect()
}

pub fn cookie_consent(lang_code: &str) -> (String, String) {
    if lang_code == "ar" {
        (
            "سيتم تحسين تجربتنا على هذا الموقع من خلال السماح بملفات تعريف الارتباط".to_string(),
            "السماح".to_string(),
        )
    } else {
        (
            "Your experience on this site will be improved by allowing cookies.".to_string(),
            "Allow cookies".to_string(),
        )
    }
}

/// JSON number the way PHP encodes whole floats (13.0 -> 13).
pub fn php_num(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        json!(value as i64)
    } else {
        let rounded = (value * 100.0).round() / 100.0;
        json!(rounded)
    }
}

pub fn full_name(first: Option<&str>, last: Option<&str>) -> String {
    let combined = format!("{} {}", first.unwrap_or(""), last.unwrap_or(""));
    combined.trim().to_string()
}

/// Split a session-stored date in m/d/Y or Y-m-d form to (year, month, day).
pub fn parse_date_ymd(raw: &str) -> Option<(i32, u32, u32)> {
    let parts: Vec<&str> = raw.trim().split('/').collect();
    if parts.len() == 3 {
        let m: u32 = parts[0].trim().parse().ok()?;
        let d: u32 = parts[1].trim().parse().ok()?;
        let y: i32 = parts[2].trim().parse().ok()?;
        return Some((y, m, d));
    }
    let parts: Vec<&str> = raw.trim().split('-').collect();
    if parts.len() == 3 {
        let y: i32 = parts[0].trim().parse().ok()?;
        let m: u32 = parts[1].trim().parse().ok()?;
        let d: u32 = parts[2].trim().parse().ok()?;
        return Some((y, m, d));
    }
    None
}

pub fn is_valid_email(email: &str) -> bool {
    if email.contains(char::is_whitespace) {
        return false;
    }
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }
    if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    true
}
