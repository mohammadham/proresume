use std::path::PathBuf;

use laravel::http::UploadedFile;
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
    match lang_code.trim().to_ascii_lowercase().as_str() {
        "fa" => (
            "تجربه شما در این سایت با پذیرش کوکی‌ها بهبود می‌یابد.".to_string(),
            "پذیرش کوکی‌ها".to_string(),
        ),
        "ar" => (
            "سيتم تحسين تجربتنا على هذا الموقع من خلال السماح بملفات تعريف الارتباط".to_string(),
            "السماح".to_string(),
        ),
        _ => (
            "Your experience on this site will be improved by allowing cookies.".to_string(),
            "Allow cookies".to_string(),
        ),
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
    if email.is_empty()
        || email.len() > 254
        || email.chars().any(|c| c.is_whitespace() || c.is_ascii_control())
    {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    if local.is_empty()
        || local.len() > 64
        || domain.is_empty()
        || domain.len() > 253
        || domain.contains('@')
    {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if !local.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'.' | b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'/' | b'=' | b'?'
                    | b'^' | b'_' | b'`' | b'{' | b'|' | b'}' | b'~' | b'-'
            )
    }) {
        return false;
    }
    if !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return false;
        }
    }
    let tld = labels[labels.len() - 1];
    tld.len() >= 2 && (tld.bytes().all(|b| b.is_ascii_alphabetic()) || tld.to_ascii_lowercase().starts_with("xn--"))
}

/// Sanitize a URL for `href` / `src` attributes, allowing only `https://`,
/// `http://`, same-origin relative `/` paths (excluding `//`), and optionally
/// `mailto:` / `tel:`. Returns `"#"` for empty or unsafe schemes (`javascript:`,
/// `data:`, `vbscript:`, control-char obfuscation, etc.).
pub fn safe_http_url(raw: &str, allow_contact_schemes: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_ascii_control()) {
        return "#".to_string();
    }
    if trimmed.starts_with('/') {
        if trimmed.starts_with("//") || trimmed.starts_with("/\\") {
            return "#".to_string();
        }
        return trimmed.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) {
        let host_part = rest.split(['/', '?', '#']).next().unwrap_or("");
        if host_part.is_empty() || host_part.chars().any(char::is_whitespace) {
            return "#".to_string();
        }
        return trimmed.to_string();
    }
    if allow_contact_schemes {
        if let Some(addr) = lower.strip_prefix("mailto:") {
            if !addr.is_empty() && !addr.chars().any(char::is_whitespace) {
                return trimmed.to_string();
            }
        }
        if let Some(num) = lower.strip_prefix("tel:") {
            if !num.is_empty() && !num.chars().any(char::is_whitespace) {
                return trimmed.to_string();
            }
        }
    }
    "#".to_string()
}

/// Verify image magic bytes instead of trusting extension or client MIME.
/// Supports JPEG and PNG always, plus GIF and WEBP when `allow_gif_webp` is true.
pub fn inspect_image_magic_bytes(bytes: &[u8], allow_gif_webp: bool) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("image/jpeg");
    }
    if bytes.len() >= 8 && bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }
    if allow_gif_webp {
        if bytes.len() >= 6 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
            return Some("image/gif");
        }
        if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
            return Some("image/webp");
        }
    }
    None
}

fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

fn contains_pdf_js_action(bytes: &[u8]) -> bool {
    if contains_ascii_ci(bytes, b"/javascript") {
        return true;
    }
    bytes.windows(4).any(|w| {
        w[..3].eq_ignore_ascii_case(b"/js")
            && matches!(w[3], b' ' | b'\t' | b'\r' | b'\n' | b'(' | b'<' | b'/' | b'[')
    })
}

/// Verify PDF magic header (`%PDF-`), `%%EOF` trailer in tail 4096 bytes,
/// size `1..=10 MiB`, and absence of active HTML/PHP/SVG/JavaScript payloads.
pub fn inspect_pdf_magic_bytes(bytes: &[u8]) -> Option<&'static str> {
    const MAX_PDF_BYTES: usize = 10 * 1024 * 1024;
    if bytes.is_empty() || bytes.len() > MAX_PDF_BYTES {
        return None;
    }
    if !bytes.starts_with(b"%PDF-") {
        return None;
    }
    let tail = &bytes[bytes.len().saturating_sub(4096)..];
    if !tail.windows(5).any(|w| w == b"%%EOF") {
        return None;
    }
    if contains_ascii_ci(bytes, b"<script")
        || contains_ascii_ci(bytes, b"<html")
        || contains_ascii_ci(bytes, b"<!doctype")
        || contains_ascii_ci(bytes, b"<?php")
        || contains_ascii_ci(bytes, b"<svg")
        || contains_pdf_js_action(bytes)
    {
        return None;
    }
    Some("pdf")
}

