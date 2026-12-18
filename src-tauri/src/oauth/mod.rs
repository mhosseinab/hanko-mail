//! Sign-in with Google or Microsoft for desktop apps: OAuth 2 with PKCE and a loopback redirect.
//!
//! The browser does the sign-in. The provider then redirects to a temporary port on
//! this computer where we pick up a one-time code and exchange it for tokens.
//! The refresh token goes to the system keyring; access tokens live in memory.

mod callback;
mod config;
mod flow;
mod id_token;
mod tokens;
mod calendar;

pub use callback::{wait_for_code, Loopback};
pub use config::Config;
pub use flow::{authorize_url, challenge_for, random_token};
pub use tokens::{exchange_code, graph_token, refresh, revoke, xoauth2, Tokens};
pub(crate) use tokens::lost_sign_in;
pub use calendar::{calendar_config, calendar_token, exchange_calendar_code, CALENDAR_NOT_GRANTED};

#[cfg(test)]
mod tests {
    use super::callback::{parse_callback, MAX_CALLBACK_BYTES};
    use super::config::{
        GRAPH_SCOPE, MICROSOFT_TOKEN_URL, OUTLOOK_EXCHANGE_SCOPE, OUTLOOK_REFRESH_SCOPE,
    };
    use super::flow::url_safe;
    use super::id_token::{validate_direct_id_token, CLOCK_SKEW_SECS};
    use super::tokens::{check_token_endpoint, MAX_TOKEN_RESPONSE_BYTES};
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    fn identity_claims(now: u64) -> serde_json::Value {
        serde_json::json!({
            "iss": "https://accounts.google.com", "aud": "client-123", "sub": "subject-123",
            "iat": now, "exp": now + 3600, "nonce": "nonce-123",
            "email": "Katy@Gmail.com", "email_verified": true, "name": "Katy\u{7} Kat "
        })
    }

