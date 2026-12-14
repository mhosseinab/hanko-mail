//! Credentials and connections: the keyring, OAuth tokens and the two kinds of IMAP session.

use crate::db;
use crate::error::{Error, Result};
use crate::imap::{self, Session};
use crate::model::*;
use crate::oauth;
use crate::state::AppState;

// ---------- passwords ----------

pub(crate) async fn save_password(address: String, password: String) -> Result<()> {
    tokio::task::spawn_blocking(move || -> Result<()> {
        keyring::Entry::new(crate::KEYRING_SERVICE, &address)?.set_password(&password)?;
        Ok(())
    })
    .await?
    .map_err(|e| {
        Error(format!(
            "Could not save the password in the system keyring: {}",
            e.0
        ))
    })
}

pub(crate) async fn load_password(address: String) -> Result<String> {
    tokio::task::spawn_blocking(move || -> Result<String> {
        Ok(keyring::Entry::new(crate::KEYRING_SERVICE, &address)?.get_password()?)
    })
    .await?
    .map_err(|e| {
        Error(format!(
            "Could not read the password from the system keyring: {}",
            e.0
        ))
    })
}

pub(crate) async fn forget_password(address: String) {
    let _ = tokio::task::spawn_blocking(move || {
        keyring::Entry::new(crate::KEYRING_SERVICE, &address).and_then(|e| e.delete_credential())
    })
    .await;
}

/// The key of the encrypted database, kept in the system keyring.
/// Made on first use; never recreated when a database already depends on it.
pub fn database_key(database: &std::path::Path) -> std::result::Result<String, String> {
    let keyring_error = |e: keyring::Error| {
        format!("HankoMail could not use the system keyring, which holds the key of its mail database: {e}")
    };
    let entry =
        keyring::Entry::new(crate::KEYRING_SERVICE, "database-key").map_err(keyring_error)?;
    match entry.get_password() {
        Ok(key) => Ok(key),
        Err(keyring::Error::NoEntry) if database.exists() && !crate::store::is_plain(database) => Err(format!(
            "The key for the mail database is missing from the system keyring. To start again with an empty app, delete {}.",
            database.display()
        )),
        Err(keyring::Error::NoEntry) => {
            let mut bytes = [0u8; 32];
            getrandom::fill(&mut bytes).map_err(|e| format!("No random numbers available: {e}"))?;
            let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            entry.set_password(&key).map_err(keyring_error)?;
            Ok(key)
        }
        Err(e) => Err(keyring_error(e)),
    }
}

/// A client ID built into official packages. Other builds have none, and the user enters their own.
fn built_in(value: Option<&'static str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
}

/// What HankoMail signs in to a provider with: the client ID entered in Settings, or else the built-in one.
pub(crate) fn oauth_config(state: &AppState, provider: Provider) -> Result<oauth::Config> {
    let conn = state.conn();
    match provider {
        Provider::Google => {
            let (id, secret) = match crate::settings::google_client_id(&conn)? {
                Some(id) => (
                    id,
                    crate::settings::google_client_secret(&conn)?.unwrap_or_default(),
                ),
                // Google refuses a desktop client's code exchange without its secret. A build
                // that got the ID but not the secret (a pull request from a fork, say) has no
                // working Google sign-in, so it offers none.
                None => built_in(option_env!("HANKOMAIL_GOOGLE_CLIENT_ID"))
                    .zip(built_in(option_env!("HANKOMAIL_GOOGLE_CLIENT_SECRET")))
                    .ok_or(Error(
                        "Enter your Google client ID in Settings, under Accounts, first.".into(),
                    ))?,
            };
            Ok(oauth::Config::google(id, secret))
        }
        Provider::Microsoft => {
            let id = crate::settings::microsoft_client_id(&conn)?
                .or_else(|| built_in(option_env!("HANKOMAIL_MICROSOFT_CLIENT_ID")))
                .ok_or(Error("This copy of HankoMail has no Microsoft client ID. Enter one in Settings, under Accounts, first.".into()))?;
            Ok(oauth::Config::microsoft(id))
        }
    }
}

