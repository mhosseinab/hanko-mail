//! The separate, opt-in calendar consent for Google and Microsoft accounts, and the calendar's
//! access token. The mail sign-in and its scopes are not changed by any of this.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;

use super::config::{Config, GOOGLE_CALENDAR_EXTRA, GOOGLE_CALENDAR_SCOPE, MICROSOFT_CALENDAR_SCOPE};
use super::id_token::validate_direct_id_token;
use super::tokens::{token_request, Purpose, Tokens};
use crate::error::{Error, Result};
use crate::model::Provider;

/// The refusal when the provider's reply does not grant what the calendar needs.
pub const CALENDAR_NOT_GRANTED: &str =
    "Calendar access was not granted. Switch Calendar on again and allow it.";

/// The calendar consent: the mail sign-in's client and endpoints, asking only for the
/// calendar and who signed in. Google adds it to the grant the account already holds.
pub fn calendar_config(mail: &Config) -> Config {
    let (scope, extra) = match mail.provider {
        Provider::Google => (
            format!("openid email {GOOGLE_CALENDAR_SCOPE}"),
            GOOGLE_CALENDAR_EXTRA,
        ),
        Provider::Microsoft => (
            format!("{MICROSOFT_CALENDAR_SCOPE} offline_access openid email"),
            &[][..],
        ),
    };
    Config {
        scope,
        extra,
        ..mail.clone()
    }
}

