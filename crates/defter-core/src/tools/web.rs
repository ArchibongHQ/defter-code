//! `fetch` and `websearch` tools (plan §2.5).
//!
//! * `fetch`: `reqwest` + text extraction. Scripts/styles are stripped,
//!   size is capped, and fetched JavaScript is never executed — the
//!   response is treated as inert text.
//! * `websearch`: thin `reqwest` clients to Brave / Tavily / Exa. The
//!   API key comes from config or the environment only, is never logged,
//!   and results are cached (SQLite with a TTL at integration via the
//!   [`WebSearchCache`](super::dispatchers::WebSearchCache) trait; an
//!   in-memory TTL cache is the default until then).
//!
//! No API keys appear in code, logs, or the database: keys are read from
//! `ToolConfig.websearch_api_key` or the per-provider environment
//! variables and are only ever sent as a request header/body field.

use std::time::Duration;

use anyhow::{Result, anyhow};
use reqwest::Client;
use serde_json::Value;

use super::bounding::{DEFAULT_MAX_OUTPUT_BYTES, cap_text};
use super::dispatchers::WebSearchCache;

/// Maximum bytes read from a fetched page (1 MB; the returned text is
/// then bounded again by the standard output cap).
pub const MAX_FETCH_BYTES: usize = 1_000_000;
/// Default cache TTL for websearch results (1 hour).
pub const WEBSEARCH_CACHE_TTL: Duration = Duration::from_secs(3600);

/// Supported websearch providers (plan §2.5). The key is user-configured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WebSearchProvider {
    #[default]
    Brave,
    Tavily,
    Exa,
}

impl WebSearchProvider {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "brave" => Some(WebSearchProvider::Brave),
            "tavily" => Some(WebSearchProvider::Tavily),
            "exa" => Some(WebSearchProvider::Exa),
            _ => None,
        }
    }

    /// Environment variable holding this provider's key.
    pub fn env_var(self) -> &'static str {
        match self {
            WebSearchProvider::Brave => "BRAVE_API_KEY",
            WebSearchProvider::Tavily => "TAVILY_API_KEY",
            WebSearchProvider::Exa => "EXA_API_KEY",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            WebSearchProvider::Brave => "brave",
            WebSearchProvider::Tavily => "tavily",
            WebSearchProvider::Exa => "exa",
        }
    }
}

/// One websearch result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WebResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// Fetch `url` and return extracted text (bounded). Follows up to 5
/// redirects; never follows redirects on authenticated requests (this
/// client sends no auth, so the rule is satisfied by construction).
/// Non-text content types are rejected.
pub async fn fetch_url(client: &Client, url: &str) -> Result<(String, bool, u64)> {
    let parsed = reqwest::Url::parse(url).map_err(|e| anyhow!("invalid URL `{url}`: {e}"))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(anyhow!("fetch supports http(s) URLs only: `{url}`"));
    }
    let mut response = client
        .get(parsed.clone())
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| anyhow!("fetch `{url}` failed: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(anyhow!("fetch `{url}` returned HTTP {status}"));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let is_text = content_type.is_empty()
        || content_type.contains("text/")
        || content_type.contains("json")
        || content_type.contains("xml");
    if !is_text {
        return Err(anyhow!(
            "fetch `{url}` returned non-text content type `{content_type}`"
        ));
    }
    let final_url = response.url().clone();
    // Read with a hard cap instead of buffering an unbounded body.
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                let remaining = MAX_FETCH_BYTES.saturating_sub(bytes.len());
                if remaining == 0 {
                    break;
                }
                bytes.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
            }
            Ok(None) => break,
            Err(e) => return Err(anyhow!("fetch `{url}` read failed: {e}")),
        }
    }
    let raw = String::from_utf8_lossy(&bytes).into_owned();
    let text = if content_type.contains("html") || looks_like_html(&raw) {
        strip_html(&raw)
    } else {
        raw
    };
    let mut out = format!("[fetched {final_url} — HTTP {status}]\n{text}");
    let bounded = cap_text(&out, DEFAULT_MAX_OUTPUT_BYTES);
    out = bounded.text;
    Ok((out, bounded.truncated, bounded.truncated_bytes))
}

fn looks_like_html(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("<html") || lower.contains("<body") || lower.contains("<div")
}