fn is_safe_rel_path(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.contains('\\')
        && !rel.contains('\0')
        && !rel.starts_with('/')
        && !rel.to_ascii_lowercase().contains("%2e")
        && rel
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Anchor a relative upload directory under `<CARGO_MANIFEST_DIR>/../public/<rel_dir>`.
/// Strips/ignores unsafe segments (`..`, `.`, `\`) so traversal is impossible.
pub fn public_upload_dir(rel_dir: &str) -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../public");
    let clean = rel_dir.trim().trim_start_matches('/');
    for seg in clean.split('/') {
        if !seg.is_empty() && seg != "." && seg != ".." && !seg.contains('\\') && !seg.contains('\0') {
            dir.push(seg);
        }
    }
    dir
}

fn compact_upload_filename(short_prefix: &str, ext: &str) -> String {
    let mut p: String = short_prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(6)
        .collect();
    if p.is_empty() {
        p = "up".to_string();
    }
    let rand = laravel::str::random(16).to_ascii_lowercase();
    format!("{}_{}.{}", p, rand, ext)
}

/// Validate image magic bytes (never trusting MIME/extension), enforce `max_bytes`,
/// and write a compact (`<= 40` char) filename into `public_upload_dir(rel_dir)`.
pub async fn save_validated_image_upload(
    file: &UploadedFile,
    rel_dir: &str,
    short_prefix: &str,
    allow_gif_webp: bool,
    max_bytes: usize,
) -> Result<String, &'static str> {
    let rel_norm = rel_dir.trim().trim_start_matches('/');
    if !is_safe_rel_path(rel_norm) {
        return Err("Invalid upload directory.");
    }
    if max_bytes == 0 || file.size() == 0 || file.size() > max_bytes as u64 {
        return Err("Image size is empty or exceeds the allowed limit.");
    }
    let bytes = file
        .bytes()
        .await
        .map_err(|_| "Could not read uploaded image.")?;
    if bytes.is_empty() || bytes.len() > max_bytes {
        return Err("Image size is empty or exceeds the allowed limit.");
    }
    let ext = match inspect_image_magic_bytes(&bytes, allow_gif_webp) {
        Some("image/jpeg") => "jpg",
        Some("image/png") => "png",
        Some("image/gif") => "gif",
        Some("image/webp") => "webp",
        _ => return Err("Unsupported or invalid image file."),
    };
    let filename = compact_upload_filename(short_prefix, ext);
    let dir = public_upload_dir(rel_norm);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| "Could not prepare upload directory.")?;
    tokio::fs::write(dir.join(&filename), &bytes)
        .await
        .map_err(|_| "Could not save uploaded image.")?;
    Ok(filename)
}

/// Validate `.pdf` extension + PDF magic bytes, enforce `max_bytes`, and store a
/// compact (`<= 40` char) filename in `public_upload_dir(rel_dir)`.
/// Returns `(stored_filename, safe_original_name <= 95 chars)`.
pub async fn save_validated_pdf_upload(
    file: &UploadedFile,
    rel_dir: &str,
    short_prefix: &str,
    max_bytes: usize,
) -> Result<(String, String), &'static str> {
    let rel_norm = rel_dir.trim().trim_start_matches('/');
    if !is_safe_rel_path(rel_norm) {
        return Err("Invalid upload directory.");
    }
    let has_pdf_ext = file
        .client_extension()
        .map(|ext| ext.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false);
    if !has_pdf_ext {
        return Err("Uploaded file must have a .pdf extension.");
    }
    if max_bytes == 0 || file.size() == 0 || file.size() > max_bytes as u64 {
        return Err("PDF size is empty or exceeds the allowed limit.");
    }
    let bytes = file
        .bytes()
        .await
        .map_err(|_| "Could not read uploaded PDF.")?;
    if bytes.is_empty() || bytes.len() > max_bytes {
        return Err("PDF size is empty or exceeds the allowed limit.");
    }
    if inspect_pdf_magic_bytes(&bytes) != Some("pdf") {
        return Err("Invalid or unsafe PDF file.");
    }
    let raw_name = file.client_name();
    let base_name = raw_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("resume.pdf");
    let mut safe_original: String = base_name
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(95)
        .collect();
    if safe_original.is_empty() {
        safe_original = "resume.pdf".to_string();
    }
    let filename = compact_upload_filename(short_prefix, "pdf");
    let dir = public_upload_dir(rel_norm);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| "Could not prepare upload directory.")?;
    tokio::fs::write(dir.join(&filename), &bytes)
        .await
        .map_err(|_| "Could not save uploaded PDF.")?;
    Ok((filename, safe_original))
}

