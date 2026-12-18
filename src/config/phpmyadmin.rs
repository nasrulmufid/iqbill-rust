use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct PhpMyAdminConfig {
    #[env("PHPMYADMIN_ENABLED")]
    pub enabled_raw: Option<String>,
    #[env("PHPMYADMIN_INTERNAL_URL")]
    pub internal_url_raw: Option<String>,
    #[env("PHPMYADMIN_TOKEN_TTL_MINUTES")]
    pub token_ttl_minutes_raw: Option<i64>,
}

impl PhpMyAdminConfig {
    pub fn is_enabled(&self) -> bool {
        self.enabled_raw
            .as_deref()
            .map(|v| {
                !matches!(
                    v.trim().to_ascii_lowercase().as_str(),
                    "0" | "false" | "no" | "off"
                )
            })
            .unwrap_or(true)
    }

    pub fn internal_url(&self) -> String {
        self.internal_url_raw
            .as_deref()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "http://phpmyadmin:80".to_string())
    }

    pub fn token_ttl_minutes(&self) -> i64 {
        self.token_ttl_minutes_raw.unwrap_or(30).clamp(5, 240)
    }
}
