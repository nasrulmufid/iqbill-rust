use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct TrustedHosts {
    #[env("APP_TRUSTED_HOSTS")]
    pub hosts: Option<String>,
}

impl TrustedHosts {
    pub fn resolve(&self, app_url: &str) -> Option<Vec<String>> {
        let raw = self.hosts.as_deref()?.trim();
        if raw.is_empty() {
            return None;
        }

        let mut entries: Vec<String> = raw
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(normalize_host)
            .filter(|entry| !entry.is_empty())
            .collect();

        if entries.is_empty() {
            return None;
        }

        if entries.iter().any(|entry| entry == "*") {
            return Some(vec!["*".to_owned()]);
        }

        // Always keep APP_URL's host trusted so extra hosts never lock out the primary URL...
        let app_host = normalize_host(app_url);
        if !app_host.is_empty() && !entries.iter().any(|entry| entry.eq_ignore_ascii_case(&app_host)) {
            entries.push(app_host);
        }

        Some(entries)
    }
}

fn normalize_host(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed == "*" || trimmed.starts_with("*.") {
        return trimmed.to_ascii_lowercase();
    }

    let authority = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let authority = authority.split(['/', '?', '#']).next().unwrap_or_default();

    let host = authority.strip_prefix('[').map_or_else(
        || authority.split(':').next().unwrap_or_default(),
        |rest| {
            rest.split_once(']')
                .map_or(authority, |(ip, _)| &authority[..ip.len() + 2])
        },
    );

    host.to_ascii_lowercase()
}