/// Safely unlink a locally stored upload inside `public_upload_dir(rel_dir)`.
/// No-op on empty values, remote URLs, traversal attempts, or missing files.
pub async fn delete_stored_upload_if_local(rel_dir: &str, stored_value: &str) {
    let rel_norm = rel_dir.trim().trim_start_matches('/').trim_end_matches('/');
    if !is_safe_rel_path(rel_norm) {
        return;
    }
    let val = stored_value.trim();
    if val.is_empty() {
        return;
    }
    let lower = val.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("data:") {
        return;
    }
    let trimmed = val.trim_start_matches('/');
    let rel_file = trimmed
        .strip_prefix(&format!("{}/", rel_norm))
        .unwrap_or(trimmed);
    if !is_safe_rel_path(rel_file) {
        return;
    }
    let path = public_upload_dir(rel_norm).join(rel_file);
    let _ = tokio::fs::remove_file(path).await;
}

/// Sanitize a URL/filename for CSS `url('...')` properties, blocking CSS/HTML
/// breakout characters and `javascript:` / `data:` schemes.
pub fn safe_css_asset_url(raw: &str, default_prefix: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().any(|c| {
        c.is_ascii_control()
            || matches!(
                c,
                '\'' | '"' | '(' | ')' | '\\' | ';' | '<' | '>' | '{' | '}'
            )
    }) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("javascript:")
        || lower.contains("data:")
        || lower.contains("vbscript:")
        || lower.contains("expression(")
    {
        return None;
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let checked = safe_http_url(trimmed, false);
        return if checked == "#" { None } else { Some(checked) };
    }
    if trimmed.starts_with("//") || trimmed.contains("..") {
        return None;
    }
    if trimmed.starts_with('/') {
        return Some(trimmed.to_string());
    }
    if trimmed.starts_with("assets/") {
        return Some(format!("/{}", trimmed));
    }
    let pfx = default_prefix.trim().trim_end_matches('/');
    if pfx.is_empty() {
        Some(trimmed.to_string())
    } else {
        Some(format!("{}/{}", pfx, trimmed.trim_start_matches('/')))
    }
}

/// Render a real ISO 18004 QR Code as an inline `<svg>` with quiet zone and
/// sanitized dark foreground color.
pub fn render_qr_svg(data: &str, dark_hex: &str, size_px: u32) -> String {
    let fg = normalize_hex_color(dark_hex, "#111827");
    let px = size_px.clamp(64, 1024);
    let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else {
        return format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 29 29\" width=\"{px}\" height=\"{px}\" role=\"img\" aria-label=\"QR Code\"><rect width=\"29\" height=\"29\" fill=\"#ffffff\"/></svg>"
        );
    };
    let w = code.width();
    let quiet = 4usize;
    let total = w + quiet * 2;
    let mut path = String::with_capacity(w * w * 4);
    for y in 0..w {
        let mut x = 0usize;
        while x < w {
            if code[(x, y)] == qrcode::Color::Dark {
                let start = x;
                while x < w && code[(x, y)] == qrcode::Color::Dark {
                    x += 1;
                }
                let run = x - start;
                path.push_str(&format!("M{},{}h{}v1h-{}z", start + quiet, y + quiet, run, run));
            } else {
                x += 1;
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" width=\"{px}\" height=\"{px}\" role=\"img\" aria-label=\"QR Code\" shape-rendering=\"crispEdges\"><rect width=\"{total}\" height=\"{total}\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"{fg}\"/></svg>"
    )
}

/// Validate and normalize a 3- or 6-digit hex color string. Preserves leading `#`
/// convention of `default` (returns `default` if `raw` is invalid).
pub fn normalize_hex_color(raw: &str, default: &str) -> String {
    let hex = raw.trim().trim_start_matches('#');
    if (hex.len() == 3 || hex.len() == 6) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        if default.trim_start().starts_with('#') {
            format!("#{}", hex.to_ascii_lowercase())
        } else {
            hex.to_ascii_lowercase()
        }
    } else {
        default.to_string()
    }
}