/// Strip HTML to plain text: remove `<script>`/`<style>` blocks and
/// comments entirely, drop all other tags, decode common entities, and
/// collapse whitespace. The input is never executed.
pub fn strip_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let bytes = html.as_bytes();
    let mut i = 0;
    let mut skip_tag: Option<&str> = None; // "script" or "style"
    while i < bytes.len() {
        if let Some(tag) = skip_tag {
            // Look for the closing tag.
            let close = format!("</{tag}");
            let rest = &html[i..];
            if let Some(pos) = rest.to_ascii_lowercase().find(&close) {
                let after = &rest[pos + close.len()..];
                if let Some(gt) = after.find('>') {
                    i += pos + close.len() + gt + 1;
                    skip_tag = None;
                    continue;
                }
            }
            break; // Unclosed script/style: drop the rest.
        }
        if html[i..].starts_with("<!--") {
            match html[i + 4..].find("-->") {
                Some(end) => {
                    i += 4 + end + 3;
                    continue;
                }
                None => break,
            }
        }
        if bytes[i] == b'<' {
            // Tag start: find the end, detect script/style opens.
            match html[i..].find('>') {
                Some(gt) => {
                    let tag_text = &html[i + 1..i + gt];
                    let name = tag_text
                        .trim_start_matches('/')
                        .split(|c: char| c.is_whitespace() || c == '/')
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if !tag_text.starts_with('/') && (name == "script" || name == "style") {
                        skip_tag = Some(if name == "script" { "script" } else { "style" });
                    }
                    // Block-ish tags become a space so words do not join.
                    if matches!(
                        name.as_str(),
                        "p" | "div" | "br" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                    ) {
                        out.push(' ');
                    }
                    i += gt + 1;
                    continue;
                }
                None => break,
            }
        }
        if bytes[i] == b'&'
            && let Some(semi) = html[i..].find(';')
            && semi <= 10
        {
            let entity = &html[i + 1..i + semi];
            let decoded = match entity {
                "amp" => Some("&".to_string()),
                "lt" => Some("<".to_string()),
                "gt" => Some(">".to_string()),
                "quot" => Some("\"".to_string()),
                "apos" => Some("'".to_string()),
                "nbsp" => Some(" ".to_string()),
                _ => entity.strip_prefix('#').and_then(|num| {
                    let (digits, radix) =
                        match num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                            Some(hex) => (hex, 16),
                            None => (num, 10),
                        };
                    u32::from_str_radix(digits, radix)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string())
                }),
            };
            if let Some(d) = decoded {
                out.push_str(&d);
                i += semi + 1;
                continue;
            }
        }
        // Copy one UTF-8 char.
        let ch_len = utf8_len(bytes[i]);
        let end = (i + ch_len).min(bytes.len());
        out.push_str(&html[i..end]);
        i = end;
    }
    // Collapse whitespace runs.
    let mut collapsed = String::with_capacity(out.len());
    let mut last_space = true; // trim leading whitespace
    for ch in out.chars() {
        if ch.is_whitespace() {
            if !last_space {
                collapsed.push(' ');
                last_space = true;
            }
        } else {
            collapsed.push(ch);
            last_space = false;
        }
    }
    collapsed.trim_end().to_string()
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >> 5 == 0b110 {
        2
    } else if first >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

/// Run a websearch query through `provider`, using `cache` when a fresh
/// entry exists. `api_key` must be supplied by the caller (config/env);
/// it is never logged and never stored by this function.
pub async fn websearch(
    client: &Client,
    cache: &dyn WebSearchCache,
    provider: WebSearchProvider,
    api_key: &str,
    query: &str,
    max_results: usize,
) -> Result<(Vec<WebResult>, bool)> {
    if api_key.is_empty() {
        return Err(anyhow!(
            "no websearch API key configured for {} (set {} or configure websearch_api_key)",
            provider.name(),
            provider.env_var()
        ));
    }
    let cache_key = format!("{}:{query}", provider.name());
    if let Some(cached) = cache.get(&cache_key) {
        let results: Vec<WebResult> = serde_json::from_str(&cached).unwrap_or_default();
        if !results.is_empty() {
            return Ok((results, true));
        }
    }
    let results = match provider {
        WebSearchProvider::Brave => search_brave(client, api_key, query, max_results).await?,
        WebSearchProvider::Tavily => search_tavily(client, api_key, query, max_results).await?,
        WebSearchProvider::Exa => search_exa(client, api_key, query, max_results).await?,
    };
    if let Ok(serialised) = serde_json::to_string(&results) {
        cache.put(&cache_key, serialised, WEBSEARCH_CACHE_TTL);
    }
    Ok((results, false))
}