    /// Mock token-endpoint output, not a signed fixture. The production trust path is
    /// the authenticated HTTPS response, as documented above validate_direct_id_token.
    fn id_token(claims: &serde_json::Value) -> String {
        format!(
            "{}.{}.{}",
            url_safe(br#"{"alg":"RS256","typ":"JWT"}"#),
            url_safe(claims.to_string().as_bytes()),
            url_safe(b"mock-signature")
        )
    }

    fn token_response() -> serde_json::Value {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        serde_json::json!({
            "access_token": "ya29.token", "refresh_token": "1//refresh", "expires_in": 3599,
            "token_type": "Bearer", "id_token": id_token(&identity_claims(now))
        })
    }

    fn config(token_url: String) -> Config {
        Config {
            token_url,
            ..Config::google("client-123".into(), "secret".into())
        }
    }

    #[test]
    fn challenge_matches_the_pkce_specification() {
        // Example from RFC 7636, appendix B.
        assert_eq!(
            challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_ne!(random_token().unwrap(), random_token().unwrap());
    }

    #[test]
    fn authorize_url_carries_everything_google_needs() {
        let url = authorize_url(
            &config(String::new()),
            "http://127.0.0.1:4000",
            "chal",
            "st8",
            "nonce-123",
            "katy@gmail.com",
        )
        .unwrap();
        for part in [
            "client_id=client-123",
            "redirect_uri=http%3A%2F%2F127.0.0.1%3A4000",
            "code_challenge=chal",
            "code_challenge_method=S256",
            "state=st8",
            "nonce=nonce-123",
            "scope=https%3A%2F%2Fmail.google.com%2F+openid+email+profile&",
            "access_type=offline",
            "login_hint=katy%40gmail.com",
        ] {
            assert!(url.contains(part), "{part} missing in {url}");
        }
    }

    #[test]
    fn xoauth2_has_the_expected_shape() {
        assert_eq!(
            xoauth2("a@b.c", "tok"),
            "user=a@b.c\x01auth=Bearer tok\x01\x01"
        );
    }

    async fn get(port: u16, path: &str) -> String {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    #[tokio::test]
    async fn loopback_page_shows_the_logo_and_what_to_do_next() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let waiting = tokio::spawn(async move {
            wait_for_code(listener.into(), "good", Duration::from_secs(5)).await
        });
        let page = get(port, "/?state=good&code=4%2Fabc").await;
        waiting.await.unwrap().unwrap();
        assert!(page.contains("<svg"), "logo missing");
        assert!(page.contains("Go back to HankoMail"));
        // Only the page's own style block may run; nothing else is loaded.
        assert!(page.contains("default-src 'none'; style-src 'sha256-"));
        assert!(!page.contains("unsafe-inline"));
    }

    #[tokio::test]
    async fn loopback_accepts_only_the_matching_state() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let waiting = tokio::spawn(async move {
            wait_for_code(listener.into(), "good", Duration::from_secs(5)).await
        });
        get(port, "/favicon.ico").await; // ignored
        let page = get(port, "/?state=good&code=4%2Fabc").await;
        assert!(page.contains("Sign-in received"));
        assert_eq!(waiting.await.unwrap().unwrap(), "4/abc");

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let waiting = tokio::spawn(async move {
            wait_for_code(listener.into(), "good", Duration::from_secs(5)).await
        });
        assert!(get(port, "/?state=forged&code=x")
            .await
            .contains("400 Bad Request"));
        assert!(get(port, "/?error=access_denied")
            .await
            .contains("400 Bad Request"));
        assert!(get(port, "/?state=forged&error=access_denied")
            .await
            .contains("400 Bad Request"));
        assert!(get(port, "/?state=good&error=access_denied")
            .await
            .contains("Sign-in was not completed"));
        assert!(waiting
            .await
            .unwrap()
            .err()
            .unwrap()
            .0
            .contains("cancelled"));
    }

    #[test]
    fn google_sign_in_asks_who_signed_in_and_needs_no_typed_address() {
        let url = authorize_url(
            &config(String::new()),
            "http://127.0.0.1:4000",
            "chal",
            "st8",
            "nonce-123",
            "",
        )
        .unwrap();
        assert!(url.contains("openid+email+profile"), "{url}");
        assert!(!url.contains("login_hint"), "{url}");
    }

    #[test]
    fn the_identity_carries_the_name_without_control_characters() {
        let config = Config::google("client-123".into(), "secret".into());
        let token = id_token(&identity_claims(100_000));
        let identity = validate_direct_id_token(&config, &token, "nonce-123", 100_000)
            .unwrap()
            .unwrap();
        assert_eq!(identity.name.as_deref(), Some("Katy Kat"));
    }

    #[test]
    fn authorize_url_carries_everything_microsoft_needs() {
        let url = authorize_url(
            &Config::microsoft("app-1".into()),
            "http://localhost:4000",
            "chal",
            "st8",
            "nonce-123",
            "katy@outlook.com",
        )
        .unwrap();
        assert!(url.starts_with("https://login.microsoftonline.com/common/oauth2/v2.0/authorize?"));
        for part in [
            "client_id=app-1",
            "redirect_uri=http%3A%2F%2Flocalhost%3A4000",
            "code_challenge=chal",
            "IMAP.AccessAsUser.All",
            "SMTP.Send",
            "offline_access",
            "nonce=nonce-123",
            "openid+email+profile",
            "login_hint=katy%40outlook.com",
        ] {
            assert!(url.contains(part), "{part} missing in {url}");
        }
        assert!(!url.contains("access_type"), "a Google-only parameter");
    }

    #[tokio::test]
    async fn microsoft_comes_back_to_localhost_on_either_loopback_address() {
        let loopback = Loopback::bind(&Config::microsoft("app-1".into()))
            .await
            .unwrap();
        let port: u16 = loopback
            .redirect_uri
            .strip_prefix("http://localhost:")
            .expect("localhost, so any port matches")
            .parse()
            .unwrap();
        let waiting =
            tokio::spawn(
                async move { wait_for_code(loopback, "good", Duration::from_secs(5)).await },
            );
        assert!(get(port, "/?state=good&code=M.abc")
            .await
            .contains("Sign-in received"));
        assert_eq!(waiting.await.unwrap().unwrap(), "M.abc");

        // The same through the IPv6 loopback address, on computers that have one.
        let loopback = Loopback::bind(&Config::microsoft("app-1".into()))
            .await
            .unwrap();
        if loopback.listeners.len() == 2 {
            let port = loopback.listeners[1].local_addr().unwrap().port();
            let waiting = tokio::spawn(async move {
                wait_for_code(loopback, "good", Duration::from_secs(5)).await
            });
            let mut s = tokio::net::TcpStream::connect(("::1", port)).await.unwrap();
            s.write_all(b"GET /?state=good&code=M.six HTTP/1.1\r\nHost: x\r\n\r\n")
                .await
                .unwrap();
            let mut page = String::new();
            s.read_to_string(&mut page).await.unwrap();
            assert!(page.contains("Sign-in received"));
            assert_eq!(waiting.await.unwrap().unwrap(), "M.six");
        }

        let google = Loopback::bind(&Config::google("id".into(), String::new()))
            .await
            .unwrap();
        assert!(google.redirect_uri.starts_with("http://127.0.0.1:"));
    }

    #[tokio::test]
    async fn a_client_without_a_secret_sends_none() {
        let (url, server) = fake_token_server().await;
        let config = Config {
            token_url: url,
            ..Config::microsoft("app-1".into())
        };
        let tokens = refresh(&config, "old-refresh").await.unwrap();
        assert_eq!(
            tokens.refresh_token.as_deref(),
            Some("1//refresh"),
            "the rotated token is handed back"
        );
        let request = server.await.unwrap();
        assert!(
            request.contains("grant_type=refresh_token")
                && request.contains("refresh_token=old-refresh")
                && request.contains("client_id=app-1")
        );
        assert!(!request.contains("client_secret"), "{request}");
        let scope = request
            .split('&')
            .find_map(|pair| pair.strip_prefix("scope="))
            .expect("Microsoft renewals carry a scope");
        let scope = scope
            .replace('+', " ")
            .replace("%3A", ":")
            .replace("%2F", "/");
        assert_eq!(scope, OUTLOOK_REFRESH_SCOPE);
        for added_later in ["openid", "email", "profile"] {
            assert!(
                !scope.contains(added_later),
                "a renewal must not ask for {added_later}: {request}"
            );
        }
    }

    #[tokio::test]
    async fn google_renewals_keep_the_original_grant() {
        let (url, server) = fake_token_server().await;
        refresh(&config(url), "old-refresh").await.unwrap();
        let request = server.await.unwrap();
        assert!(!request.contains("scope="), "{request}");
    }

    /// A stand-in token endpoint: records the request and answers like Google does.
    async fn fake_token_server() -> (String, tokio::task::JoinHandle<String>) {
        fake_response(token_response().to_string(), "200 OK", String::new()).await
    }

    async fn fake_response(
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

    #[tokio::test]
    async fn code_exchange_sends_the_verifier_and_reads_tokens() {
        let (url, server) = fake_token_server().await;
        let tokens = exchange_code(
            &config(url),
            "4/abc",
            "verifier-xyz",
            "http://127.0.0.1:4000",
            "nonce-123",
        )
        .await
        .unwrap();
        assert_eq!(tokens.access_token, "ya29.token");
        assert_eq!(tokens.refresh_token.as_deref(), Some("1//refresh"));
        assert_eq!(tokens.expires_in, 3599);
        assert_eq!(tokens.signed_in_as().as_deref(), Some("katy@gmail.com"));
        let request = server.await.unwrap();
        for part in [
            "grant_type=authorization_code",
            "code=4%2Fabc",
            "code_verifier=verifier-xyz",
            "client_id=client-123",
            "redirect_uri=http%3A%2F%2F127.0.0.1%3A4000",
        ] {
            assert!(request.contains(part), "{part} missing in request");
        }
    }

    #[test]
    fn callback_rejects_ambiguous_or_unrelated_requests() {
        for request in [
            "POST /?state=good&code=x HTTP/1.1",
            "GET http://example.com/?state=good&code=x HTTP/1.1",
            "GET //example.com/?state=good&code=x HTTP/1.1",
            "GET /favicon.ico?state=good&code=x HTTP/1.1",
            "GET /?state=good&code=x#fragment HTTP/1.1",
            "GET /?state=good&state=good&code=x HTTP/1.1",
            "GET /?state=good&code=x&code=y HTTP/1.1",
            "GET /?state=good&error=access_denied&error=other HTTP/1.1",
            "GET /?state=good&code=x&error=access_denied HTTP/1.1",
            "GET /?state=good&code= HTTP/1.1",
            "GET /?state=good&code=x%00y HTTP/1.1",
            "GET /?state=wrong&code=x HTTP/1.1",
            "GET /?error=access_denied HTTP/1.1",
        ] {
            let (status, outcome) = parse_callback(request, "good");
            assert_ne!(status, "200 OK", "{request}");
            assert!(
                outcome.is_none(),
                "unrelated requests must not finish sign-in: {request}"
            );
        }
    }

    #[tokio::test]
    async fn slow_local_connections_do_not_block_the_real_callback() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let waiting = tokio::spawn(async move {
            wait_for_code(listener.into(), "good", Duration::from_secs(5)).await
        });
        let mut slow = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        slow.write_all(b"GET /?state=").await.unwrap();
        let page =
            tokio::time::timeout(Duration::from_secs(1), get(port, "/?state=good&code=real"))
                .await
                .unwrap();
        assert!(page.contains("Sign-in received"));
        assert_eq!(waiting.await.unwrap().unwrap(), "real");
    }

    #[tokio::test]
    async fn oversized_callback_is_rejected_without_ending_sign_in() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let waiting = tokio::spawn(async move {
            wait_for_code(listener.into(), "good", Duration::from_secs(5)).await
        });
        let mut oversized = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        oversized
            .write_all(&vec![b'x'; MAX_CALLBACK_BYTES])
            .await
            .unwrap();
        let mut response = String::new();
        oversized.read_to_string(&mut response).await.unwrap();
        assert!(response.contains("400 Bad Request"));
        assert!(get(port, "/?state=good&code=real")
            .await
            .contains("Sign-in received"));
        assert_eq!(waiting.await.unwrap().unwrap(), "real");
    }

