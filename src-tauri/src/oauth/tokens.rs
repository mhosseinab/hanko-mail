use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use super::calendar::CALENDAR_NOT_GRANTED;
use super::config::{
    Config, GMAIL_SCOPE, GOOGLE_CALENDAR_SCOPE, GOOGLE_TOKEN_URL, GRAPH_SCOPE,
    MICROSOFT_TOKEN_URL, OUTLOOK_EXCHANGE_SCOPE, OUTLOOK_REFRESH_SCOPE,
};
use super::id_token::{validate_direct_id_token, Identity};
use crate::error::{Error, Result};
use crate::model::Provider;

pub(super) const MAX_TOKEN_RESPONSE_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
pub struct Tokens {
    pub access_token: String,
    /// Google sends one at sign-in only. Microsoft sends a new one with every refresh.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Seconds until the access token expires.
    #[serde(default)]
    pub expires_in: i64,
    #[serde(default)]
    token_type: String,
    #[serde(default)]
    scope: Option<String>,
    /// Only read inside the direct token-endpoint exchange, after validating its claims.
    #[serde(default)]
    pub(super) id_token: Option<String>,
    #[serde(skip)]
    identity: Option<Identity>,
}

impl Tokens {
    /// The address the user signed in with, which is the name the mail server knows them by.
    /// It can differ from the address typed in HankoMail: a Microsoft account made with a
    /// Gmail address signs in to its Outlook mailbox under that Gmail address.
    /// This is populated only by exchange_code after validation, never by merely decoding a JWT.
    /// It is a mailbox login hint; the mail server must still authorize access to that mailbox.
    pub fn signed_in_as(&self) -> Option<String> {
        self.identity.as_ref().map(|i| i.address.clone())
    }

    /// True when the validated identity is a personal Microsoft account.
    pub fn signed_in_personal(&self) -> bool {
        self.identity.as_ref().is_some_and(|i| i.personal)
    }

    /// The person's name from the same validated identity, if the provider gave one.
    pub fn signed_in_name(&self) -> Option<String> {
        self.identity.as_ref().and_then(|i| i.name.clone())
    }

    /// The scopes the provider says it granted, as it wrote them; none without a scope field.
    pub(super) fn granted(&self) -> Option<&str> {
        self.scope.as_deref()
    }
}

fn http() -> Result<reqwest::Client> {
    // reqwest is built without a bundled crypto provider; use the same one as the mail connections.
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    Ok(reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .https_only(!cfg!(test))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()?)
}

/// Fixed provider endpoints are part of the trust boundary for direct TLS validation.
pub(super) fn check_token_endpoint(config: &Config) -> Result<()> {
    let expected = match config.provider {
        Provider::Google => GOOGLE_TOKEN_URL,
        Provider::Microsoft => MICROSOFT_TOKEN_URL,
    };
    if config.token_url == expected {
        return Ok(());
    }
    // Local mock endpoints exist only in the test binary, never in a shipped app.
    #[cfg(test)]
    if let Ok(url) = reqwest::Url::parse(&config.token_url) {
        if url.scheme() == "http"
            && url.host_str() == Some("127.0.0.1")
            && url.port().is_some()
            && url.path() == "/token"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
        {
            return Ok(());
        }
    }
    Err(Error(
        "The sign-in token endpoint is not a trusted provider endpoint.".into(),
    ))
}

/// What a token is for: the mail connections, Outlook's categories over Graph, or the calendar.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Purpose {
    Mail,
    Graph,
    Calendar,
}

/// Whether the granted scopes cover what the token is for. A mail or Graph reply without a
/// scope field is accepted; a calendar one must name its grant, so this fails closed.
fn has_access(provider: Provider, purpose: Purpose, granted: Option<&str>) -> bool {
    let Some(scope) = granted else {
        return purpose != Purpose::Calendar;
    };
    let granted: Vec<_> = scope.split_whitespace().collect();
    match provider {
        // Google: the mail scope too, so a refresh token that replaces the mail one keeps mail.
        Provider::Google if purpose == Purpose::Calendar => std::iter::once(GMAIL_SCOPE)
            .chain(GOOGLE_CALENDAR_SCOPE.split_whitespace())
            .all(|required| granted.contains(&required)),
        Provider::Microsoft if purpose == Purpose::Calendar => granted.iter().any(|scope| {
            scope
                .strip_prefix("https://graph.microsoft.com/")
                .unwrap_or(scope)
                == "Calendars.ReadWrite"
        }),
        Provider::Microsoft if purpose == Purpose::Graph => granted.iter().any(|scope| {
            scope
                .strip_prefix("https://graph.microsoft.com/")
                .unwrap_or(scope)
                == "Mail.ReadWrite"
        }),
        Provider::Google => granted.contains(&GMAIL_SCOPE),
        Provider::Microsoft => ["IMAP.AccessAsUser.All", "SMTP.Send"]
            .iter()
            .all(|required| {
                granted.iter().any(|scope| {
                    // Both URLs identify Microsoft's Exchange service. Never accept a
                    // Graph permission (Mail.Read/Mail.Send) as IMAP/SMTP authorization.
                    let permission = scope
                        .strip_prefix("https://outlook.office.com/")
                        .or_else(|| scope.strip_prefix("https://outlook.office365.com/"))
                        .unwrap_or(scope);
                    permission == *required
                })
            }),
    }
}

