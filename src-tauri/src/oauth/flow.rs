use base64::Engine;
use sha2::{Digest, Sha256};

use super::config::Config;
use crate::error::{Error, Result};

pub(super) fn url_safe(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// A random URL-safe string (PKCE verifier, state).
pub fn random_token() -> Result<String> {
    let mut bytes = [0u8; 48];
    getrandom::fill(&mut bytes).map_err(|e| Error(format!("No random numbers available: {e}")))?;
    Ok(url_safe(&bytes))
}

pub fn challenge_for(verifier: &str) -> String {
    url_safe(&Sha256::digest(verifier.as_bytes()))
}

/// The address to open in the browser. `address` is a login hint, empty for none.
pub fn authorize_url(
    config: &Config,
    redirect_uri: &str,
    challenge: &str,
    state: &str,
    nonce: &str,
    address: &str,
) -> Result<String> {
    let mut params = vec![
        ("client_id", config.client_id.as_str()),
        ("redirect_uri", redirect_uri),
        ("response_type", "code"),
        ("scope", config.scope.as_str()),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("state", state),
        ("nonce", nonce),
    ];
    // A new account has no address yet: the provider's page asks for it.
    if !address.is_empty() {
        params.push(("login_hint", address));
    }
    params.extend_from_slice(config.extra);
    Ok(reqwest::Url::parse_with_params(&config.auth_url, &params)?.to_string())
}
