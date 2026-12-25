use laravel::axum::http::header::HeaderName;
use laravel::axum::http::HeaderValue;
use laravel::foundation::ApplicationBuilder;
use laravel::http::{Middleware, Next, Request, Response};
use laravel::Application;

use crate::routes;

// --- PART 1 SECURITY HEADERS ---
#[derive(Clone, Copy)]
struct ExtraSecurityHeaders {
    hsts: bool,
}

impl ExtraSecurityHeaders {
    fn from_app_url(url: &str) -> Self {
        Self {
            hsts: url.trim().to_ascii_lowercase().starts_with("https://"),
        }
    }

    fn apply(&self, headers: &mut laravel::axum::http::HeaderMap) {
        headers
            .entry(HeaderName::from_static("referrer-policy"))
            .or_insert(HeaderValue::from_static("strict-origin-when-cross-origin"));
        headers
            .entry(HeaderName::from_static("permissions-policy"))
            .or_insert(HeaderValue::from_static(
                "camera=(), microphone=(), geolocation=()",
            ));
        headers
            .entry(HeaderName::from_static("content-security-policy-report-only"))
            .or_insert(HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'unsafe-inline' https://www.google.com/recaptcha/ https://www.gstatic.com/recaptcha/ https://embed.tawk.to https://*.tawk.to https://*.disqus.com; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' data: https://fonts.gstatic.com; img-src 'self' data: blob: https:; connect-src 'self' https: wss://*.tawk.to; frame-src 'self' https://www.google.com/recaptcha/ https://trustseal.enamad.ir https://*.enamad.ir https://*.tawk.to https://disqus.com; object-src 'none'; base-uri 'self'; frame-ancestors 'self'",
            ));
        if self.hsts {
            headers
                .entry(HeaderName::from_static("strict-transport-security"))
                .or_insert(HeaderValue::from_static(
                    "max-age=31536000; includeSubDomains",
                ));
        }
    }
}

impl Middleware for ExtraSecurityHeaders {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let mut response = next.run(request).await;
        self.apply(response.headers_mut());
        Ok(response)
    }
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_middleware(|middleware, config| {
            let headers = ExtraSecurityHeaders::from_app_url(&config.app.url);
            middleware.global.append(headers);
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .health("/up");
        })
        .booted(|_| async move {
            if let Err(err) = crate::support::migrations::ensure_schema().await {
                tracing::warn!("schema migration warning: {err}");
            }
            Ok(())
        })
}

pub fn create() -> Application {
    configure().create()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_security_headers_sets_hsts_only_on_https() {
        let mut http_headers = laravel::axum::http::HeaderMap::new();
        ExtraSecurityHeaders::from_app_url("http://127.0.0.1:8010").apply(&mut http_headers);
        assert_eq!(
            http_headers.get("referrer-policy").and_then(|v| v.to_str().ok()),
            Some("strict-origin-when-cross-origin")
        );
        assert!(http_headers.get("permissions-policy").is_some());
        assert!(http_headers.get("content-security-policy-report-only").is_some());
        assert!(http_headers.get("strict-transport-security").is_none());

        let mut https_headers = laravel::axum::http::HeaderMap::new();
        ExtraSecurityHeaders::from_app_url("https://proresume.ir").apply(&mut https_headers);
        assert!(https_headers.get("strict-transport-security").is_some());
    }
}