/// Exchanges the calendar consent's code. Refused, with nothing changed, unless the calendar
/// (and, for Google, mail) was granted and the validated identity is one of `logins`: the
/// account's address or its IMAP username. Addresses are compared only when both sides are
/// ASCII, ignoring ASCII case, so no Unicode case folding can make another address match.
pub async fn exchange_calendar_code(
    config: &Config,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
    expected_nonce: &str,
    logins: &[&str],
) -> Result<Tokens> {
    let scope = format!("{MICROSOFT_CALENDAR_SCOPE} offline_access openid email");
    let mut form = vec![
        ("code", code),
        ("code_verifier", verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", redirect_uri),
    ];
    if config.provider == Provider::Microsoft {
        form.push(("scope", scope.as_str()));
    }
    let mut tokens = token_request(config, &form, Purpose::Calendar).await?;
    // Checked before anything the reply says, so no reply can make an empty list pass.
    if logins.is_empty() {
        return Err(Error(
            "This account has no address to check the sign-in against. Nothing was changed."
                .into(),
        ));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    // Unlike the mail sign-in, a missing or invalid identity fails: this token may replace
    // the account's own, so it must be the account's own login.
    let identity = tokens
        .id_token
        .take()
        .and_then(|id_token| {
            validate_direct_id_token(config, &id_token, expected_nonce, now)
                .ok()
                .flatten()
                .filter(|_| address_claims_are_ascii(&id_token))
        })
        .ok_or_else(|| {
            Error(
                "HankoMail could not confirm which account you signed in to. Nothing was changed."
                    .into(),
            )
        })?;
    if !logins
        .iter()
        .any(|login| same_ascii_address(login, &identity.address))
    {
        return Err(Error(format!(
            "You signed in as {}, but this account is {}. Nothing was changed.",
            identity.address, logins[0]
        )));
    }
    if tokens.refresh_token.is_none() {
        let provider = match config.provider {
            Provider::Google => "Google",
            Provider::Microsoft => "Microsoft",
        };
        return Err(Error(format!(
            "{provider} did not return a saved sign-in for the calendar. Nothing was changed."
        )));
    }
    Ok(tokens)
}

/// Both addresses ASCII and equal ignoring ASCII case; anything else does not match.
fn same_ascii_address(login: &str, address: &str) -> bool {
    login.is_ascii() && address.is_ascii() && login.eq_ignore_ascii_case(address)
}

/// Whether the address claims of an already validated identity token are ASCII as the
/// provider sent them. The validated address is lowercased with Unicode rules, which turns
/// the Kelvin sign into "k", so the raw claims are checked here. Unreadable means no.
fn address_claims_are_ascii(id_token: &str) -> bool {
    let Some(payload) = id_token.split('.').nth(1) else {
        return false;
    };
    let Ok(bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload) else {
        return false;
    };
    let Ok(claims) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return false;
    };
    ["email", "preferred_username"]
        .iter()
        .all(|claim| claims.get(claim).and_then(|v| v.as_str()).is_none_or(str::is_ascii))
}

/// A calendar access token from the refresh token, built like graph_token. Microsoft is asked
/// for the calendar; Google renews its grant, which must cover mail and both calendar scopes.
pub async fn calendar_token(config: &Config, refresh_token: &str) -> Result<Tokens> {
    let scope = format!("{MICROSOFT_CALENDAR_SCOPE} offline_access");
    let mut form = vec![
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ];
    if config.provider == Provider::Microsoft {
        form.push(("scope", scope.as_str()));
    }
    let mut tokens = token_request(config, &form, Purpose::Calendar).await?;
    tokens.id_token = None;
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::super::config::{
        GMAIL_SCOPE, GOOGLE_CALENDAR_EXTRA, GOOGLE_CALENDAR_SCOPE, MICROSOFT_CALENDAR_SCOPE,
        OUTLOOK_SCOPE,
    };
    use super::super::flow::{authorize_url, url_safe};
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    const GOOGLE_BOTH: &str = "https://mail.google.com/ https://www.googleapis.com/auth/calendar.events https://www.googleapis.com/auth/calendar.calendarlist.readonly openid";
    const MS_TENANT: &str = "00000000-1111-2222-3333-444444444444";

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    /// Mock token-endpoint output with made-up claims, not a signed fixture.
    fn id_token(claims: &serde_json::Value) -> String {
        format!(
            "{}.{}.{}",
            url_safe(br#"{"alg":"RS256","typ":"JWT"}"#),
            url_safe(claims.to_string().as_bytes()),
            url_safe(b"mock-signature")
        )
    }

    fn google_claims(email: &str) -> serde_json::Value {
        serde_json::json!({
            "iss": "https://accounts.google.com", "aud": "client-123", "sub": "subject-123",
            "iat": now(), "exp": now() + 3600, "nonce": "nonce-123",
            "email": email, "email_verified": true
        })
    }

    fn microsoft_claims(username: &str) -> serde_json::Value {
        serde_json::json!({
            "iss": format!("https://login.microsoftonline.com/{MS_TENANT}/v2.0"),
            "tid": MS_TENANT, "aud": "app-1", "sub": "subject-456",
            "iat": now(), "exp": now() + 3600, "nonce": "nonce-123",
            "preferred_username": username
        })
    }

    fn response(scope: Option<&str>, claims: Option<serde_json::Value>) -> serde_json::Value {
        let mut response = serde_json::json!({
            "access_token": "ya29.calendar-token", "refresh_token": "1//calendar-refresh",
            "expires_in": 3599, "token_type": "Bearer"
        });
        if let Some(scope) = scope {
            response["scope"] = scope.into();
        }
        if let Some(claims) = claims {
            response["id_token"] = id_token(&claims).into();
        }
        response
    }

    fn google(token_url: String) -> Config {
        Config {
            token_url,
            ..Config::google("client-123".into(), "secret".into())
        }
    }

    fn microsoft(token_url: String) -> Config {
        Config {
            token_url,
            ..Config::microsoft("app-1".into())
        }
    }

    /// A stand-in token endpoint: answers once with `body` and hands back the request it got.
    async fn serve(
        body: String,
        status: &'static str,
        headers: String,
    ) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "http://127.0.0.1:{}/token",
            listener.local_addr().unwrap().port()
        );
        let task = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 8192];
            let mut request = String::new();
            loop {
                let n = stream.read(&mut buffer).await.unwrap();
                assert_ne!(n, 0, "client closed before sending the token request");
                request.push_str(&String::from_utf8_lossy(&buffer[..n]));
                if let Some((head, body)) = request.split_once("\r\n\r\n") {
                    let length: usize = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse().unwrap())
                        })
                        .unwrap_or(0);
                    if body.len() >= length {
                        break;
                    }
                }
            }
            let _ = stream
                .write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{headers}Connection: close\r\n\r\n{body}", body.len()).as_bytes())
                .await;
            request
        });
        (url, task)
    }

    async fn serve_ok(body: serde_json::Value) -> (String, tokio::task::JoinHandle<String>) {
        serve(body.to_string(), "200 OK", String::new()).await
    }

    fn form_scope(request: &str) -> Option<String> {
        let body = request.split_once("\r\n\r\n").map_or("", |(_, body)| body);
        body.split('&')
            .find_map(|pair| pair.strip_prefix("scope="))
            .map(|scope| {
                scope
                    .replace('+', " ")
                    .replace("%3A", ":")
                    .replace("%2F", "/")
            })
    }

    async fn exchange(config: &Config, logins: &[&str]) -> Result<Tokens> {
        exchange_calendar_code(
            config,
            "4/calendar-code",
            "verifier-xyz",
            "http://127.0.0.1:4000",
            "nonce-123",
            logins,
        )
        .await
    }

    #[test]
    fn calendar_scopes_are_pinned() {
        assert_eq!(
            GOOGLE_CALENDAR_SCOPE,
            "https://www.googleapis.com/auth/calendar.events https://www.googleapis.com/auth/calendar.calendarlist.readonly"
        );
        assert_eq!(
            MICROSOFT_CALENDAR_SCOPE,
            "https://graph.microsoft.com/Calendars.ReadWrite"
        );
        assert_eq!(
            GOOGLE_CALENDAR_EXTRA,
            &[
                ("access_type", "offline"),
                ("prompt", "consent"),
                ("include_granted_scopes", "true")
            ][..]
        );
        assert_eq!(
            CALENDAR_NOT_GRANTED,
            "Calendar access was not granted. Switch Calendar on again and allow it."
        );
    }

    #[test]
    fn mail_sign_in_requests_are_unchanged() {
        let google = Config::google("client-123".into(), "secret".into());
        assert_eq!(google.scope, format!("{GMAIL_SCOPE} openid email profile"));
        assert_eq!(
            google.extra,
            &[("access_type", "offline"), ("prompt", "consent")][..]
        );
        let microsoft = Config::microsoft("app-1".into());
        assert_eq!(microsoft.scope, OUTLOOK_SCOPE);
        assert!(microsoft.extra.is_empty());
        for config in [google, microsoft] {
            assert!(!config.scope.contains("Calendar"), "{}", config.scope);
            assert!(!config.scope.contains("calendar"), "{}", config.scope);
        }
    }

    #[test]
    fn google_calendar_consent_adds_to_the_existing_grant() {
        let mail = Config::google("client-123".into(), "secret".into());
        let config = calendar_config(&mail);
        assert_eq!(config.client_id, mail.client_id);
        assert_eq!(config.client_secret, mail.client_secret);
        assert_eq!(config.auth_url, mail.auth_url);
        assert_eq!(config.token_url, mail.token_url);
        assert_eq!(config.redirect_host, mail.redirect_host);
        let url = authorize_url(
            &config,
            "http://127.0.0.1:4000",
            "chal",
            "st8",
            "nonce-123",
            "katy@example.com",
        )
        .unwrap();
        for part in [
            "include_granted_scopes=true",
            "access_type=offline",
            "prompt=consent",
            "login_hint=katy%40example.com",
            "https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcalendar.events",
            "https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcalendar.calendarlist.readonly",
            "scope=openid+email+",
        ] {
            assert!(url.contains(part), "{part} missing in {url}");
        }
        assert!(!url.contains("mail.google.com"), "{url}");
        assert!(!url.contains("profile"), "{url}");
    }

    #[test]
    fn microsoft_calendar_consent_asks_only_for_calendars() {
        let mail = Config::microsoft("app-1".into());
        let config = calendar_config(&mail);
        assert_eq!(config.client_id, mail.client_id);
        assert_eq!(config.auth_url, mail.auth_url);
        assert_eq!(config.token_url, mail.token_url);
        assert_eq!(config.redirect_host, mail.redirect_host);
        assert_eq!(
            config.scope,
            format!("{MICROSOFT_CALENDAR_SCOPE} offline_access openid email")
        );
        assert!(config.extra.is_empty());
        for absent in ["IMAP", "SMTP", "outlook.office", "Mail."] {
            assert!(!config.scope.contains(absent), "{absent} in {}", config.scope);
        }
        let url = authorize_url(
            &config,
            "http://localhost:4000",
            "chal",
            "st8",
            "nonce-123",
            "katy@example.com",
        )
        .unwrap();
        assert!(url.contains("login_hint=katy%40example.com"), "{url}");
        assert!(url.contains("Calendars.ReadWrite"), "{url}");
    }

    #[tokio::test]
    async fn a_google_calendar_exchange_needs_mail_and_calendar_granted() {
        let claims = || Some(google_claims("katy@example.com"));
        for (scope, accepted) in [
            (Some(GOOGLE_CALENDAR_SCOPE), false),
            (Some("https://mail.google.com/ openid email"), false),
            (Some("https://mail.google.com/ https://www.googleapis.com/auth/calendar.events"), false),
            (None, false),
            (Some(GOOGLE_BOTH), true),
        ] {
            let (url, server) = serve_ok(response(scope, claims())).await;
            let result = exchange(&google(url), &["katy@example.com"]).await;
            assert_eq!(result.is_ok(), accepted, "{scope:?}");
            if !accepted {
                assert_eq!(result.err().unwrap().0, CALENDAR_NOT_GRANTED);
            }
            let request = server.await.unwrap();
            assert!(request.contains("grant_type=authorization_code"));
            assert!(request.contains("code_verifier=verifier-xyz"));
            assert!(form_scope(&request).is_none(), "{request}");
        }
        // The replacement must still be a refresh token, or the mail would stop working.
        let mut body = response(Some(GOOGLE_BOTH), claims());
        body["refresh_token"] = serde_json::Value::Null;
        let (url, server) = serve_ok(body).await;
        assert!(exchange(&google(url), &["katy@example.com"]).await.is_err());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_calendar_exchange_for_another_account_is_refused() {
        let (url, server) = serve_ok(response(
            Some(GOOGLE_BOTH),
            Some(google_claims("other@example.com")),
        ))
        .await;
        let error = exchange(&google(url), &["katy@example.com", "katy.imap@example.com"])
            .await
            .err()
            .unwrap();
        assert_eq!(
            error.0,
            "You signed in as other@example.com, but this account is katy@example.com. Nothing was changed."
        );
        assert!(!error.0.contains("calendar-token") && !error.0.contains("calendar-refresh"));
        server.await.unwrap();

        // No login to compare with: refused.
        let (url, server) =
            serve_ok(response(Some(GOOGLE_BOTH), Some(google_claims("katy@example.com")))).await;
        assert!(exchange(&google(url), &[]).await.is_err());
        server.await.unwrap();

        // The address, in any case, is accepted.
        let (url, server) =
            serve_ok(response(Some(GOOGLE_BOTH), Some(google_claims("Katy@Example.com")))).await;
        let tokens = exchange(&google(url), &["KATY@example.COM"]).await.unwrap();
        assert_eq!(tokens.refresh_token.as_deref(), Some("1//calendar-refresh"));
        assert!(tokens.id_token.is_none());
        server.await.unwrap();

        // Microsoft: the identity may be the IMAP username rather than the typed address.
        let (url, server) = serve_ok(response(
            Some("https://graph.microsoft.com/Calendars.ReadWrite"),
            Some(microsoft_claims("katy.imap@example.com")),
        ))
        .await;
        exchange(&microsoft(url), &["katy@example.com", "katy.imap@example.com"])
            .await
            .unwrap();
        let request = server.await.unwrap();
        assert_eq!(
            form_scope(&request),
            Some(format!("{MICROSOFT_CALENDAR_SCOPE} offline_access openid email"))
        );
    }

    #[tokio::test]
    async fn a_calendar_exchange_without_a_confirmed_identity_is_refused() {
        let unconfirmed = "HankoMail could not confirm which account you signed in to. Nothing was changed.";
        // No identity at all.
        let (url, server) = serve_ok(response(Some(GOOGLE_BOTH), None)).await;
        let error = exchange(&google(url), &["katy@example.com"]).await.err().unwrap();
        assert_eq!(error.0, unconfirmed);
        server.await.unwrap();

        // An identity that fails validation: wrong nonce, wrong audience, unverified address.
        let mut wrong_nonce = google_claims("katy@example.com");
        wrong_nonce["nonce"] = "another-nonce".into();
        let mut wrong_audience = google_claims("katy@example.com");
        wrong_audience["aud"] = "someone-else".into();
        let mut unverified = google_claims("katy@example.com");
        unverified["email_verified"] = false.into();
        let mut no_address = google_claims("katy@example.com");
        no_address["email"] = serde_json::Value::Null;
        for claims in [wrong_nonce, wrong_audience, unverified, no_address] {
            let (url, server) = serve_ok(response(Some(GOOGLE_BOTH), Some(claims))).await;
            let error = exchange(&google(url), &["katy@example.com"]).await.err().unwrap();
            assert_eq!(error.0, unconfirmed);
            server.await.unwrap();
        }

        // A malformed identity token.
        let mut body = response(Some(GOOGLE_BOTH), None);
        body["id_token"] = "not.a-token".into();
        let (url, server) = serve_ok(body).await;
        let error = exchange(&google(url), &["katy@example.com"]).await.err().unwrap();
        assert_eq!(error.0, unconfirmed);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_microsoft_calendar_token_asks_for_calendars_and_needs_it_granted() {
        for (scope, accepted) in [
            (Some("https://graph.microsoft.com/Calendars.ReadWrite"), true),
            (Some("Calendars.ReadWrite offline_access"), true),
            (Some("https://graph.microsoft.com/Calendars.Read"), false),
            (Some("https://graph.microsoft.com/Mail.ReadWrite"), false),
            (Some("https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send"), false),
            (Some("https://graph.microsoft.com.attacker.example/Calendars.ReadWrite"), false),
            (None, false),
        ] {
            let body = response(scope, Some(microsoft_claims("katy@example.com")));
            let (url, server) = serve_ok(body).await;
            let result = calendar_token(&microsoft(url), "saved-refresh").await;
            assert_eq!(result.is_ok(), accepted, "{scope:?}");
            match result {
                Ok(tokens) => {
                    assert!(tokens.id_token.is_none());
                    assert!(tokens.signed_in_as().is_none());
                }
                Err(error) => assert_eq!(error.0, CALENDAR_NOT_GRANTED),
            }
            let request = server.await.unwrap();
            assert!(request.contains("grant_type=refresh_token"));
            assert!(request.contains("refresh_token=saved-refresh"));
            assert_eq!(
                form_scope(&request),
                Some(format!("{MICROSOFT_CALENDAR_SCOPE} offline_access"))
            );
        }
    }

    #[tokio::test]
    async fn a_google_calendar_token_without_the_calendar_grant_is_refused() {
        for (scope, accepted) in [
            (Some("https://mail.google.com/"), false),
            (Some(GOOGLE_CALENDAR_SCOPE), false),
            (None, false),
            (Some(GOOGLE_BOTH), true),
        ] {
            let body = response(scope, Some(google_claims("katy@example.com")));
            let (url, server) = serve_ok(body).await;
            let result = calendar_token(&google(url), "saved-refresh").await;
            assert_eq!(result.is_ok(), accepted, "{scope:?}");
            match result {
                Ok(tokens) => assert!(tokens.id_token.is_none()),
                Err(error) => assert_eq!(error.0, CALENDAR_NOT_GRANTED),
            }
            let request = server.await.unwrap();
            assert!(request.contains("grant_type=refresh_token"));
            assert!(form_scope(&request).is_none(), "{request}");
        }
    }

    #[tokio::test]
    async fn calendar_token_requests_do_not_follow_redirects_or_expose_error_bodies() {
        for config in [google as fn(String) -> Config, microsoft] {
            let destination = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let location = format!(
                "Location: http://127.0.0.1:{}/leak\r\n",
                destination.local_addr().unwrap().port()
            );
            let (url, server) = serve(String::new(), "307 Temporary Redirect", location).await;
            assert!(calendar_token(&config(url), "saved-secret").await.is_err());
            server.await.unwrap();
            assert!(
                tokio::time::timeout(Duration::from_millis(20), destination.accept())
                    .await
                    .is_err()
            );

            let (url, server) = serve(
                r#"{"error":"invalid_client","error_description":"sensitive-secret-value"}"#.into(),
                "400 Bad Request",
                String::new(),
            )
            .await;
            let error = calendar_token(&config(url), "saved-secret").await.err().unwrap();
            assert!(!error.0.contains("sensitive-secret-value"));
            assert!(!error.0.contains("saved-secret"));
            server.await.unwrap();

            let (url, server) = serve(
                r#"{"error":"invalid_client","error_description":"sensitive-secret-value"}"#.into(),
                "400 Bad Request",
                String::new(),
            )
            .await;
            let error = exchange(&config(url), &["katy@example.com"]).await.err().unwrap();
            assert!(!error.0.contains("sensitive-secret-value"));
            server.await.unwrap();
        }
        // A real endpoint other than the provider's own is never asked.
        let config = Config {
            token_url: "https://oauth2.googleapis.com.attacker.example/token".into(),
            ..Config::google("client-123".into(), "secret".into())
        };
        assert!(calendar_token(&config, "saved-secret").await.is_err());
    }

    #[tokio::test]
    async fn a_microsoft_calendar_exchange_without_a_refresh_token_is_refused() {
        let mut body = response(
            Some("https://graph.microsoft.com/Calendars.ReadWrite"),
            Some(microsoft_claims("katy@example.com")),
        );
        body["refresh_token"] = serde_json::Value::Null;
        let (url, server) = serve_ok(body).await;
        let error = exchange(&microsoft(url), &["katy@example.com"]).await.err().unwrap();
        assert_eq!(
            error.0,
            "Microsoft did not return a saved sign-in for the calendar. Nothing was changed."
        );
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_calendar_identity_with_a_non_ascii_address_is_refused() {
        // The Kelvin sign lowercases to "k", so this would otherwise match katy@example.com.
        for (config, claims) in [
            (google as fn(String) -> Config, google_claims("\u{212A}aty@example.com")),
            (microsoft, microsoft_claims("\u{212A}aty@example.com")),
        ] {
            let (url, server) = serve_ok(response(
                Some(&format!("{GOOGLE_BOTH} https://graph.microsoft.com/Calendars.ReadWrite")),
                Some(claims),
            ))
            .await;
            let error = exchange(&config(url), &["katy@example.com"]).await.err().unwrap();
            assert!(error.0.ends_with("Nothing was changed."), "{}", error.0);
            server.await.unwrap();
        }
        // A non-ASCII login is never compared either.
        let (url, server) =
            serve_ok(response(Some(GOOGLE_BOTH), Some(google_claims("katy@example.com")))).await;
        assert!(exchange(&google(url), &["\u{212A}aty@example.com"]).await.is_err());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_calendar_exchange_with_no_login_is_refused_with_a_clear_message() {
        for (config, claims) in [
            (google as fn(String) -> Config, google_claims("katy@example.com")),
            (microsoft, microsoft_claims("katy@example.com")),
        ] {
            let (url, server) = serve_ok(response(
                Some(&format!("{GOOGLE_BOTH} https://graph.microsoft.com/Calendars.ReadWrite")),
                Some(claims),
            ))
            .await;
            let error = exchange(&config(url), &[]).await.err().unwrap();
            assert_eq!(
                error.0,
                "This account has no address to check the sign-in against. Nothing was changed."
            );
            server.await.unwrap();
        }
    }

    /// Every scope the app asks for is named on both privacy pages: a Google scope by its full
    /// address, a Microsoft one by its permission name, the identity scopes by name.
    #[test]
    #[ignore = "un-ignored by S18"]
    fn privacy_pages_name_every_scope() {
        let config = include_str!("config.rs");
        let pages = [
            ("PRIVACY.md", include_str!("../../../PRIVACY.md")),
            ("docs/privacy.html", include_str!("../../../docs/privacy.html")),
        ];
        let mut scopes = Vec::new();
        for item in config.split("const ").skip(1) {
            let Some((name, rest)) = item.split_once(':') else {
                continue;
            };
            if !name.trim().ends_with("_SCOPE") {
                continue;
            }
            let value = rest.split('"').nth(1).expect("a *_SCOPE constant is a string");
            scopes.extend(value.split_whitespace());
        }
        assert!(scopes.contains(&"https://www.googleapis.com/auth/calendar.events"));
        assert!(scopes.contains(&"https://graph.microsoft.com/Calendars.ReadWrite"));
        for (page, text) in pages {
            for scope in &scopes {
                let named = if scope.contains("google") {
                    scope
                } else if scope.starts_with("https://") {
                    scope.rsplit('/').next().unwrap()
                } else {
                    scope
                };
                assert!(text.contains(named), "{page} does not name {named} ({scope})");
            }
        }
    }
}