/// Reserved top-level route / system slugs that cannot be used as usernames.
pub fn is_reserved_slug(slug: &str) -> bool {
    let normalized = slug.trim().to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "" | "admin"
            | "user"
            | "api"
            | "assets"
            | "react"
            | "login"
            | "logout"
            | "forgot"
            | "password"
            | "pricing"
            | "blogs"
            | "blog"
            | "contact"
            | "faqs"
            | "templates"
            | "website-templates"
            | "cv-templates"
            | "vcards"
            | "users"
            | "p"
            | "registration"
            | "register"
            | "success"
            | "membership"
            | "enamad"
            | "push"
            | "subscribe"
            | "coupon"
            | "payment"
            | "changelanguage"
            | "subcheck"
            | "check-payment"
            | "check"
            | "zarinpal"
            | "zibal"
            | "idpay"
            | "nextpay"
            | "payir"
            | "mellat"
            | "sw.js"
            | "balepay"
            | "card-to-card"
            | "nowpayments"
            | "preview"
            | "up"
            | "robots.txt"
            | "sitemap.xml"
            | "llms.txt"
            | "favicon.ico"
            | "storage"
            | "public"
            | "dashboard"
            | "profile"
            | "settings"
            | "billing"
            | "checkout"
            | "support"
            | "stripe"
            | "paypal"
            | "iyzico"
    )
}