async fn search_brave(
    client: &Client,
    api_key: &str,
    query: &str,
    max_results: usize,
) -> Result<Vec<WebResult>> {
    let response = client
        .get("https://api.search.brave.com/res/v1/web/search")
        .query(&[("q", query), ("count", &max_results.to_string())])
        .header("X-Subscription-Token", api_key)
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| anyhow!("brave search failed: {e}"))?;
    check_status(&response, "brave")?;
    let body: Value = response
        .json()
        .await
        .map_err(|e| anyhow!("brave search: bad JSON: {e}"))?;
    let mut out = Vec::new();
    if let Some(results) = body
        .get("web")
        .and_then(|w| w.get("results"))
        .and_then(|r| r.as_array())
    {
        for r in results.iter().take(max_results) {
            out.push(WebResult {
                title: str_field(r, "title"),
                url: str_field(r, "url"),
                snippet: str_field(r, "description"),
            });
        }
    }
    Ok(out)
}

async fn search_tavily(
    client: &Client,
    api_key: &str,
    query: &str,
    max_results: usize,
) -> Result<Vec<WebResult>> {
    let response = client
        .post("https://api.tavily.com/search")
        .json(&serde_json::json!({
            "api_key": api_key,
            "query": query,
            "max_results": max_results,
            "search_depth": "basic",
        }))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| anyhow!("tavily search failed: {e}"))?;
    check_status(&response, "tavily")?;
    let body: Value = response
        .json()
        .await
        .map_err(|e| anyhow!("tavily search: bad JSON: {e}"))?;
    let mut out = Vec::new();
    if let Some(results) = body.get("results").and_then(|r| r.as_array()) {
        for r in results.iter().take(max_results) {
            out.push(WebResult {
                title: str_field(r, "title"),
                url: str_field(r, "url"),
                snippet: str_field(r, "content"),
            });
        }
    }
    Ok(out)
}

async fn search_exa(
    client: &Client,
    api_key: &str,
    query: &str,
    max_results: usize,
) -> Result<Vec<WebResult>> {
    let response = client
        .post("https://api.exa.ai/search")
        .header("x-api-key", api_key)
        .json(&serde_json::json!({
            "query": query,
            "numResults": max_results,
        }))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| anyhow!("exa search failed: {e}"))?;
    check_status(&response, "exa")?;
    let body: Value = response
        .json()
        .await
        .map_err(|e| anyhow!("exa search: bad JSON: {e}"))?;
    let mut out = Vec::new();
    if let Some(results) = body.get("results").and_then(|r| r.as_array()) {
        for r in results.iter().take(max_results) {
            out.push(WebResult {
                title: str_field(r, "title"),
                url: str_field(r, "url"),
                snippet: str_field(r, "text"),
            });
        }
    }
    Ok(out)
}

fn check_status(response: &reqwest::Response, provider: &str) -> Result<()> {
    let status = response.status();
    if status.is_success() {
        Ok(())
    } else if status.as_u16() == 401 || status.as_u16() == 403 {
        // Deliberately vague: never echo bodies that might contain key
        // material, and never log the key.
        Err(anyhow!(
            "{provider} search rejected the request (HTTP {status}); check the configured API key"
        ))
    } else {
        Err(anyhow!("{provider} search returned HTTP {status}"))
    }
}

fn str_field(value: &Value, field: &str) -> String {
    value
        .get(field)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

/// Render websearch results into bounded tool-result text.
pub fn render_web_results(
    results: &[WebResult],
    query: &str,
    provider: WebSearchProvider,
    from_cache: bool,
    max_bytes: usize,
) -> (String, bool) {
    let mut text = format!(
        "Web search ({}) for `{query}`{}:\n",
        provider.name(),
        if from_cache { " [cached]" } else { "" }
    );
    if results.is_empty() {
        text.push_str("No results.\n");
    }
    for (i, r) in results.iter().enumerate() {
        text.push_str(&format!(
            "{}. {} — {}\n   {}\n",
            i + 1,
            r.title,
            r.url,
            r.snippet
        ));
    }
    let bounded = cap_text(&text, max_bytes);
    (bounded.text, bounded.truncated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_html_removes_scripts_styles_and_tags() {
        let html = r#"<html><head><style>.x{color:red}</style><script>alert(1)</script></head><body><h1>Title</h1><p>Hello <b>world</b> &amp; friends.</p></body></html>"#;
        let text = strip_html(html);
        assert!(!text.contains("alert"));
        assert!(!text.contains("color:red"));
        assert!(!text.contains('<'));
        assert_eq!(text, "Title Hello world & friends.");
    }

    #[test]
    fn strip_html_decodes_entities() {
        assert_eq!(strip_html("a &lt;b&gt; &quot;q&quot;"), "a <b> \"q\"");
    }

    #[test]
    fn provider_env_vars() {
        assert_eq!(WebSearchProvider::Brave.env_var(), "BRAVE_API_KEY");
        assert_eq!(
            WebSearchProvider::from_name("tavily"),
            Some(WebSearchProvider::Tavily)
        );
        assert_eq!(WebSearchProvider::from_name("nope"), None);
    }
}