/// The name a sign-in error shows: the calendar's, as its other requests say, for a calendar
/// token; else the provider's.
fn shown_name(provider: Provider, purpose: Purpose) -> &'static str {
    match (purpose, provider) {
        (Purpose::Calendar, Provider::Google) => "Google Calendar",
        (Purpose::Calendar, Provider::Microsoft) => "Outlook Calendar",
        _ => provider.name(),
    }
}

/// Sends a token request. A calendar renewal that finds no connection says so as the
/// calendar's other requests do (`error::send_failed`); mail sign-ins keep their text.
async fn send(config: &Config, form: &[(&str, &str)], purpose: Purpose) -> Result<reqwest::Response> {
    match (http()?.post(&config.token_url).form(form).send().await, purpose) {
        (Err(e), Purpose::Calendar) => Err(crate::error::send_failed(shown_name(config.provider, purpose), e)),
        (sent, _) => Ok(sent?),
    }
}

pub(crate) fn lost_sign_in(provider: Provider) -> String {
    format!("{} no longer accepts the saved sign-in for this account. Remove the account and add it again.", provider.name())
}

pub(super) async fn token_request(config: &Config, form: &[(&str, &str)], purpose: Purpose) -> Result<Tokens> {
    check_token_endpoint(config)?;
    let mut form = form.to_vec();
    form.push(("client_id", config.client_id.as_str()));
    if !config.client_secret.is_empty() {
        form.push(("client_secret", config.client_secret.as_str()));
    }
    let mut response = send(config, &form, purpose).await?;
    let status = response.status();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > MAX_TOKEN_RESPONSE_BYTES {
            return Err(Error(
                "The sign-in provider returned an oversized response.".into(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    if !status.is_success() {
        let detail: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        let name = shown_name(config.provider, purpose);
        // The saved sign-in was cancelled: a changed password, access removed, or months without use.
        if detail.get("error").and_then(|v| v.as_str()) == Some("invalid_grant")
            && form.contains(&("grant_type", "refresh_token"))
        {
            // A lost calendar grant is reconnected; the mail account stays.
            if purpose == Purpose::Calendar {
                return Err(Error(CALENDAR_NOT_GRANTED.into()));
            }
            return Err(Error(lost_sign_in(config.provider)));
        }
        // Never expose arbitrary provider response bodies: they can contain credentials or PII.
        return Err(Error(format!("{name} refused the sign-in ({status}). Check the app's sign-in settings and try again.")));
    }
    let mut tokens: Tokens = serde_json::from_slice(&body)
        .map_err(|_| Error("The sign-in provider returned an invalid token response.".into()))?;
    if tokens.access_token.is_empty()
        || tokens.access_token.contains(char::is_control)
        || !tokens.token_type.eq_ignore_ascii_case("Bearer")
        || !(1..=31 * 24 * 60 * 60).contains(&tokens.expires_in)
    {
        return Err(Error(
            "The sign-in provider returned an invalid access token or expiry.".into(),
        ));
    }
    // An empty refresh token must never overwrite a working one in the keyring.
    if tokens.refresh_token.as_deref() == Some("") {
        tokens.refresh_token = None;
    }
    if !has_access(config.provider, purpose, tokens.granted()) {
        return Err(Error(match purpose {
            Purpose::Calendar => CALENDAR_NOT_GRANTED.into(),
            _ => "Mail access was not granted. Sign in again and allow reading and sending mail."
                .into(),
        }));
    }
    Ok(tokens)
}

pub async fn exchange_code(
    config: &Config,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
    expected_nonce: &str,
) -> Result<Tokens> {
    let mut form = vec![
        ("code", code),
        ("code_verifier", verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", redirect_uri),
    ];
    // Microsoft's consent covers Graph too; the token wanted here is the mail one.
    if config.provider == Provider::Microsoft {
        form.push(("scope", OUTLOOK_EXCHANGE_SCOPE));
    }
    let mut tokens = token_request(config, &form, Purpose::Mail).await?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    // The identity is only a login hint: the mail server checks it against the access token,
    // and PKCE already binds the code to this request. An identity that is missing or fails
    // validation (a wrong clock, say) leaves the hint unknown instead of failing sign-in.
    tokens.identity = tokens.id_token.take().and_then(|id_token| {
        validate_direct_id_token(config, &id_token, expected_nonce, now)
            .ok()
            .flatten()
    });
    Ok(tokens)
}

pub async fn refresh(config: &Config, refresh_token: &str) -> Result<Tokens> {
    // Microsoft's v2.0 endpoint can refuse a renewal without a scope, or answer one for
    // another resource, so it gets the mail scopes every account has approved. Google
    // renews the original grant and needs none (RFC 6749 section 6).
    let mut form = vec![
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ];
    if config.provider == Provider::Microsoft {
        form.push(("scope", OUTLOOK_REFRESH_SCOPE));
    }
    let mut tokens = token_request(config, &form, Purpose::Mail).await?;
    // Refresh does not change the stored mailbox identity. Never interpret a refresh
    // response's ID token without the original nonce/subject binding.
    tokens.id_token = None;
    Ok(tokens)
}

/// A Microsoft Graph token for Outlook's categories, from the same refresh token. An account
/// added before HankoMail asked for Graph is refused until the user signs in again.
pub async fn graph_token(config: &Config, refresh_token: &str) -> Result<Tokens> {
    let scope = format!("{GRAPH_SCOPE} offline_access");
    let form = [
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
        ("scope", scope.as_str()),
    ];
    let mut tokens = token_request(config, &form, Purpose::Graph).await?;
    tokens.id_token = None;
    Ok(tokens)
}

/// Ask the provider to cancel a token, so it stops working for good. Used when an
/// account is removed: deleting the keyring copy alone leaves the token valid.
/// Only Google offers this; for Microsoft nothing is sent.
pub async fn revoke(provider: Provider, token: &str) -> Result<()> {
    if provider != Provider::Google {
        return Ok(());
    }
    let response = http()?
        .post("https://oauth2.googleapis.com/revoke")
        .form(&[("token", token)])
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(Error(format!(
            "Google did not revoke the sign-in ({}).",
            response.status()
        )));
    }
    Ok(())
}

/// The SASL XOAUTH2 initial response for IMAP.
pub fn xoauth2(user: &str, access_token: &str) -> String {
    format!("user={user}\x01auth=Bearer {access_token}\x01\x01")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A stand-in token endpoint that answers every request with 400 invalid_grant.
    async fn refusing_endpoint() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://127.0.0.1:{}/token", listener.local_addr().unwrap().port());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut buffer = vec![0u8; 8192];
                let _ = stream.read(&mut buffer).await;
                let body = r#"{"error":"invalid_grant","error_description":"made-up detail"}"#;
                let _ = stream
                    .write_all(format!("HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes())
                    .await;
            }
        });
        url
    }

    #[tokio::test]
    async fn a_lost_calendar_grant_is_not_told_to_remove_the_account() {
        for provider in [Provider::Google, Provider::Microsoft] {
            let token_url = refusing_endpoint().await;
            let config = Config {
                token_url,
                ..match provider {
                    Provider::Google => Config::google("client-123".into(), "secret".into()),
                    Provider::Microsoft => Config::microsoft("app-1".into()),
                }
            };
            let calendar = super::super::calendar::calendar_token(&config, "1//made-up").await;
            assert_eq!(calendar.err().unwrap().0, CALENDAR_NOT_GRANTED);
            let name = provider.name();
            let mail = format!("{name} no longer accepts the saved sign-in for this account. Remove the account and add it again.");
            assert_eq!(refresh(&config, "1//made-up").await.err().unwrap().0, mail);
            if provider == Provider::Microsoft {
                assert_eq!(graph_token(&config, "1//made-up").await.err().unwrap().0, mail);
            }
        }
    }

    #[tokio::test]
    async fn a_calendar_renewal_that_finds_no_connection_names_the_calendar() {
        for (provider, shown) in [(Provider::Google, "Google Calendar"), (Provider::Microsoft, "Outlook Calendar")] {
            // Nothing listens on the discard port.
            let token_url = "http://127.0.0.1:9/token".to_string();
            let config = Config {
                token_url,
                ..match provider {
                    Provider::Google => Config::google("client-123".into(), "secret".into()),
                    Provider::Microsoft => Config::microsoft("app-1".into()),
                }
            };
            let calendar = super::super::calendar::calendar_token(&config, "1//made-up").await.err().unwrap();
            assert_eq!(calendar.0, format!("{shown} could not be reached (no connection)."));
            let mail = refresh(&config, "1//made-up").await.err().unwrap();
            assert!(!mail.0.contains("Calendar"), "{}", mail.0);
        }
    }

    #[tokio::test]
    async fn a_mail_or_graph_renewal_that_finds_no_connection_keeps_its_wording() {
        for provider in [Provider::Google, Provider::Microsoft] {
            let config = Config {
                token_url: "http://127.0.0.1:9/token".to_string(),
                ..match provider {
                    Provider::Google => Config::google("client-123".into(), "secret".into()),
                    Provider::Microsoft => Config::microsoft("app-1".into()),
                }
            };
            let wording = "error sending request for url (http://127.0.0.1:9/token)";
            assert_eq!(refresh(&config, "1//made-up").await.err().unwrap().0, wording);
            if provider == Provider::Microsoft {
                assert_eq!(graph_token(&config, "1//made-up").await.err().unwrap().0, wording);
            }
        }
    }
}
