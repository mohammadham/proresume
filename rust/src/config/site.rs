use laravel::config::Section;

/// Application settings read from the environment (`.env`).
#[derive(Clone, Section)]
pub struct Site {
    /// Public base URL of this Rust app (no trailing slash).
    #[env("APP_URL", default = "http://127.0.0.1:8010")]
    pub url: String,

    /// Host used in short profile links (`//{host}/{username}`).
    #[env("WEBSITE_HOST", default = "localhost")]
    pub website_host: String,

    /// VAPID public key for web push.
    #[env("VAPID_PUBLIC_KEY", default = "")]
    pub vapid_public_key: String,
}

impl Site {
    pub fn base_url(&self) -> String {
        self.url.trim_end_matches('/').to_string()
    }

    pub fn details_url(&self, username: &str) -> String {
        format!("//{}/{}", self.website_host, username)
    }

    pub fn asset(&self, path: &str) -> String {
        format!("{}/{}", self.base_url(), path.trim_start_matches('/'))
    }

    /// Extract a trusted hostname from `WEBSITE_HOST` or `APP_URL` (never from request `Host`).
    pub fn safe_host(&self) -> String {
        fn clean_host(raw: &str) -> Option<String> {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return None;
            }
            let without_scheme = trimmed
                .split_once("://")
                .map(|(_, rest)| rest)
                .unwrap_or(trimmed);
            let authority = without_scheme.split('/').next().unwrap_or("");
            let host = authority.split(':').next().unwrap_or("").trim();
            if host.is_empty() || host.chars().any(char::is_whitespace) {
                None
            } else {
                Some(host.to_ascii_lowercase())
            }
        }

        clean_host(&self.website_host)
            .or_else(|| clean_host(&self.url))
            .unwrap_or_else(|| "localhost".to_string())
    }
}
