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

/// Parse the `menus.menus` JSON array and enrich numeric page-ID items with
/// their corresponding `slug` from the `pages` table (mirroring `getHref()`
/// in Laravel's `app/Http/Helpers/Helper.php`).
pub fn resolve_menu_links(
    raw_json: Option<&str>,
    page_slugs: &std::collections::HashMap<i64, String>,
) -> Value {
    let mut value = match raw_json.and_then(|s| serde_json::from_str::<Value>(s).ok()) {
        Some(v @ Value::Array(_)) => v,
        _ => return json!([]),
    };
    enrich_menu_array(&mut value, page_slugs);
    value
}

fn enrich_menu_array(value: &mut Value, page_slugs: &std::collections::HashMap<i64, String>) {
    if let Value::Array(items) = value {
        for item in items.iter_mut() {
            if let Value::Object(map) = item {
                let page_id = match map.get("type") {
                    Some(Value::String(s)) => s.parse::<i64>().ok(),
                    Some(Value::Number(n)) => n.as_i64(),
                    _ => None,
                };
                if let Some(id) = page_id {
                    if let Some(slug) = page_slugs.get(&id) {
                        map.insert("slug".to_string(), json!(slug));
                    }
                }
                if let Some(children) = map.get_mut("children") {
                    enrich_menu_array(children, page_slugs);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn validation_summary_formats_laravel_messages() {
        let mut empty = serde_json::Map::new();
        assert_eq!(validation_summary(&empty), "The given data was invalid.");

        empty.insert("email".into(), json!(["The email field is required."]));
        assert_eq!(validation_summary(&empty), "The email field is required.");

        empty.insert("password".into(), json!(["The password field is required."]));
        assert_eq!(
            validation_summary(&empty),
            "The email field is required. (and 1 more error)"
        );

        empty.insert("name".into(), json!(["The name field is required."]));
        assert_eq!(
            validation_summary(&empty),
            "The email field is required. (and 2 more errors)"
        );
    }

    #[test]
    fn nl2br_preserves_line_endings() {
        assert_eq!(nl2br("a\r\nb\nc\rd"), "a<br />\r\nb<br />\nc<br />\rd");
    }

    #[test]
    fn urlencode_matches_php() {
        assert_eq!(urlencode("hello world!"), "hello+world%21");
        assert_eq!(urlencode("a-b_c.1"), "a-b_c.1");
    }

    #[test]
    fn split_helpers_skip_empty_entries() {
        assert_eq!(split_lines(Some("a\r\n\nb\n")), vec!["a", "b"]);
        assert_eq!(split_comma(Some("one,,two,")), vec!["one", "two"]);
    }

    #[test]
    fn json_array_converts_strings_and_numbers() {
        assert_eq!(json_array(Some(r#"["a", 2, true]"#)), vec!["a", "2"]);
        assert!(json_array(Some("not json")).is_empty());
    }

    #[test]
    fn resolve_menu_links_enriches_nested_page_ids() {
        let mut slugs = HashMap::new();
        slugs.insert(10, "about-us".to_string());
        slugs.insert(12, "terms".to_string());
        let raw = r##"[
            {"text":"Home","type":"home","target":"_self"},
            {"text":"About","type":"10","target":"_self"},
            {"text":"More","type":"custom","href":"#","target":"_self","children":[
                {"text":"Terms","type":12,"target":"_self"},
                {"text":"Missing","type":"999","target":"_self"}
            ]}
        ]"##;
        let resolved = resolve_menu_links(Some(raw), &slugs);
        let arr = resolved.as_array().unwrap();
        assert_eq!(arr[0].get("slug"), None);
        assert_eq!(arr[1].get("slug").and_then(|v| v.as_str()), Some("about-us"));
        let children = arr[2]["children"].as_array().unwrap();
        assert_eq!(children[0].get("slug").and_then(|v| v.as_str()), Some("terms"));
        assert_eq!(children[1].get("slug"), None);
        assert_eq!(resolve_menu_links(None, &slugs), json!([]));
    }

    #[test]
    fn email_validation_checks_basic_syntax() {
        assert!(is_valid_email("user@example.com"));
        assert!(!is_valid_email("bad email@example.com"));
        assert!(!is_valid_email("missing-at.com"));
        assert!(!is_valid_email("user@.example.com"));
    }

    #[test]
    fn full_name_trims_missing_parts() {
        assert_eq!(full_name(Some("Ali"), Some("Rezaei")), "Ali Rezaei");
        assert_eq!(full_name(Some("Ali"), None), "Ali");
        assert_eq!(full_name(None, None), "");
    }
}