    #[tokio::test]
    async fn callback_listener_expires() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let error = wait_for_code(listener.into(), "good", Duration::from_millis(10))
            .await
            .err()
            .unwrap();
        assert!(error.0.contains("timed out"));
    }

    #[test]
    fn identity_is_not_available_until_the_direct_exchange_validates_it() {
        let mut response = token_response();
        response["signed_in_address"] = "attacker@example.com".into();
        let unvalidated: Tokens = serde_json::from_value(response).unwrap();
        assert!(unvalidated.signed_in_as().is_none());

        let config = Config::google("client-123".into(), "secret".into());
        let token = id_token(&identity_claims(100_000));
        assert_eq!(
            validate_direct_id_token(&config, &token, "nonce-123", 100_000)
                .unwrap()
                .map(|identity| identity.address)
                .as_deref(),
            Some("katy@gmail.com")
        );
    }

    #[test]
    fn identity_rejects_wrong_provider_audience_nonce_time_and_unverified_email() {
        let config = Config::google("client-123".into(), "secret".into());
        for (claim, value) in [
            (
                "iss",
                serde_json::json!("https://accounts.google.com.attacker.example"),
            ),
            ("aud", serde_json::json!("another-client")),
            ("aud", serde_json::json!(["client-123", "untrusted-client"])),
            ("aud", serde_json::json!([])),
            ("azp", serde_json::json!("another-client")),
            ("nonce", serde_json::json!("another-request")),
            ("nonce", serde_json::Value::Null),
            ("exp", serde_json::json!(99_700)),
            ("iat", serde_json::json!(100_000 + CLOCK_SKEW_SECS + 1)),
            (
                "iat",
                serde_json::json!(100_000 - 900 - CLOCK_SKEW_SECS - 1),
            ),
            ("sub", serde_json::json!("")),
            ("email_verified", serde_json::json!(false)),
            ("email_verified", serde_json::Value::Null),
        ] {
            let mut claims = identity_claims(100_000);
            claims[claim] = value;
            assert!(
                validate_direct_id_token(&config, &id_token(&claims), "nonce-123", 100_000)
                    .is_err(),
                "accepted invalid {claim}"
            );
        }
        let mut claims = identity_claims(100_000);
        claims["aud"] = serde_json::json!(["client-123"]);
        claims["azp"] = "client-123".into();
        assert!(
            validate_direct_id_token(&config, &id_token(&claims), "nonce-123", 100_000).is_ok()
        );
    }

    #[test]
    fn identity_tolerates_a_few_minutes_of_clock_difference() {
        let config = Config::google("client-123".into(), "secret".into());
        let token = id_token(&identity_claims(100_000));
        for local_clock in [100_000 - 200, 100_000 + 200] {
            assert!(
                validate_direct_id_token(&config, &token, "nonce-123", local_clock).is_ok(),
                "{local_clock}"
            );
        }
    }

    #[test]
    fn identity_rejects_malformed_id_tokens() {
        let config = Config::google("client-123".into(), "secret".into());
        let payload = url_safe(identity_claims(100_000).to_string().as_bytes());
        for token in [
            "garbage".into(),
            format!("e30.{payload}"),
            format!("e30.not*base64.c2ln"),
            format!("{}.{payload}.c2ln.extra", url_safe(br#"{"alg":"RS256"}"#)),
        ] {
            assert!(validate_direct_id_token(&config, &token, "nonce-123", 100_000).is_err());
        }
    }

    #[test]
    fn a_microsoft_identity_says_whether_it_is_a_personal_account() {
        let config = Config::microsoft("app-1".into());
        for (tid, personal) in [
            ("9188040d-6c67-4c5b-b112-36a304b66dad", true),
            ("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee", false),
        ] {
            let mut claims = identity_claims(100_000);
            claims["tid"] = tid.into();
            claims["iss"] = format!("https://login.microsoftonline.com/{tid}/v2.0").into();
            claims["aud"] = "app-1".into();
            let identity =
                validate_direct_id_token(&config, &id_token(&claims), "nonce-123", 100_000)
                    .unwrap()
                    .unwrap();
            assert_eq!(identity.personal, personal, "{tid}");
        }
        let google = Config::google("client-123".into(), "secret".into());
        let token = id_token(&identity_claims(100_000));
        assert!(
            !validate_direct_id_token(&google, &token, "nonce-123", 100_000)
                .unwrap()
                .unwrap()
                .personal
        );
    }

    #[test]
    fn microsoft_identity_requires_an_exact_tenant_issuer() {
        let config = Config::microsoft("app-1".into());
        for tid in [
            "9188040d-6c67-4c5b-b112-36a304b66dad",
            "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
        ] {
            let mut claims = identity_claims(100_000);
            claims["tid"] = tid.into();
            claims["iss"] = format!("https://login.microsoftonline.com/{tid}/v2.0").into();
            claims["aud"] = "app-1".into();
            claims["email"] = serde_json::Value::Null;
            claims["preferred_username"] = "Katy@Outlook.com".into();
            assert_eq!(
                validate_direct_id_token(&config, &id_token(&claims), "nonce-123", 100_000)
                    .unwrap()
                    .map(|identity| identity.address)
                    .as_deref(),
                Some("katy@outlook.com")
            );
            claims["preferred_username"] = serde_json::Value::Null;
            assert!(
                validate_direct_id_token(&config, &id_token(&claims), "nonce-123", 100_000)
                    .unwrap()
                    .is_none(),
                "email is not guaranteed by Microsoft"
            );
            claims["iss"] =
                format!("https://login.microsoftonline.com.attacker.example/{tid}/v2.0").into();
            assert!(
                validate_direct_id_token(&config, &id_token(&claims), "nonce-123", 100_000)
                    .is_err()
            );
            claims["tid"] = "not-a-tenant".into();
            claims["iss"] = "https://login.microsoftonline.com/not-a-tenant/v2.0".into();
            assert!(
                validate_direct_id_token(&config, &id_token(&claims), "nonce-123", 100_000)
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn an_identity_that_fails_validation_is_not_used_and_does_not_fail_sign_in() {
        let (url, server) = fake_token_server().await;
        let tokens = exchange_code(
            &config(url),
            "code",
            "verifier",
            "http://127.0.0.1:4000",
            "wrong-nonce",
        )
        .await
        .unwrap();
        assert!(tokens.signed_in_as().is_none());
        server.await.unwrap();

        let mut response = token_response();
        response["id_token"] = serde_json::Value::Null;
        let (url, server) = fake_response(response.to_string(), "200 OK", String::new()).await;
        let tokens = exchange_code(
            &config(url),
            "code",
            "verifier",
            "http://127.0.0.1:4000",
            "nonce-123",
        )
        .await
        .unwrap();
        assert!(tokens.signed_in_as().is_none());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn invalid_token_responses_are_rejected() {
        for (field, value) in [
            ("access_token", serde_json::json!("")),
            ("access_token", serde_json::json!("token\u{1}injection")),
            ("token_type", serde_json::json!("MAC")),
            ("token_type", serde_json::Value::Null),
            ("expires_in", serde_json::json!(0)),
            ("expires_in", serde_json::json!(-1)),
            ("expires_in", serde_json::json!(i64::MAX)),
            ("scope", serde_json::json!("openid email")),
        ] {
            let mut response = token_response();
            response[field] = value;
            let (url, server) = fake_response(response.to_string(), "200 OK", String::new()).await;
            assert!(
                refresh(&config(url), "saved-refresh").await.is_err(),
                "accepted invalid {field}"
            );
            server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn refresh_keeps_identity_private_and_does_not_invent_refresh_tokens() {
        for new_refresh in [
            serde_json::Value::Null,
            serde_json::json!(""),
            serde_json::json!("rotated-refresh"),
        ] {
            let mut response = token_response();
            response["refresh_token"] = new_refresh.clone();
            let (url, server) = fake_response(response.to_string(), "200 OK", String::new()).await;
            let tokens = refresh(&config(url), "saved-refresh").await.unwrap();
            assert!(tokens.signed_in_as().is_none());
            assert!(tokens.id_token.is_none());
            let expected = new_refresh.as_str().filter(|value| !value.is_empty());
            assert_eq!(tokens.refresh_token.as_deref(), expected);
            server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn microsoft_requires_mail_protocol_scopes_not_graph_scopes() {
        for (scope, accepted) in [
            ("https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send", true),
            ("https://outlook.office365.com/IMAP.AccessAsUser.All https://outlook.office365.com/SMTP.Send", true),
            ("IMAP.AccessAsUser.All SMTP.Send", true),
            ("https://graph.microsoft.com/Mail.Read https://graph.microsoft.com/Mail.Send", false),
            ("https://outlook.office.com.attacker.example/IMAP.AccessAsUser.All https://outlook.office.com.attacker.example/SMTP.Send", false),
            ("IMAP.AccessAsUser.All", false),
        ] {
            let mut response = token_response();
            response["scope"] = scope.into();
            let (url, server) = fake_response(response.to_string(), "200 OK", String::new()).await;
            let config = Config { token_url: url, ..Config::microsoft("app-1".into()) };
            assert_eq!(refresh(&config, "saved-refresh").await.is_ok(), accepted, "{scope}");
            server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn token_requests_do_not_follow_redirects_or_expose_error_bodies() {
        let destination = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let location = format!(
            "Location: http://127.0.0.1:{}/leak\r\n",
            destination.local_addr().unwrap().port()
        );
        let (url, server) = fake_response(String::new(), "307 Temporary Redirect", location).await;
        assert!(refresh(&config(url), "saved-secret").await.is_err());
        server.await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(20), destination.accept())
                .await
                .is_err()
        );

        let (url, server) = fake_response(
            r#"{"error":"invalid_client","error_description":"sensitive-secret-value"}"#.into(),
            "400 Bad Request",
            String::new(),
        )
        .await;
        let error = refresh(&config(url), "saved-secret").await.err().unwrap();
        assert!(!error.0.contains("sensitive-secret-value"));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn token_response_size_is_bounded() {
        let (url, server) = fake_response(
            "x".repeat(MAX_TOKEN_RESPONSE_BYTES + 1),
            "200 OK",
            String::new(),
        )
        .await;
        let error = refresh(&config(url), "saved-refresh").await.err().unwrap();
        assert!(error.0.contains("oversized"));
        server.await.unwrap();
    }

    #[test]
    fn token_endpoint_is_pinned_to_the_expected_provider() {
        assert!(check_token_endpoint(&Config::google("id".into(), String::new())).is_ok());
        assert!(check_token_endpoint(&Config::microsoft("id".into())).is_ok());
        for url in [
            "http://oauth2.googleapis.com/token",
            "https://oauth2.googleapis.com.attacker.example/token",
            "https://oauth2.googleapis.com/token?redirect=elsewhere",
            MICROSOFT_TOKEN_URL,
        ] {
            assert!(check_token_endpoint(&config(url.into())).is_err(), "{url}");
        }
    }

    fn form_scope(request: &str) -> Option<String> {
        request
            .split('&')
            .find_map(|pair| pair.strip_prefix("scope="))
            .map(|scope| {
                scope
                    .replace('+', " ")
                    .replace("%3A", ":")
                    .replace("%2F", "/")
            })
    }

    #[test]
    fn microsoft_sign_in_also_asks_to_manage_mail_categories_over_graph() {
        assert!(Config::microsoft("app-1".into())
            .scope
            .contains(GRAPH_SCOPE));
        assert!(!OUTLOOK_REFRESH_SCOPE.contains("graph"));
    }

    #[tokio::test]
    async fn a_microsoft_code_exchange_asks_for_the_mail_token_and_who_signed_in() {
        let (url, server) = fake_token_server().await;
        let config = Config {
            token_url: url,
            ..Config::microsoft("app-1".into())
        };
        exchange_code(&config, "M.abc", "v", "http://localhost:4000", "n")
            .await
            .unwrap();
        let request = server.await.unwrap();
        assert_eq!(
            form_scope(&request).as_deref(),
            Some(OUTLOOK_EXCHANGE_SCOPE)
        );
    }

    #[tokio::test]
    async fn a_graph_token_asks_for_graph_and_needs_it_granted() {
        for (scope, accepted) in [
            ("https://graph.microsoft.com/Mail.ReadWrite", true),
            ("Mail.ReadWrite", true),
            ("https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send", false),
            ("https://graph.microsoft.com/Mail.Read", false),
        ] {
            let mut response = token_response();
            response["scope"] = scope.into();
            let (url, server) = fake_response(response.to_string(), "200 OK", String::new()).await;
            let config = Config { token_url: url, ..Config::microsoft("app-1".into()) };
            let tokens = graph_token(&config, "saved-refresh").await;
            assert_eq!(tokens.is_ok(), accepted, "{scope}");
            let request = server.await.unwrap();
            assert_eq!(form_scope(&request).as_deref(), Some(format!("{GRAPH_SCOPE} offline_access").as_str()));
        }
    }
}
