use laravel::axum::http::header;
use laravel::http::{IntoResponse, Response};
use laravel::prelude::*;

use crate::support::helpers;

fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        [(header::X_CONTENT_TYPE_OPTIONS, "nosniff")],
        "Not Found",
    )
        .into_response()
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

/// Returns `true` for user/admin-writable upload paths where inline
/// HTML/SVG/script execution must be refused. Guards `front/img/membership/*`,
/// `front/img/user/*` (except read-only static template directories
/// `prevtemplate/`, `themes/`, `cv-templates/`, `vcard-templates/`), and
/// all CMS/user/admin upload directories.
fn is_user_upload_path(rel: &str) -> bool {
    let norm = rel.trim_start_matches('/').to_ascii_lowercase();
    if norm.starts_with("front/img/user/") {
        if norm.starts_with("front/img/user/prevtemplate/")
            || norm.starts_with("front/img/user/themes/")
            || norm.starts_with("front/img/user/cv-templates/")
            || norm.starts_with("front/img/user/vcard-templates/")
        {
            return false;
        }
        return true;
    }
    norm.starts_with("front/img/membership/")
        || norm.starts_with("front/img/blogs/")
        || norm.starts_with("front/img/testimonials/")
        || norm.starts_with("front/img/partners/")
        || norm.starts_with("front/img/process/")
        || norm.starts_with("front/img/popups/")
        || norm.starts_with("user/images/achievement/")
        || norm.starts_with("user/gallery/")
        || norm.starts_with("user/work-process/")
        || norm.starts_with("admin/img/propics/")
}

fn should_render_php_css(rel: &str, ext: &str, is_spa: bool) -> bool {
    ext == "php" && !is_spa && !is_user_upload_path(rel)
}

struct AssetPolicy {
    status: StatusCode,
    mime: &'static str,
    cache_control: &'static str,
    attachment: bool,
    disposition: Option<&'static str>,
}

