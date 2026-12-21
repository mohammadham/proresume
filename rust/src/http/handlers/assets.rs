use laravel::axum::http::header;
use laravel::http::{IntoResponse, Response};
use laravel::prelude::*;

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

fn mime_for(ext: &str) -> &'static str {
    match ext {
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "html" => "text/html; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "eot" => "application/vnd.ms-fontobject",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "pdf" => "application/pdf",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

/// Turns the tiny PHP templates under public/assets (style-base-color.php and
/// friends) into CSS without running PHP: blocks that echo `$color` become the
/// requested colour, logic-only blocks are dropped.
fn render_php_css(raw: &str, color: &str) -> String {
    let clean: String = color
        .chars()
        .filter(|c| c.is_ascii_hexdigit() || *c == '#')
        .collect();
    let hex = clean.trim_start_matches('#');
    let css_color = if hex.is_empty() {
        "#0B0840".to_string()
    } else {
        format!("#{}", hex)
    };
    let mut out = String::new();
    let mut rest = raw;
    while let Some(pos) = rest.find("<?") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        if let Some(end) = after.find("?>") {
            let block = &after[..end];
            if block.contains("echo") || block.starts_with("<?=") {
                out.push_str(&css_color);
            }
            rest = &after[end + 2..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn safe_rel(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.split('/').any(|part| part == ".." || part == ".")
        && !rel.contains('\\')
        && !rel.contains('\0')
        && !rel.starts_with('/')
}

async fn serve_file(root: &str, rel: &str, query: Option<&str>, is_spa: bool) -> Response {
    if !safe_rel(rel) {
        return not_found();
    }
    let full = format!("{}/{}", root, rel);
    let ext = rel
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "php" {
        let Ok(raw) = tokio::fs::read_to_string(&full).await else {
            return not_found();
        };
        let color = query
            .and_then(|q| {
                q.split('&')
                    .find_map(|p| p.strip_prefix("color=").map(|v| v.to_string()))
            })
            .unwrap_or_else(|| "0B0840".to_string());
        let css = render_php_css(&raw, &color);
        return (
            [
                (header::CONTENT_TYPE, "text/css; charset=utf-8"),
                (header::CACHE_CONTROL, "public, max-age=3600"),
            ],
            css,
        )
            .into_response();
    }

    let Ok(bytes) = tokio::fs::read(&full).await else {
        return not_found();
    };
    let mime = mime_for(&ext);
    let cache = if is_spa {
        "public, max-age=3600"
    } else {
        "public, max-age=86400"
    };
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, cache),
        ],
        bytes,
    )
        .into_response()
}

/// `/assets/{*path}` – theme assets from the PHP project's public/assets (read-only).
pub async fn serve(Params(path): Params<String>, request: Request) -> Response {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../public/assets");
    serve_file(root, &path, request.uri().query(), false).await
}

/// `/react/{*path}` – built SPA assets from rust/public/react.
pub async fn spa_asset(Params(path): Params<String>) -> Response {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/public/react");
    serve_file(root, &path, None, true).await
}