/// The account's address, settings and a secret that works right now:
/// its password, or a fresh access token.
pub(crate) async fn account_secret(
    state: &AppState,
    account_id: i64,
) -> Result<(String, AccountSettings, Secret)> {
    let (address, settings) = db::account_settings(&state.conn(), account_id)?;
    let Some(provider) = settings.provider() else {
        let stored = load_password(address.clone()).await?;
        return Ok((address, settings, Secret::Password(stored)));
    };
    let token = renewed_token(state, account_id, &address, provider, &state.tokens, Grant::Mail).await?;
    Ok((address, settings, Secret::OAuthToken(token)))
}

/// A Microsoft Graph token for an Outlook account's categories.
pub(crate) async fn graph_secret(state: &AppState, account_id: i64) -> Result<String> {
    let (address, _) = db::account_settings(&state.conn(), account_id)?;
    renewed_token(state, account_id, &address, Provider::Microsoft, &state.graph_tokens, Grant::Graph).await
}

/// What a lost calendar grant says: the calendar is reconnected, the mail account stays.
pub(crate) const CALENDAR_RECONNECT: &str =
    "The calendar's access for this account has ended. Reconnect calendar and allow it again.";

/// What Calendar says for an account with no incoming mail server, whose sign-in CalDAV would use.
pub(crate) const CALENDAR_NEEDS_CALDAV: &str =
    "Calendar needs this account's incoming mail server. Add it in Settings first.";

/// What a calendar request says once Calendar is off for the account, or the account is gone.
const CALENDAR_OFF: &str = "Calendar was switched off for this account. Nothing was changed.";

/// A calendar access token for a Google or Microsoft account. It comes from the refresh token
/// the mail sign-in stored and is kept in `runtime.tokens`, never with the mail tokens.
pub(crate) async fn calendar_secret(
    state: &AppState,
    runtime: &crate::calendar::Runtime,
    account_id: i64,
) -> Result<String> {
    let (address, settings) = db::account_settings(&state.conn(), account_id)?;
    let provider = settings.provider().ok_or(Error(CALENDAR_NEEDS_CALDAV.into()))?;
    // Account ids are reused: a token is handed out only while this account has Calendar on.
    if db::calendar_account(&state.conn(), account_id)?.is_none() {
        runtime.tokens.lock().unwrap().remove(&account_id);
        return Err(Error(CALENDAR_OFF.into()));
    }
    renewed_token(state, account_id, &address, provider, &runtime.tokens, Grant::Calendar).await
}

/// Access tokens per account, with their expiry (Unix seconds).
pub(crate) type TokenCache = std::sync::Mutex<std::collections::HashMap<i64, (String, i64)>>;

/// What an access token is for. Each has its own cache.
#[derive(Clone, Copy)]
enum Grant {
    Mail,
    /// Outlook's categories over Microsoft Graph.
    Graph,
    Calendar,
}

fn cached(cache: &TokenCache, account_id: i64) -> Option<String> {
    let (token, expires) = cache.lock().unwrap().get(&account_id).cloned()?;
    (expires > crate::now() + 60).then_some(token)
}

/// An access token from `cache`, or renewed with the refresh token in the keyring.
/// Mail, Graph and calendar tokens are kept apart, each in the cache its caller passes.
async fn renewed_token(
    state: &AppState,
    account_id: i64,
    address: &str,
    provider: Provider,
    cache: &TokenCache,
    grant: Grant,
) -> Result<String> {
    if let Some(token) = cached(cache, account_id) {
        return Ok(token);
    }
    // Only one caller per account can use and replace its refresh token at a time. Recheck
    // the cache after waiting: the caller before may have renewed it already.
    let renewal = state
        .renewals
        .lock()
        .unwrap()
        .entry(account_id)
        .or_default()
        .clone();
    let _renewing = renewal.lock().await;
    if let Some(token) = cached(cache, account_id) {
        return Ok(token);
    }
    let stored = load_password(address.to_string()).await?;
    // For these accounts the keyring holds the refresh token.
    let config = oauth_config(state, provider)?;
    renew(state, account_id, address, &config, &stored, cache, grant).await
}

