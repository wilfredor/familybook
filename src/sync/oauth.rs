use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

pub use super::oauth_server;

pub const FAMILYSEARCH_AUTHORIZATION_URL: &str =
    "https://ident.familysearch.org/cis-web/oauth2/v3/authorization";
pub const FAMILYSEARCH_TOKEN_URL: &str = "https://ident.familysearch.org/cis-web/oauth2/v3/token";

#[derive(Debug, Clone)]
pub struct PkceChallenge {
    pub code_verifier: String,
    pub code_challenge: String,
    pub state: String,
}

impl Default for PkceChallenge {
    fn default() -> Self {
        Self::new()
    }
}

impl PkceChallenge {
    #[must_use]
    pub fn new() -> Self {
        let mut verifier_bytes = [0u8; 64];
        rand::rngs::OsRng.fill_bytes(&mut verifier_bytes);
        let code_verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);

        let mut hasher = Sha256::new();
        hasher.update(code_verifier.as_bytes());
        let digest = hasher.finalize();
        let code_challenge = URL_SAFE_NO_PAD.encode(digest);

        let mut state_bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut state_bytes);
        let state = URL_SAFE_NO_PAD.encode(state_bytes);

        Self {
            code_verifier,
            code_challenge,
            state,
        }
    }
}

#[derive(Debug, Clone)]
pub struct OAuthCallback {
    pub code: String,
    pub state: String,
}

pub fn parse_oauth_callback_input(raw_input: &str, redirect_uri: &str) -> Result<OAuthCallback> {
    let redirect_uri =
        reqwest::Url::parse(redirect_uri.trim()).context("parse configured redirect uri")?;
    let callback_url = normalize_callback_input(raw_input, &redirect_uri)?;

    let callback_path = normalize_callback_path(callback_url.path());
    let redirect_path = normalize_callback_path(redirect_uri.path());
    if callback_path != redirect_path {
        bail!("oauth callback path mismatch");
    }

    if redirect_uri.scheme() == "http" || redirect_uri.scheme() == "https" {
        let callback_host = callback_url
            .host_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let redirect_host = redirect_uri
            .host_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if callback_host != redirect_host {
            bail!("oauth callback host mismatch");
        }
        if callback_url.port_or_known_default() != redirect_uri.port_or_known_default() {
            bail!("oauth callback port mismatch");
        }
    }

    let (code, state) = extract_code_state(&callback_url);

    if code.is_empty() || state.is_empty() {
        bail!("oauth callback missing code/state query params");
    }

    Ok(OAuthCallback { code, state })
}

/// Wait for a callback result with timeout
pub async fn wait_for_callback(
    rx: mpsc::Receiver<oauth_server::OAuthCallbackResult>,
    timeout_secs: u64,
) -> Result<OAuthCallback> {
    let mut rx = rx;
    let timeout = std::time::Duration::from_secs(timeout_secs);
    
    match tokio::time::timeout(timeout, rx.recv()).await {
        Ok(Some(result)) => {
            log::info!("OAuth callback received successfully");
            Ok(OAuthCallback {
                code: result.code,
                state: result.state,
            })
        }
        Ok(None) => bail!("oauth callback channel closed"),
        Err(_) => bail!("oauth callback timeout after {} seconds", timeout_secs),
    }
}

fn normalize_callback_input(raw_input: &str, redirect_uri: &reqwest::Url) -> Result<reqwest::Url> {
    let trimmed = raw_input.trim();
    if trimmed.is_empty() {
        bail!("oauth callback is empty");
    }

    if trimmed.contains("://") {
        return reqwest::Url::parse(trimmed).context("parse pasted callback url");
    }

    let mut base = redirect_uri.clone();
    if trimmed.starts_with('?') {
        base.set_query(Some(trimmed.trim_start_matches('?')));
        return Ok(base);
    }

    if trimmed.starts_with('/') {
        return redirect_uri
            .join(trimmed)
            .context("parse callback path against redirect uri");
    }

    if trimmed.starts_with('#') {
        let mut base = redirect_uri.clone();
        base.set_query(Some(trimmed.trim_start_matches('#')));
        return Ok(base);
    } else {
        base.set_query(Some(trimmed));
        Ok(base)
    }
}

fn normalize_callback_path(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() { "/" } else { trimmed }
}

fn extract_code_state(callback_url: &reqwest::Url) -> (String, String) {
    let query_code = callback_url
        .query_pairs()
        .find_map(|(key, value)| (key == "code").then(|| value.into_owned()));
    let query_state = callback_url
        .query_pairs()
        .find_map(|(key, value)| (key == "state").then(|| value.into_owned()));

    if let (Some(code), Some(state)) = (query_code, query_state) {
        return (code, state);
    }

    if let Some(fragment) = callback_url.fragment()
        && let Ok(fragment_url) = reqwest::Url::parse(&format!("https://dummy.invalid/?{fragment}"))
    {
        let fragment_code = fragment_url
            .query_pairs()
            .find_map(|(key, value)| (key == "code").then(|| value.into_owned()));
        let fragment_state = fragment_url
            .query_pairs()
            .find_map(|(key, value)| (key == "state").then(|| value.into_owned()));
        if let (Some(code), Some(state)) = (fragment_code, fragment_state) {
            return (code, state);
        }
    }

    (String::new(), String::new())
}

#[cfg(test)]
mod tests {
    use super::parse_oauth_callback_input;

    #[test]
    fn parse_oauth_callback_input_accepts_full_url() {
        let callback = parse_oauth_callback_input(
            "http://127.0.0.1:53682/callback?code=abc123&state=xyz789",
            "http://127.0.0.1:53682/callback",
        )
        .expect("parse callback");

        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }

    #[test]
    fn parse_oauth_callback_input_accepts_query_only() {
        let callback = parse_oauth_callback_input(
            "code=abc123&state=xyz789",
            "http://127.0.0.1:53682/callback",
        )
        .expect("parse callback");

        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }

    #[test]
    fn parse_oauth_callback_input_accepts_fragment_pairs() {
        let callback = parse_oauth_callback_input(
            "http://127.0.0.1:53682/callback#code=abc123&state=xyz789",
            "http://127.0.0.1:53682/callback",
        )
        .expect("parse callback");

        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }

    #[test]
    fn parse_oauth_callback_input_accepts_hash_only_fragment_input() {
        let callback = parse_oauth_callback_input(
            "#code=abc123&state=xyz789",
            "http://127.0.0.1:53682/callback",
        )
        .expect("parse callback");

        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }

    #[test]
    fn parse_oauth_callback_input_accepts_path_with_query() {
        let callback = parse_oauth_callback_input(
            "/callback?code=abc123&state=xyz789",
            "http://127.0.0.1:53682/callback",
        )
        .expect("parse callback");

        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }

    #[test]
    fn parse_oauth_callback_input_accepts_custom_scheme_url() {
        let callback = parse_oauth_callback_input(
            "familybook://oauth/callback?code=abc123&state=xyz789",
            "familybook://oauth/callback",
        )
        .expect("parse callback");

        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }

    #[test]
    fn parse_oauth_callback_input_accepts_query_only_with_custom_scheme_redirect() {
        let callback =
            parse_oauth_callback_input("code=abc123&state=xyz789", "familybook://oauth/callback")
                .expect("parse callback");

        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }

    #[test]
    fn parse_oauth_callback_input_ignores_trailing_slash_difference() {
        let callback = parse_oauth_callback_input(
            "http://127.0.0.1:53682/callback/?code=abc123&state=xyz789",
            "http://127.0.0.1:53682/callback",
        )
        .expect("parse callback");

        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }
}