fn resolve_asset_policy(rel: &str, ext: &str, bytes: &[u8], is_spa: bool) -> AssetPolicy {
    let cache_control = if is_spa && rel.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else if is_spa {
        "public, max-age=3600"
    } else {
        "public, max-age=86400"
    };

    if !is_spa && is_user_upload_path(rel) {
        if matches!(ext, "png" | "jpg" | "jpeg" | "gif" | "webp") {
            if let Some(detected_mime) = helpers::inspect_image_magic_bytes(bytes, true) {
                return AssetPolicy {
                    status: StatusCode::OK,
                    mime: detected_mime,
                    cache_control,
                    attachment: false,
                    disposition: None,
                };
            }
        }
        if ext == "pdf" {
            if helpers::inspect_pdf_magic_bytes(bytes).is_some() {
                return AssetPolicy {
                    status: StatusCode::OK,
                    mime: "application/pdf",
                    cache_control: "private, max-age=3600",
                    attachment: true,
                    disposition: Some("attachment; filename=\"resume.pdf\""),
                };
            }
            return AssetPolicy {
                status: StatusCode::FORBIDDEN,
                mime: "text/plain; charset=utf-8",
                cache_control: "no-store",
                attachment: true,
                disposition: Some("attachment"),
            };
        }
        return AssetPolicy {
            status: StatusCode::OK,
            mime: "application/octet-stream",
            cache_control,
            attachment: true,
            disposition: Some("attachment"),
        };
    }

    AssetPolicy {
        status: StatusCode::OK,
        mime: mime_for(ext),
        cache_control,
        attachment: false,
        disposition: None,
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
    let lower = rel.to_ascii_lowercase();
    !rel.is_empty()
        && !rel.contains('\\')
        && !rel.contains('\0')
        && !rel.starts_with('/')
        && !lower.contains("%2e")
        && !lower.contains("%2f")
        && !lower.contains("%5c")
        && rel.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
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

    if should_render_php_css(rel, &ext, is_spa) {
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
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            css,
        )
            .into_response();
    }

    let Ok(bytes) = tokio::fs::read(&full).await else {
        return not_found();
    };
    let policy = resolve_asset_policy(rel, &ext, &bytes, is_spa);
    if policy.status == StatusCode::FORBIDDEN {
        return (
            StatusCode::FORBIDDEN,
            [
                (header::CONTENT_TYPE, policy.mime),
                (header::CACHE_CONTROL, policy.cache_control),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            "Forbidden",
        )
            .into_response();
    }
    if policy.attachment {
        (
            [
                (header::CONTENT_TYPE, policy.mime),
                (header::CACHE_CONTROL, policy.cache_control),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (
                    header::CONTENT_DISPOSITION,
                    policy.disposition.unwrap_or("attachment"),
                ),
            ],
            bytes,
        )
            .into_response()
    } else {
        (
            [
                (header::CONTENT_TYPE, policy.mime),
                (header::CACHE_CONTROL, policy.cache_control),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            bytes,
        )
            .into_response()
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_rel_rejects_empty_segments_and_traversal() {
        assert!(safe_rel("front/img/user/avatar.png"));
        assert!(!safe_rel(""));
        assert!(!safe_rel("/front/img/user/avatar.png"));
        assert!(!safe_rel("front/img/user//evil.html"));
        assert!(!safe_rel("front//img/user/blogs/evil.svg"));
        assert!(!safe_rel("front/img/user/"));
        assert!(!safe_rel("front/img/user/../evil.html"));
        assert!(!safe_rel("front/img/user/./evil.html"));
        assert!(!safe_rel("front\\img\\user\\evil.html"));
    }

    #[test]
    fn prevtemplate_is_exempt_while_user_uploads_are_guarded() {
        assert!(!is_user_upload_path("front/img/user/prevtemplate/cv-3.svg"));
        assert!(!is_user_upload_path("front/img/user/prevtemplate/vcard-11.svg"));
        assert!(!is_user_upload_path("front/img/user/themes/theme1.jpg"));
        assert!(!is_user_upload_path("front/img/user/cv-templates/cv1.png"));
        assert!(!is_user_upload_path("front/img/user/vcard-templates/v1.png"));
        assert!(is_user_upload_path("front/img/user/avatar.png"));
        assert!(is_user_upload_path("front/img/user/portfolios/evil.svg"));
        assert!(is_user_upload_path("front/img/user/blogs/payload.html"));
        assert!(is_user_upload_path("front/img/user/vcards/card.svg"));
        assert!(is_user_upload_path("front/img/user/cv/pic.png"));
        assert!(is_user_upload_path("front/img/user/qr/code.png"));
        assert!(is_user_upload_path("front/img/user/home_settings/hero.html"));
        assert!(is_user_upload_path("front/img/user/watermark/wm.svg"));
        assert!(is_user_upload_path("front/img/user/footer/badge.html"));
        assert!(is_user_upload_path("front/img/membership/receipt.png"));
        assert!(is_user_upload_path("front/img/blogs/cover.jpg"));
        assert!(is_user_upload_path("front/img/testimonials/t1.png"));
        assert!(is_user_upload_path("front/img/partners/p1.png"));
        assert!(is_user_upload_path("front/img/process/step1.png"));
        assert!(is_user_upload_path("front/img/popups/pop.png"));
        assert!(is_user_upload_path("user/images/achievement/a1.png"));
        assert!(is_user_upload_path("user/gallery/g1.jpg"));
        assert!(is_user_upload_path("user/work-process/w1.png"));
        assert!(is_user_upload_path("admin/img/propics/admin.png"));
    }

    #[test]
    fn upload_policy_handles_valid_and_spoofed_pdfs() {
        let valid_pdf = b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n%%EOF\n";
        let valid = resolve_asset_policy("front/img/user/cv/resume_123.pdf", "pdf", valid_pdf, false);
        assert_eq!(valid.status, StatusCode::OK);
        assert_eq!(valid.mime, "application/pdf");
        assert_eq!(valid.cache_control, "private, max-age=3600");
        assert_eq!(
            valid.disposition,
            Some("attachment; filename=\"resume.pdf\"")
        );

        let spoofed_pdf = b"<html><script>alert(1)</script></html>";
        let spoofed = resolve_asset_policy("front/img/user/cv/evil.pdf", "pdf", spoofed_pdf, false);
        assert_eq!(spoofed.status, StatusCode::FORBIDDEN);
    }

    #[test]
    fn upload_policy_blocks_inline_svg_php_and_spoofed_html_but_allows_prevtemplate_and_valid_png() {
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>";
        let html = b"<!doctype html><script>alert(1)</script>";
        let php = b"<?php echo $_GET['x']; ?>";
        let png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00];

        let exempt = resolve_asset_policy("front/img/user/prevtemplate/cv-3.svg", "svg", svg, false);
        assert_eq!(exempt.mime, "image/svg+xml");
        assert!(!exempt.attachment);

        let user_svg = resolve_asset_policy("front/img/user/portfolios/evil.svg", "svg", svg, false);
        assert_eq!(user_svg.mime, "application/octet-stream");
        assert!(user_svg.attachment);

        assert!(!should_render_php_css("front/img/user/watermark/shell.php", "php", false));
        assert!(should_render_php_css("front/css/style-base-color.php", "php", false));
        let user_php = resolve_asset_policy("front/img/user/watermark/shell.php", "php", php, false);
        assert_eq!(user_php.mime, "application/octet-stream");
        assert!(user_php.attachment);

        let spoofed_png = resolve_asset_policy("front/img/user/blogs/fake.png", "png", html, false);
        assert_eq!(spoofed_png.mime, "application/octet-stream");
        assert!(spoofed_png.attachment);

        let valid_png = resolve_asset_policy("front/img/user/blogs/good.png", "png", &png, false);
        assert_eq!(valid_png.mime, "image/png");
        assert!(!valid_png.attachment);

        let spa_bundle = resolve_asset_policy("assets/index-DqjzznKl.js", "js", b"console.log(1)", true);
        assert_eq!(spa_bundle.cache_control, "public, max-age=31536000, immutable");
    }
}
