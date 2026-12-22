//! Configuration loading. Port of the profile resolution in `lib/config.js`.
//!
//! Resolution order for the profile: `--profile` > `CONFLUENCE_PROFILE` >
//! `activeProfile` in config.json > `default`. Environment variables
//! `CONFLUENCE_DOMAIN` (with a token) take precedence over the file.

use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

pub const DEFAULT_PROFILE: &str = "default";

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub domain: String,
    pub protocol: String,
    pub api_path: String,
    pub auth_type: String,
    pub email: Option<String>,
    pub token: Option<String>,
    pub cookie: Option<String>,
    pub read_only: bool,
}

/// Directory holding config.json. Mirrors `resolveConfigDir` in `lib/config.js`.
pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CONFLUENCE_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let legacy = home.join(".confluence-cli");
    let xdg_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    let xdg = xdg_home.join("confluence-cli");
    if legacy.exists() && !xdg.exists() {
        return legacy;
    }
    xdg
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

/// Strip the scheme and any trailing slashes, keeping a context path.
pub fn normalize_domain(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_scheme = strip_scheme(trimmed);
    without_scheme.trim_end_matches('/').to_string()
}

fn strip_scheme(raw: &str) -> &str {
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("https://") {
        &raw[8..]
    } else if lower.starts_with("http://") {
        &raw[7..]
    } else {
        raw
    }
}

pub fn normalize_protocol(raw: Option<&str>) -> String {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "http" => "http".to_string(),
        _ => "https".to_string(),
    }
}

/// Mirrors `inferApiPath`: Atlassian Cloud uses `/wiki/rest/api`, others `/rest/api`.
pub fn infer_api_path(domain: &str) -> String {
    let host = domain
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.ends_with(".atlassian.net") {
        "/wiki/rest/api".to_string()
    } else {
        "/rest/api".to_string()
    }
}

pub fn normalize_api_path(raw: Option<&str>, domain: &str) -> Result<String, String> {
    let trimmed = raw.unwrap_or("").trim();
    if trimmed.is_empty() {
        return Ok(infer_api_path(domain));
    }
    if !trimmed.starts_with('/') {
        return Err("Confluence API path must start with \"/\".".to_string());
    }
    let without_trailing = trimmed.trim_end_matches('/');
    if without_trailing.is_empty() {
        Ok(infer_api_path(domain))
    } else {
        Ok(without_trailing.to_string())
    }
}

fn str_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
}