/// Trade the stored refresh token for an access token, keep a rotated refresh token and cache
/// the access token. Called under the account's renewal lock.
async fn renew(
    state: &AppState,
    account_id: i64,
    address: &str,
    config: &oauth::Config,
    stored: &str,
    cache: &TokenCache,
    grant: Grant,
) -> Result<String> {
    let tokens = match grant {
        Grant::Mail => oauth::refresh(config, stored).await?,
        Grant::Graph => oauth::graph_token(config, stored).await?,
        Grant::Calendar => oauth::calendar_token(config, stored)
            .await
            .map_err(|e| {
                if e.0 == oauth::CALENDAR_NOT_GRANTED {
                    Error(CALENDAR_RECONNECT.into())
                } else {
                    e
                }
            })?,
    };
    {
        // The account may have been removed while the provider was answering. Its token
        // must not come back into the keyring then: removal waits for this lock too.
        let _saving = state.credentials.lock().await;
        if !db::account_exists(&state.conn(), account_id)? {
            return Err(Error("This account was removed.".into()));
        }
        // Calendar may be switched off, or the account replaced, while the provider answers.
        if let Grant::Calendar = grant {
            calendar_unchanged(state, account_id, address)?;
        }
        // Microsoft replaces the refresh token each time it is used. Keep the new one.
        if let Some(next) = tokens.refresh_token.filter(|next| *next != stored) {
            save_password(address.to_string(), next).await?;
        }
        cache.lock().unwrap().insert(
            account_id,
            (
                tokens.access_token.clone(),
                crate::now() + tokens.expires_in,
            ),
        );
    }
    Ok(tokens.access_token)
}

/// Refuses unless the account still has `address` and Calendar on. Called under the
/// credentials lock.
fn calendar_unchanged(state: &AppState, account_id: i64, address: &str) -> Result<()> {
    let conn = state.conn();
    let (now, _) = db::account_settings(&conn, account_id)?;
    if now != address || db::calendar_account(&conn, account_id)?.is_none() {
        return Err(Error(CALENDAR_OFF.into()));
    }
    Ok(())
}

pub(crate) async fn connect_account(state: &AppState, account_id: i64) -> Result<Session> {
    let (_, settings, secret) = account_secret(state, account_id).await?;
    let imap = settings
        .imap
        .ok_or(Error("This account has no IMAP server.".into()))?;
    imap::connect_with(&imap, &secret).await
}

/// Borrow the account's interactive connection, opening one if needed.
pub(crate) async fn take_session(state: &AppState, account_id: i64) -> Result<Session> {
    if let Some(session) = state.interactive.lock().await.remove(&account_id) {
        return Ok(session);
    }
    connect_account(state, account_id).await
}