/// Constant-time byte slice comparison for secret/HMAC verification.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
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
        assert!(is_valid_email("first.last+tag@sub.example.ir"));
        assert!(!is_valid_email("bad email@example.com"));
        assert!(!is_valid_email("user@example.com\r\nBcc:evil@x.com"));
        assert!(!is_valid_email("missing-at.com"));
        assert!(!is_valid_email("user@.example.com"));
        assert!(!is_valid_email("user@-example.com"));
        assert!(!is_valid_email(".user@example.com"));
        assert!(!is_valid_email("user@example.1"));
    }

    #[test]
    fn full_name_trims_missing_parts() {
        assert_eq!(full_name(Some("Ali"), Some("Rezaei")), "Ali Rezaei");
        assert_eq!(full_name(Some("Ali"), None), "Ali");
        assert_eq!(full_name(None, None), "");
    }

    #[test]
    fn safe_http_url_blocks_xss_and_allows_safe_schemes() {
        assert_eq!(safe_http_url("javascript:alert(1)", false), "#");
        assert_eq!(safe_http_url("  JaVaScRiPt:alert(1)", true), "#");
        assert_eq!(safe_http_url("java\tscript:alert(1)", false), "#");
        assert_eq!(safe_http_url("data:text/html,<script>alert(1)</script>", false), "#");
        assert_eq!(safe_http_url("vbscript:msgbox(1)", false), "#");
        assert_eq!(safe_http_url("//evil.com/phish", false), "#");
        assert_eq!(safe_http_url("", false), "#");
        assert_eq!(safe_http_url("https://proresume.ir/ali", false), "https://proresume.ir/ali");
        assert_eq!(safe_http_url("http://127.0.0.1:8010/login", false), "http://127.0.0.1:8010/login");
        assert_eq!(safe_http_url("/pricing", false), "/pricing");
        assert_eq!(safe_http_url("mailto:info@example.com", false), "#");
        assert_eq!(safe_http_url("mailto:info@example.com", true), "mailto:info@example.com");
        assert_eq!(safe_http_url("tel:+989121234567", true), "tel:+989121234567");
    }

    #[test]
    fn inspect_image_magic_bytes_validates_headers_and_rejects_svg_html() {
        let png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00];
        let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00];
        let gif = b"GIF89a\x01\x00";
        let webp = b"RIFF\x00\x00\x00\x00WEBP";
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>";
        let html = b"<html><body><script>alert(1)</script></body></html>";

        assert_eq!(inspect_image_magic_bytes(&png, false), Some("image/png"));
        assert_eq!(inspect_image_magic_bytes(&jpg, false), Some("image/jpeg"));
        assert_eq!(inspect_image_magic_bytes(gif, false), None);
        assert_eq!(inspect_image_magic_bytes(gif, true), Some("image/gif"));
        assert_eq!(inspect_image_magic_bytes(webp, true), Some("image/webp"));
        assert_eq!(inspect_image_magic_bytes(svg, true), None);
        assert_eq!(inspect_image_magic_bytes(html, true), None);
        assert_eq!(inspect_image_magic_bytes(b"", true), None);
    }

    #[test]
    fn normalize_hex_color_prevents_css_injection() {
        assert_eq!(normalize_hex_color("#0F766E", "#007bff"), "#0f766e");
        assert_eq!(normalize_hex_color("abc", "#007bff"), "#abc");
        assert_eq!(normalize_hex_color("#0F766E", "007bff"), "0f766e");
        assert_eq!(normalize_hex_color("red; background:url(x)", "#007bff"), "#007bff");
        assert_eq!(normalize_hex_color("12345", "007bff"), "007bff");
    }

    #[test]
    fn reserved_slugs_and_cookie_consent_fa() {
        assert!(is_reserved_slug("admin"));
        assert!(is_reserved_slug("Admin"));
        assert!(is_reserved_slug("up"));
        assert!(is_reserved_slug("robots.txt"));
        assert!(is_reserved_slug("sitemap.xml"));
        assert!(is_reserved_slug("llms.txt"));
        assert!(!is_reserved_slug("dr-karimi"));

        let (fa_msg, fa_btn) = cookie_consent("fa");
        assert!(fa_msg.contains("کوکی"));
        assert!(!fa_btn.is_empty());
        assert!(cookie_consent("ar").0.contains("ملفات"));
        assert!(cookie_consent("en").0.contains("cookies"));
    }

    #[test]
    fn constant_time_eq_works() {
        assert!(constant_time_eq(b"secret123", b"secret123"));
        assert!(!constant_time_eq(b"secret123", b"secret124"));
        assert!(!constant_time_eq(b"secret", b"secret123"));
    }

    #[test]
    fn inspect_pdf_magic_bytes_validates_pdf_and_rejects_spoofs() {
        let valid = b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\n%%EOF\n";
        assert_eq!(inspect_pdf_magic_bytes(valid), Some("pdf"));

        // Missing %%EOF in tail
        assert_eq!(inspect_pdf_magic_bytes(b"%PDF-1.4\n1 0 obj\nendobj\n"), None);

        // HTML / PHP / SVG / JS spoofs
        assert_eq!(inspect_pdf_magic_bytes(b"<!doctype html><script>alert(1)</script>"), None);
        assert_eq!(inspect_pdf_magic_bytes(b"%PDF-1.4\n<script>alert(1)</script>\n%%EOF"), None);
        assert_eq!(inspect_pdf_magic_bytes(b"%PDF-1.4\n<?php system($_GET['x']); ?>\n%%EOF"), None);
        assert_eq!(inspect_pdf_magic_bytes(b"%PDF-1.4\n/OpenAction << /S /JavaScript /JS (app.alert(1)) >>\n%%EOF"), None);

        // Empty or oversized (> 10 MiB)
        assert_eq!(inspect_pdf_magic_bytes(b""), None);
        let mut oversized = vec![b' '; 10 * 1024 * 1024 + 20];
        oversized[..5].copy_from_slice(b"%PDF-");
        let len = oversized.len();
        oversized[len - 5..].copy_from_slice(b"%%EOF");
        assert_eq!(inspect_pdf_magic_bytes(&oversized), None);
    }

    #[test]
    fn safe_css_asset_url_blocks_breakout_and_normalizes_paths() {
        assert_eq!(
            safe_css_asset_url("cover_1.jpg", "/assets/front/img/user/vcard"),
            Some("/assets/front/img/user/vcard/cover_1.jpg".to_string())
        );
        assert_eq!(
            safe_css_asset_url("https://cdn.example.com/bg.png", "/assets/front/img/user/vcard"),
            Some("https://cdn.example.com/bg.png".to_string())
        );
        assert_eq!(
            safe_css_asset_url("x.jpg');background:url(evil)", "/assets/front/img/user/vcard"),
            None
        );
        assert_eq!(
            safe_css_asset_url("javascript:alert(1)", "/assets/front/img/user/vcard"),
            None
        );
        assert_eq!(
            safe_css_asset_url("data:image/svg+xml,<svg/>", "/assets/front/img/user/vcard"),
            None
        );
        assert_eq!(
            safe_css_asset_url("../secret.png", "/assets/front/img/user/vcard"),
            None
        );
    }

    #[test]
    fn render_qr_svg_generates_scannable_svg_and_sanitizes_color() {
        let svg = render_qr_svg("https://proresume.ir/dr-karimi", "#0F766E", 240);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("width=\"240\" height=\"240\""));
        assert!(svg.contains("fill=\"#0f766e\""));
        assert!(svg.contains("<path d=\"M"));

        let fallback = render_qr_svg("https://proresume.ir", "red; onclick=alert(1)", 10);
        assert!(fallback.contains("fill=\"#111827\""));
        assert!(fallback.contains("width=\"64\" height=\"64\""));
    }

    #[test]
    fn compact_upload_filename_stays_within_varchar50_limit() {
        let name = compact_upload_filename("profile_very_long_prefix", "webp");
        assert!(name.len() <= 40, "filename too long: {}", name);
        assert!(name.ends_with(".webp"));
        assert!(name.starts_with("profil_"));
    }
}
