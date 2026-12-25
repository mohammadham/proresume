use laravel::axum::http::HeaderValue;
use laravel::config::cors::{Allowed, Cors};
use laravel::config::{self, Env};
use laravel::time::ToSpan;

fn parse_allowed_origins(raw: Option<String>, app_url: Option<String>) -> Allowed<HeaderValue> {
    if let Some(raw_val) = raw {
        let trimmed = raw_val.trim();
        if trimmed == "*" {
            return Allowed::Any;
        }
        let origins: Vec<HeaderValue> = trimmed
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .filter_map(|s| HeaderValue::from_str(s).ok())
            .collect();
        if !origins.is_empty() {
            return Allowed::Only(origins);
        }
    }

    let mut defaults = Vec::new();
    if let Some(url) = app_url {
        let origin = url.trim().trim_end_matches('/');
        if let Ok(hv) = HeaderValue::from_str(origin) {
            defaults.push(hv);
        }
    }
    for fallback in ["http://127.0.0.1:8010", "http://localhost:8010"] {
        if let Ok(hv) = HeaderValue::from_str(fallback) {
            if !defaults.contains(&hv) {
                defaults.push(hv);
            }
        }
    }
    Allowed::Only(defaults)
}

#[config::section]
fn cors(env: &Env) -> Cors {
    let origins = parse_allowed_origins(
        env.get::<String>("CORS_ALLOWED_ORIGINS"),
        env.get::<String>("APP_URL"),
    );
    Cors {
        paths: vec!["api/*".to_owned()],
        methods: Allowed::Any,
        origins,
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: Vec::new(),
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_allowed_origins_handles_allowlist_wildcard_and_default() {
        assert_eq!(
            parse_allowed_origins(Some("*".into()), None),
            Allowed::Any
        );
        let list = parse_allowed_origins(
            Some("https://app.proresume.ir, https://proresume.ir".into()),
            None,
        );
        match list {
            Allowed::Only(items) => {
                assert_eq!(items.len(), 2);
                assert_eq!(items[0], HeaderValue::from_static("https://app.proresume.ir"));
                assert_eq!(items[1], HeaderValue::from_static("https://proresume.ir"));
            }
            Allowed::Any => panic!("expected explicit allowlist"),
        }

        let def = parse_allowed_origins(None, Some("https://proresume.ir/".into()));
        match def {
            Allowed::Only(items) => {
                assert!(items.contains(&HeaderValue::from_static("https://proresume.ir")));
            }
            Allowed::Any => panic!("expected default allowlist"),
        }
    }
}
