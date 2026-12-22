//! Confluence REST client. Port of the read path in `lib/confluence-client.js`.

use crate::config::Profile;
use base64::Engine;
use serde_json::Value;

pub struct Client {
    base_url: String,
    authorization: Option<String>,
    cookie: Option<String>,
    http: reqwest::blocking::Client,
}

impl Client {
    pub fn new(profile: &Profile) -> Result<Self, String> {
        let authorization = match profile.auth_type.as_str() {
            "basic" => {
                let email = profile
                    .email
                    .as_deref()
                    .ok_or("Basic authentication requires an email address or username.")?;
                let token = profile.token.as_deref().unwrap_or("");
                let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{email}:{token}"));
                Some(format!("Basic {encoded}"))
            }
            "bearer" => {
                let token = profile.token.as_deref().ok_or("Bearer authentication requires a token.")?;
                Some(format!("Bearer {token}"))
            }
            "cookie" => None,
            "none" => None,
            other => return Err(format!("Auth type \"{other}\" is not supported by the Rust CLI yet.")),
        };
        let http = reqwest::blocking::Client::builder()
            .user_agent(concat!("confluence-cli/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            base_url: format!("{}://{}{}", profile.protocol, profile.domain, profile.api_path),
            authorization,
            cookie: profile.cookie.clone(),
            http,
        })
    }

    /// GET `path` under the REST base URL and return the parsed JSON body.
    pub fn get_json(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, String> {
        let url = format!("{}{}", self.base_url, path);
        let mut request = self.http.get(&url).query(query).header("Accept", "application/json");
        if let Some(auth) = &self.authorization {
            request = request.header("Authorization", auth);
        }
        if let Some(cookie) = &self.cookie {
            request = request.header("Cookie", cookie);
        }
        let response = request.send().map_err(|e| e.to_string())?;
        let status = response.status();
        let body = response.text().map_err(|e| e.to_string())?;
        if !status.is_success() {
            let detail = if body.trim().is_empty() { String::new() } else { format!("\nAPI response: {body}") };
            return Err(format!("Request failed with status code {}{detail}", status.as_u16()));
        }
        serde_json::from_str(&body).map_err(|e| format!("Invalid JSON from Confluence: {e}"))
    }

    /// Fetch one page with the given `expand` list (Node `fetchContent`).
    pub fn get_content(&self, page_id: &str, expand: &str) -> Result<Value, String> {
        self.get_json(&format!("/content/{page_id}"), &[("expand", expand)])
    }

    /// Return the storage-format body of a page (Node `readPage` with `storage`/`html`).
    pub fn read_storage_body(&self, page_id: &str) -> Result<String, String> {
        let content = self.get_content(page_id, "body.storage")?;
        content
            .pointer("/body/storage/value")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                format!("Page {page_id} has no readable body (it may be a folder or an unsupported content type).")
            })
    }
}

/// Resolve a page ID or Confluence page URL to its numeric ID.
/// Mirrors the `pageId=` and `/pages/<id>` cases of `extractPageId`.
pub fn extract_page_id(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Ok(trimmed.to_string());
    }
    if let Some(id) = digits_after(trimmed, "pageId=") {
        return Ok(id);
    }
    if let Some(id) = digits_after(trimmed, "/pages/") {
        return Ok(id);
    }
    Err(format!("Could not determine a page ID from \"{input}\"."))
}

fn digits_after(haystack: &str, marker: &str) -> Option<String> {
    let start = haystack.find(marker)? + marker.len();
    let digits: String = haystack[start..].chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() { None } else { Some(digits) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_id_from_plain_number_and_urls() {
        assert_eq!(extract_page_id("12345").unwrap(), "12345");
        assert_eq!(
            extract_page_id("https://acme.atlassian.net/wiki/spaces/ENG/pages/98765/Title").unwrap(),
            "98765"
        );
        assert_eq!(extract_page_id("https://wiki/viewpage.action?pageId=42").unwrap(), "42");
        assert!(extract_page_id("not-a-page").is_err());
    }
}
