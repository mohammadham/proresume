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
}
