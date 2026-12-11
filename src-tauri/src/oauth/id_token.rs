use base64::Engine;
use serde::Deserialize;

use super::config::Config;
use crate::error::{Error, Result};
use crate::model::Provider;

/// How far this computer's clock may be from the provider's when reading an identity.
pub(super) const CLOCK_SKEW_SECS: u64 = 5 * 60;

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize)]
struct IdentityClaims {
    iss: String,
    aud: Audience,
    sub: String,
    exp: u64,
    iat: u64,
    nonce: String,
    #[serde(default)]
    azp: Option<String>,
    #[serde(default)]
    tid: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    email_verified: Option<bool>,
    #[serde(default)]
    preferred_username: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

/// Who signed in, as the provider's validated identity says: the mailbox address and the
/// person's name, if the provider gave one.
#[derive(Debug, Clone)]
pub struct Identity {
    pub address: String,
    pub name: Option<String>,
    /// A personal Microsoft account (outlook.com, hotmail.com and the like), not work or school.
    pub personal: bool,
}

/// The tenant every personal Microsoft account signs in through.
const PERSONAL_MICROSOFT_TENANT: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";

/// Only for ID tokens received directly by exchange_code from the fixed HTTPS token
/// endpoint, with TLS certificate validation and redirects disabled. OIDC Core 3.1.3.7
/// step 6 explicitly permits TLS server validation instead of checking the JWS signature
/// in this flow: https://openid.net/specs/openid-connect-core-1_0.html#IDTokenValidation
/// All other required claims still need validation. This is NOT a general JWT verifier:
/// never call it on a token from the browser, IPC, a file, or any other untrusted source.
pub(super) fn validate_direct_id_token(
    config: &Config,
    token: &str,
    expected_nonce: &str,
    now: u64,
) -> Result<Option<Identity>> {
    let invalid = || {
        Error(
            "The sign-in provider returned an identity that did not match this request. Try again."
                .into(),
        )
    };
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(invalid());
    };
    // The signature is not checked (see above), so neither is the header's algorithm:
    // checking it would add no protection and would break if a provider changed keys.
    let _ = (header, signature);
    let decode = |part: &str| {
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(part)
            .map_err(|_| invalid())
    };
    let claims: IdentityClaims =
        serde_json::from_slice(&decode(payload)?).map_err(|_| invalid())?;
    let valid_issuer = match config.provider {
        Provider::Google => matches!(
            claims.iss.as_str(),
            "https://accounts.google.com" | "accounts.google.com"
        ),
        Provider::Microsoft => claims.tid.as_deref().is_some_and(|tid| {
            // Microsoft's common endpoint serves both organizational and personal tenants.
            // Its tenant-specific issuer must exactly match a well-formed tid, never a URL
            // supplied by the token. Do not fetch discovery or keys from an arbitrary issuer.
            tid.len() == 36
                && tid.bytes().enumerate().all(|(index, ch)| {
                    if matches!(index, 8 | 13 | 18 | 23) {
                        ch == b'-'
                    } else {
                        ch.is_ascii_hexdigit()
                    }
                })
                && claims.iss == format!("https://login.microsoftonline.com/{tid}/v2.0")
        }),
    };
    let valid_audience = match &claims.aud {
        Audience::One(audience) => audience == &config.client_id,
        // No other audience is trusted by this desktop client.
        Audience::Many(audiences) => {
            !audiences.is_empty()
                && audiences
                    .iter()
                    .all(|audience| audience == &config.client_id)
        }
    };
    if !valid_issuer
        || !valid_audience
        || claims
            .azp
            .as_ref()
            .is_some_and(|party| party != &config.client_id)
        || claims.sub.is_empty()
        || claims.sub.len() > 255
        || !claims.sub.is_ascii()
        || claims.sub.contains(char::is_control)
        || claims.exp.saturating_add(CLOCK_SKEW_SECS) <= now
        || claims.exp <= claims.iat
        || claims.iat > now.saturating_add(CLOCK_SKEW_SECS)
        || claims.iat.saturating_add(900 + CLOCK_SKEW_SECS) < now
        || expected_nonce.is_empty()
        || claims.nonce != expected_nonce
    {
        return Err(invalid());
    }
    let address = match config.provider {
        Provider::Google => {
            if claims.email.is_some() && claims.email_verified != Some(true) {
                return Err(invalid());
            }
            claims.email.as_deref().and_then(mailbox_address)
        }
        Provider::Microsoft => [
            claims.email.as_deref(),
            claims.preferred_username.as_deref(),
        ]
        .into_iter()
        .flatten()
        .find_map(mailbox_address),
    };
    let name = claims.name.as_deref().and_then(display_name);
    let personal = config.provider == Provider::Microsoft
        && claims.tid.as_deref() == Some(PERSONAL_MICROSOFT_TENANT);
    Ok(address.map(|address| Identity {
        address,
        name,
        personal,
    }))
}

/// A name as the provider gave it, without control characters; none when nothing is left.
fn display_name(value: &str) -> Option<String> {
    let name: String = value
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

fn mailbox_address(value: &str) -> Option<String> {
    let address = value.trim().to_lowercase();
    let (local, domain) = address.split_once('@')?;
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || address.len() > 254
        || address.contains(char::is_whitespace)
        || address.contains(char::is_control)
    {
        return None;
    }
    Some(address)
}