/// Parse a config.json document into named profiles and the active profile name.
/// Accepts the legacy flat format (top-level `domain`, no `profiles`).
pub fn parse_config(raw: &Value) -> (String, HashMap<String, Value>) {
    if raw.get("domain").is_some() && raw.get("profiles").is_none() {
        let mut profiles = HashMap::new();
        profiles.insert(DEFAULT_PROFILE.to_string(), raw.clone());
        return (DEFAULT_PROFILE.to_string(), profiles);
    }
    let active = str_field(raw, "activeProfile").unwrap_or_else(|| DEFAULT_PROFILE.to_string());
    let profiles = raw
        .get("profiles")
        .and_then(Value::as_object)
        .map(|map| map.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    (active, profiles)
}

fn profile_from_value(value: &Value) -> Result<Profile, String> {
    let domain = str_field(value, "domain").ok_or_else(|| "No domain configured for this profile.".to_string())?;
    let domain = normalize_domain(&domain);
    let api_path = normalize_api_path(str_field(value, "apiPath").as_deref(), &domain)?;
    let auth_type = str_field(value, "authType")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "basic".to_string());
    Ok(Profile {
        domain,
        protocol: normalize_protocol(str_field(value, "protocol").as_deref()),
        api_path,
        auth_type,
        email: str_field(value, "email"),
        token: str_field(value, "token"),
        cookie: str_field(value, "cookie"),
        read_only: value.get("readOnly").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// Load the effective profile. `profile_flag` is the `--profile` value.
pub fn load_profile(profile_flag: Option<&str>) -> Result<Profile, String> {
    if let Some(profile) = profile_from_env()? {
        return Ok(profile);
    }

    let file = config_file();
    if !file.exists() {
        return Err("No configuration found! Run \"confluence init\" first.".to_string());
    }
    let text = std::fs::read_to_string(&file).map_err(|e| format!("Failed to read {}: {e}", file.display()))?;
    let raw: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Failed to parse config file at {}: {e}", file.display()))?;
    let (active, profiles) = parse_config(&raw);

    let wanted = profile_flag
        .map(str::to_string)
        .or_else(|| std::env::var("CONFLUENCE_PROFILE").ok().filter(|s| !s.is_empty()))
        .unwrap_or(active);
    let value = profiles
        .get(&wanted)
        .ok_or_else(|| format!("Profile \"{wanted}\" not found."))?;
    profile_from_value(value)
}

/// Build a profile from `CONFLUENCE_*` variables when a domain and credentials are set.
fn profile_from_env() -> Result<Option<Profile>, String> {
    let env = |name: &str| std::env::var(name).ok().filter(|s| !s.trim().is_empty());
    let domain = env("CONFLUENCE_DOMAIN").or_else(|| env("CONFLUENCE_HOST"));
    let token = env("CONFLUENCE_API_TOKEN").or_else(|| env("CONFLUENCE_PASSWORD"));
    let cookie = env("CONFLUENCE_COOKIE");
    let auth_type = env("CONFLUENCE_AUTH_TYPE").map(|s| s.trim().to_ascii_lowercase());
    let has_auth = token.is_some() || cookie.is_some() || matches!(auth_type.as_deref(), Some("none"));

    let Some(domain) = domain.filter(|_| has_auth) else {
        return Ok(None);
    };
    let domain = normalize_domain(&domain);
    let api_path = normalize_api_path(env("CONFLUENCE_API_PATH").as_deref(), &domain)?;
    let auth_type = auth_type.unwrap_or_else(|| {
        if token.is_none() && cookie.is_some() { "cookie".to_string() } else { "basic".to_string() }
    });
    Ok(Some(Profile {
        domain,
        protocol: normalize_protocol(env("CONFLUENCE_PROTOCOL").as_deref()),
        api_path,
        auth_type,
        email: env("CONFLUENCE_EMAIL").or_else(|| env("CONFLUENCE_USERNAME")).map(|s| s.trim().to_string()),
        token: token.map(|s| s.trim().to_string()),
        cookie: cookie.map(|s| s.trim().to_string()),
        read_only: env("CONFLUENCE_READ_ONLY").as_deref() == Some("true"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn domain_strips_scheme_and_slashes() {
        assert_eq!(normalize_domain(" https://example.atlassian.net/ "), "example.atlassian.net");
        assert_eq!(normalize_domain("HTTP://wiki.local/confluence/"), "wiki.local/confluence");
    }

    #[test]
    fn protocol_defaults_to_https() {
        assert_eq!(normalize_protocol(None), "https");
        assert_eq!(normalize_protocol(Some("HTTP")), "http");
        assert_eq!(normalize_protocol(Some("ftp")), "https");
    }

    #[test]
    fn api_path_inferred_from_domain() {
        assert_eq!(infer_api_path("acme.atlassian.net"), "/wiki/rest/api");
        assert_eq!(infer_api_path("wiki.internal"), "/rest/api");
        assert!(normalize_api_path(Some("rest/api"), "x").is_err());
        assert_eq!(normalize_api_path(Some("/custom/rest/api/"), "x").unwrap(), "/custom/rest/api");
    }

    #[test]
    fn legacy_flat_config_becomes_default_profile() {
        let raw = json!({ "domain": "wiki.internal", "token": "t" });
        let (active, profiles) = parse_config(&raw);
        assert_eq!(active, DEFAULT_PROFILE);
        assert!(profiles.contains_key(DEFAULT_PROFILE));
    }

    #[test]
    fn multi_profile_config_uses_active_profile() {
        let raw = json!({
            "activeProfile": "work",
            "profiles": { "work": { "domain": "a.atlassian.net" }, "home": { "domain": "b" } }
        });
        let (active, profiles) = parse_config(&raw);
        assert_eq!(active, "work");
        assert_eq!(profiles.len(), 2);
        let profile = profile_from_value(&profiles["work"]).unwrap();
        assert_eq!(profile.api_path, "/wiki/rest/api");
        assert_eq!(profile.auth_type, "basic");
    }
}