pub(crate) async fn return_session(state: &AppState, account_id: i64, session: Session) {
    state.interactive.lock().await.insert(account_id, session);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Runtime;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn a_built_in_client_id_is_trimmed_and_blank_means_none() {
        assert_eq!(built_in(None), None);
        assert_eq!(built_in(Some("")), None);
        assert_eq!(built_in(Some(" \t\n")), None);
        assert_eq!(built_in(Some("abc.apps")), Some("abc.apps".to_string()));
        assert_eq!(built_in(Some("  abc.apps\n")), Some("abc.apps".to_string()));
        // Only the ends are trimmed.
        assert_eq!(built_in(Some("a b")), Some("a b".to_string()));
    }

    // ---------- S11B: each token in its own cache ----------

    fn state_with(provider: Provider) -> AppState {
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings {
            oauth: true,
            provider: Some(provider),
            ..Default::default()
        };
        db::insert_account(&conn, "sam@example.com", "Sam", settings.stored_kind(), &settings).unwrap();
        AppState {
            db: std::sync::Arc::new(std::sync::Mutex::new(conn)),
            interactive: Default::default(),
            wakers: Default::default(),
            retries: Default::default(),
            outbox_wake: Default::default(),
            tray: Default::default(),
            update: Default::default(),
            tokens: Default::default(),
            graph_tokens: Default::default(),
            sign_ins: Default::default(),
            renewals: Default::default(),
            credentials: Default::default(),
        }
    }

    /// A stand-in token endpoint: answers once with `status` and `body`, and hands back the
    /// request body it got.
    async fn endpoint(status: &'static str, body: serde_json::Value) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://127.0.0.1:{}/token", listener.local_addr().unwrap().port());
        let task = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = vec![0u8; 8192];
            loop {
                let n = stream.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&request).to_string();
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let length = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                    if n == 0 || rest.len() >= length {
                        break;
                    }
                }
            }
            let body = body.to_string();
            let _ = stream
                .write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes())
                .await;
            let text = String::from_utf8_lossy(&request).to_string();
            text.split_once("\r\n\r\n").unwrap().1.replace("%2F", "/").replace("%3A", ":").replace('+', " ")
        });
        (url, task)
    }

    fn granted(access: &str, refresh: &str, scope: &str) -> serde_json::Value {
        serde_json::json!({
            "access_token": access, "refresh_token": refresh, "expires_in": 3599,
            "token_type": "Bearer", "scope": scope
        })
    }

    fn microsoft(token_url: String) -> oauth::Config {
        oauth::Config { token_url, ..oauth::Config::microsoft("app-1".into()) }
    }

    fn token_in(cache: &TokenCache) -> Option<String> {
        cache.lock().unwrap().get(&1).map(|(token, _)| token.clone())
    }

    #[tokio::test]
    async fn a_calendar_token_comes_from_its_own_cache_never_the_mail_one() {
        let state = state_with(Provider::Microsoft);
        let runtime = Runtime::default();
        db::enable_calendar(&state.conn(), 1, CalendarSource::Microsoft, None).unwrap();
        let later = crate::now() + 3600;
        state.tokens.lock().unwrap().insert(1, ("mail-access".into(), later));
        runtime.tokens.lock().unwrap().insert(1, ("calendar-access".into(), later));
        assert_eq!(calendar_secret(&state, &runtime, 1).await.unwrap(), "calendar-access");
        let (_, _, secret) = account_secret(&state, 1).await.unwrap();
        assert!(matches!(secret, Secret::OAuthToken(token) if token == "mail-access"));

        // A renewal for the calendar fills the calendar's cache only.
        runtime.tokens.lock().unwrap().clear();
        let reply = granted("calendar-new", "stored-refresh", "https://graph.microsoft.com/Calendars.ReadWrite");
        let (url, _) = endpoint("200 OK", reply).await;
        let token = renew(&state, 1, "sam@example.com", &microsoft(url), "stored-refresh", &runtime.tokens, Grant::Calendar).await.unwrap();
        assert_eq!(token, "calendar-new");
        assert_eq!(token_in(&runtime.tokens).as_deref(), Some("calendar-new"));
        assert_eq!(token_in(&state.tokens).as_deref(), Some("mail-access"));
        assert_eq!(token_in(&state.graph_tokens), None);
    }

    #[tokio::test]
    async fn mail_and_graph_renewals_use_their_own_caches() {
        let state = state_with(Provider::Microsoft);
        let later = crate::now() + 3600;
        state.tokens.lock().unwrap().insert(1, ("mail-access".into(), later));
        state.graph_tokens.lock().unwrap().insert(1, ("graph-access".into(), later));
        let (_, _, secret) = account_secret(&state, 1).await.unwrap();
        assert!(matches!(secret, Secret::OAuthToken(token) if token == "mail-access"));
        assert_eq!(graph_secret(&state, 1).await.unwrap(), "graph-access");

        state.tokens.lock().unwrap().clear();
        state.graph_tokens.lock().unwrap().clear();
        let mail = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send";
        let (url, request) = endpoint("200 OK", granted("mail-new", "stored-refresh", mail)).await;
        renew(&state, 1, "sam@example.com", &microsoft(url), "stored-refresh", &state.tokens, Grant::Mail).await.unwrap();
        assert!(request.await.unwrap().contains("IMAP.AccessAsUser.All"));
        assert_eq!(token_in(&state.tokens).as_deref(), Some("mail-new"));
        assert_eq!(token_in(&state.graph_tokens), None);

        let graph = "https://graph.microsoft.com/Mail.ReadWrite";
        let (url, request) = endpoint("200 OK", granted("graph-new", "stored-refresh", graph)).await;
        renew(&state, 1, "sam@example.com", &microsoft(url), "stored-refresh", &state.graph_tokens, Grant::Graph).await.unwrap();
        assert!(request.await.unwrap().contains("Mail.ReadWrite"));
        assert_eq!(token_in(&state.graph_tokens).as_deref(), Some("graph-new"));
        assert_eq!(token_in(&state.tokens).as_deref(), Some("mail-new"));
    }

    #[tokio::test]
    async fn a_microsoft_calendar_connect_caches_nothing_and_renews_from_the_mail_refresh_token() {
        let state = state_with(Provider::Microsoft);
        let runtime = Runtime::default();
        let consent: oauth::Tokens = serde_json::from_value(granted(
            "consent-access",
            "consent-refresh",
            "https://graph.microsoft.com/Calendars.ReadWrite",
        ))
        .unwrap();
        let attempt = state.sign_ins.begin("req-1".into()).unwrap();
        let account = crate::calendar::connect::save_consent(
            &state, &runtime, &attempt, 1, "sam@example.com", Provider::Microsoft, consent,
        )
        .await
        .unwrap();
        assert_eq!(account.source, CalendarSource::Microsoft);
        assert!(runtime.tokens.lock().unwrap().is_empty(), "the consent's token is not kept");
        assert!(state.tokens.lock().unwrap().is_empty());

        let reply = granted("calendar-access", "mail-refresh", "https://graph.microsoft.com/Calendars.ReadWrite");
        let (url, request) = endpoint("200 OK", reply).await;
        let token = renew(&state, 1, "sam@example.com", &microsoft(url), "mail-refresh", &runtime.tokens, Grant::Calendar).await.unwrap();
        assert_eq!(token, "calendar-access");
        let request = request.await.unwrap();
        assert!(request.contains("refresh_token=mail-refresh"), "renewed with the stored mail refresh token");
        assert!(request.contains("Calendars.ReadWrite"));
        assert_eq!(token_in(&runtime.tokens).as_deref(), Some("calendar-access"));
        assert!(state.tokens.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_cached_calendar_token_is_refused_without_calendar_on() {
        let state = state_with(Provider::Microsoft);
        let runtime = Runtime::default();
        runtime.tokens.lock().unwrap().insert(1, ("left-calendar".into(), crate::now() + 3600));
        assert!(calendar_secret(&state, &runtime, 1).await.is_err());
        assert!(runtime.tokens.lock().unwrap().is_empty(), "the left token is dropped");
    }

    #[tokio::test]
    async fn a_calendar_renewal_without_calendar_on_caches_nothing() {
        let state = state_with(Provider::Microsoft);
        let runtime = Runtime::default();
        let result = calendar_renewal_across(&state, &runtime, |_, _| {}).await;
        assert!(result.is_err());
        assert!(runtime.tokens.lock().unwrap().is_empty());
    }

    /// A stand-in token endpoint that tells `asked` when the request arrived and answers only
    /// once `answer` is notified.
    async fn held_endpoint(
        body: serde_json::Value,
        asked: std::sync::Arc<tokio::sync::Notify>,
        answer: std::sync::Arc<tokio::sync::Notify>,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://127.0.0.1:{}/token", listener.local_addr().unwrap().port());
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 8192];
            let _ = stream.read(&mut buffer).await.unwrap();
            asked.notify_one();
            answer.notified().await;
            let body = body.to_string();
            let _ = stream
                .write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes())
                .await;
        });
        url
    }

    /// Renews the calendar token while `meanwhile` runs between the request and the answer.
    async fn calendar_renewal_across(state: &AppState, runtime: &Runtime, meanwhile: impl FnOnce(&AppState, &Runtime)) -> Result<String> {
        let asked = std::sync::Arc::new(tokio::sync::Notify::new());
        let answer = std::sync::Arc::new(tokio::sync::Notify::new());
        let reply = granted("calendar-late", "stored-refresh", "https://graph.microsoft.com/Calendars.ReadWrite");
        let url = held_endpoint(reply, asked.clone(), answer.clone()).await;
        let config = microsoft(url);
        let renewing = renew(state, 1, "sam@example.com", &config, "stored-refresh", &runtime.tokens, Grant::Calendar);
        let (result, ()) = tokio::join!(renewing, async {
            asked.notified().await;
            meanwhile(state, runtime);
            answer.notify_one();
        });
        result
    }

    #[tokio::test]
    async fn a_calendar_renewal_finishing_after_disconnect_caches_nothing() {
        let state = state_with(Provider::Microsoft);
        let runtime = Runtime::default();
        db::enable_calendar(&state.conn(), 1, CalendarSource::Microsoft, None).unwrap();
        let result = calendar_renewal_across(&state, &runtime, |state, runtime| {
            crate::calendar::connect::disconnect(state, runtime, 1).unwrap();
        })
        .await;
        assert!(result.is_err());
        assert!(runtime.tokens.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_calendar_renewal_never_lands_on_an_account_that_reused_the_id() {
        let state = state_with(Provider::Microsoft);
        let runtime = Runtime::default();
        db::enable_calendar(&state.conn(), 1, CalendarSource::Microsoft, None).unwrap();
        let result = calendar_renewal_across(&state, &runtime, |state, _| {
            let conn = state.conn();
            db::delete_account(&conn, 1).unwrap();
            let settings = AccountSettings { oauth: true, provider: Some(Provider::Microsoft), ..Default::default() };
            assert_eq!(db::insert_account(&conn, "pat@example.com", "Pat", settings.stored_kind(), &settings).unwrap(), 1);
            db::enable_calendar(&conn, 1, CalendarSource::Microsoft, None).unwrap();
        })
        .await;
        assert!(result.is_err());
        assert!(runtime.tokens.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_lost_calendar_grant_asks_to_reconnect_calendar() {
        let state = state_with(Provider::Microsoft);
        let runtime = Runtime::default();
        let lost = serde_json::json!({"error": "invalid_grant", "error_description": "made-up"});
        let mail_only = granted("calendar-access", "stored-refresh", "https://outlook.office.com/IMAP.AccessAsUser.All");
        for (status, reply) in [("400 Bad Request", lost), ("200 OK", mail_only)] {
            let (url, _) = endpoint(status, reply).await;
            let error = renew(&state, 1, "sam@example.com", &microsoft(url), "stored-refresh", &runtime.tokens, Grant::Calendar)
                .await
                .unwrap_err();
            assert_eq!(error.0, CALENDAR_RECONNECT, "{status}");
            assert!(error.0.contains("Reconnect calendar") && !error.0.contains("Remove the account"));
        }
        assert!(runtime.tokens.lock().unwrap().is_empty());
    }
}
