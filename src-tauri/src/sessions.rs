//! Credentials and connections: the keyring, OAuth tokens and the two kinds of IMAP session.

use rusqlite::Connection;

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
            let key = new_database_key()?;
            entry.set_password(&key).map_err(keyring_error)?;
            Ok(key)
        }
        Err(e) => Err(keyring_error(e)),
    }
}

/// A fresh random key for an encrypted database: 32 bytes, in hex.
pub fn new_database_key() -> std::result::Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("No random numbers available: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// A client ID built into official packages. Other builds have none, and the user enters their own.
fn built_in(value: Option<&'static str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
}

/// What HankoMail signs in to a provider with: the client ID entered in Settings, or else the built-in one.
pub(crate) async fn oauth_config(state: &AppState, provider: Provider) -> Result<oauth::Config> {
    state.read(move |conn| provider_config(conn, provider)).await
}

fn provider_config(conn: &Connection, provider: Provider) -> Result<oauth::Config> {
    match provider {
        Provider::Google => {
            let (id, secret) = match crate::settings::google_client_id(conn)? {
                Some(id) => (
                    id,
                    crate::settings::google_client_secret(conn)?.unwrap_or_default(),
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
            let id = crate::settings::microsoft_client_id(conn)?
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
    let owner = AccountOwner::new(&state.renewals, account_id);
    let (address, settings) = state.read(move |conn| db::account_settings(conn, account_id)).await?;
    let Some(provider) = settings.provider() else {
        let stored = load_password(address.clone()).await?;
        return Ok((address, settings, Secret::Password(stored)));
    };
    let token = renewed_token(state, &owner, &address, provider, &state.tokens, Grant::Mail).await?;
    Ok((address, settings, Secret::OAuthToken(token)))
}

/// A Microsoft Graph token for an Outlook account's categories.
pub(crate) async fn graph_secret(state: &AppState, account_id: i64) -> Result<String> {
    graph_secret_for(state, &AccountOwner::new(&state.renewals, account_id)).await
}

pub(crate) async fn graph_secret_for(state: &AppState, owner: &AccountOwner) -> Result<String> {
    owner.check()?;
    let id = owner.id;
    let (address, settings) = state.read(move |conn| db::account_settings(conn, id)).await?;
    if settings.provider() != Some(Provider::Microsoft) {
        return Err(Error("Microsoft Graph requires an Outlook account.".into()));
    }
    renewed_token(state, owner, &address, Provider::Microsoft, &state.graph_tokens, Grant::Graph).await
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
    let owner = AccountOwner::new(&state.renewals, account_id);
    let (address, settings) = state.read(move |conn| db::account_settings(conn, account_id)).await?;
    let provider = settings.provider().ok_or(Error(CALENDAR_NEEDS_CALDAV.into()))?;
    // Account ids are reused: a token is handed out only while this account has Calendar on.
    if state.read(move |conn| db::calendar_account(conn, account_id)).await?.is_none() {
        runtime.tokens.lock().unwrap().remove(&account_id);
        return Err(Error(CALENDAR_OFF.into()));
    }
    renewed_token(state, &owner, &address, provider, &runtime.tokens, Grant::Calendar).await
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

type Renewal = std::sync::Arc<tokio::sync::Mutex<()>>;
pub(crate) type Renewals = std::sync::Arc<std::sync::Mutex<std::collections::HashMap<i64, Renewal>>>;

/// An access token from `cache`, or renewed with the refresh token in the keyring.
/// Mail, Graph and calendar tokens are kept apart, each in the cache its caller passes.
async fn renewed_token(
    state: &AppState,
    owner: &AccountOwner,
    address: &str,
    provider: Provider,
    cache: &TokenCache,
    grant: Grant,
) -> Result<String> {
    let account_id = owner.id;
    if let Some(token) = cached(cache, account_id) {
        owner.check()?;
        return Ok(token);
    }
    // Only one caller per account can use and replace its refresh token at a time. Recheck
    // the cache after waiting: the caller before may have renewed it already.
    let _renewing = owner.renewal.lock().await;
    // Read the generation and refresh token together, but never block sign-in on the network.
    let reading = state.credentials.lock().await;
    owner.check()?;
    if let Some(token) = cached(cache, account_id) {
        return Ok(token);
    }
    let generation = state.sign_in_generation(account_id);
    let stored = load_password(address.to_string()).await?;
    drop(reading);
    let config = oauth_config(state, provider).await?;
    renew(state, (account_id, &owner.renewal, generation), address, &config, &stored, cache, grant).await
}

/// Trade the stored refresh token for an access token, keep a rotated refresh token and cache
/// the access token. Called under the account's renewal lock, `renewal`.
async fn renew(
    state: &AppState,
    (account_id, renewal, generation): (i64, &Renewal, u64),
    address: &str,
    config: &oauth::Config,
    stored: &str,
    cache: &TokenCache,
    grant: Grant,
) -> Result<String> {
    let response = match grant {
        Grant::Mail => oauth::refresh(config, stored).await.map_err(|e| {
            if e.0 == oauth::lost_sign_in(config.provider) {
                Error(format!("{} no longer accepts the saved sign-in. Sign in again to sync mail.", config.provider.name()))
            } else {
                e
            }
        }),
        Grant::Graph => oauth::graph_token(config, stored).await,
        Grant::Calendar => oauth::calendar_token(config, stored)
            .await
            .map_err(|e| {
                if e.0 == oauth::CALENDAR_NOT_GRANTED {
                    Error(CALENDAR_RECONNECT.into())
                } else {
                    e
                }
            }),
    };
    let _saving = state.credentials.lock().await;
    // A reconnect supersedes both a rotated token and a refusal of the old grant.
    if state.sign_in_generation(account_id) != generation {
        if matches!(grant, Grant::Mail) && same_renewal(&state.renewals, account_id, renewal) {
            if let Some(token) = cached(cache, account_id) {
                return Ok(token);
            }
        }
        return Err(Error("The account changed during renewal. Try again.".into()));
    }
    let tokens = response?;
    keep_renewed(state, account_id, renewal, address, stored, &tokens, (cache, grant)).await?;
    Ok(tokens.access_token)
}

// Account IDs can be reused after removal. Never return another account's credentials.
fn same_renewal(renewals: &Renewals, id: i64, renewal: &Renewal) -> bool {
    renewals.lock().unwrap().get(&id)
        .is_some_and(|now| std::sync::Arc::ptr_eq(now, renewal))
}

/// Keep the rotated refresh token and access token under the credentials lock.
async fn keep_renewed(
    state: &AppState,
    account_id: i64,
    renewal: &Renewal,
    address: &str,
    stored: &str,
    tokens: &oauth::Tokens,
    (cache, grant): (&TokenCache, Grant),
) -> Result<()> {
    if !same_renewal(&state.renewals, account_id, renewal) || !state.read(move |conn| db::account_exists(conn, account_id)).await? {
        return Err(Error("This account was removed.".into()));
    }
    // Calendar may be switched off, or the account replaced, while the provider answers.
    if let Grant::Calendar = grant {
        calendar_unchanged(state, account_id, address).await?;
    }
    // Microsoft replaces the refresh token each time it is used. Keep the new one.
    if let Some(next) = tokens.refresh_token.clone().filter(|next| next != stored) {
        save_password(address.to_string(), next).await?;
    }
    cache.lock().unwrap().insert(
        account_id,
        (
            tokens.access_token.clone(),
            crate::now() + tokens.expires_in,
        ),
    );
    Ok(())
}

/// Refuses unless the account still has `address` and Calendar on. Called under the
/// credentials lock.
async fn calendar_unchanged(state: &AppState, account_id: i64, address: &str) -> Result<()> {
    let (now, on) = state
        .read(move |conn| Ok((db::account_settings(conn, account_id)?.0, db::calendar_account(conn, account_id)?.is_some())))
        .await?;
    if now != address || !on {
        return Err(Error(CALENDAR_OFF.into()));
    }
    Ok(())
}

/// Retire the identity and evict any connection returned during deletion together.
/// Called under the credentials lock, before a new account can claim this ID.
pub(crate) async fn retire_account(state: &AppState, runtime: &crate::calendar::Runtime, id: i64) {
    let mut sessions = state.interactive.lock().await;
    forget_tokens(state, runtime, id);
    sessions.remove(&id);
}

/// The account's tokens kept in memory go: mail, Graph and calendar, with its renewal lock and the
/// calendar's event details shown last. Called on removal, under the credentials lock; its calendar
/// task is woken, to find the account gone.
pub(crate) fn forget_tokens(state: &AppState, runtime: &crate::calendar::Runtime, id: i64) {
    state.tokens.lock().unwrap().remove(&id);
    state.graph_tokens.lock().unwrap().remove(&id);
    state.renewals.lock().unwrap().remove(&id);
    crate::calendar::connect::forget_account(runtime, id);
    runtime.wake(Some(id));
}

/// A different connection or a browser reconnect may have replaced this token already.
fn discard_refused_token(cache: &TokenCache, account_id: i64, refused: &str) {
    let mut tokens = cache.lock().unwrap();
    if tokens.get(&account_id).is_some_and(|(current, _)| current == refused) {
        tokens.remove(&account_id);
    }
}

/// Removal retires the renewal lock, even when another account immediately reuses the ID.
pub(crate) fn account_guard(state: &AppState, id: i64) -> impl Fn() -> Result<()> {
    let owner = AccountOwner::new(&state.renewals, id);
    move || owner.check()
}

pub(crate) async fn connect_account(state: &AppState, account_id: i64) -> Result<Session> {
    use imap::LoginFailure;
    let check_account = account_guard(state, account_id);
    let mut reconnected = false;
    let mut renewed = false;
    loop {
        check_account()?;
        let (_, settings, secret) = account_secret(state, account_id).await.map_err(|error| {
            if renewed { Error(format!("Could not renew IMAP access. {}", error.0)) } else { error }
        })?;
        let imap = settings.imap.ok_or(Error("This account has no IMAP server.".into()))?;
        check_account()?;
        let result = imap::connect_once(&imap, &secret).await;
        check_account()?;
        // One transport retry and one renewal, in either order. Never retry a password.
        match (result, &secret) {
            (Ok(session), _) => return Ok(session),
            (Err(LoginFailure::TokenRefused), Secret::OAuthToken(token)) => {
                discard_refused_token(&state.tokens, account_id, token);
                if renewed {
                    return Err(LoginFailure::TokenRefused.into());
                }
                renewed = true;
            }
            (Err(LoginFailure::Interrupted | LoginFailure::LookupFailed(_)), Secret::OAuthToken(_))
                if !reconnected => reconnected = true,
            (Err(failure), _) => return Err(failure.into()),
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

mod interactive;
pub(crate) use interactive::{open_session, return_session, take_kept, take_session, AccountOwner};

#[cfg(test)]
mod tests {
    mod imap_recovery;

    fn renewal_of(state: &AppState, account_id: i64) -> Renewal {
        AccountOwner::new(&state.renewals, account_id).renewal
    }

    async fn renewal_during_reconnect(status: &'static str, reply: serde_json::Value) {
        let state = state_with(Provider::Microsoft);
        let (url, request) = endpoint(status, reply).await;
        let config = microsoft(url);
        // Hold the save lock so the old response cannot land before reconnect finishes.
        let saving = state.credentials.lock().await;
        let renewing = renew(&state, 1, "sam@example.com", &config, "old-refresh", &state.tokens, Grant::Mail);
        tokio::pin!(renewing);
        tokio::select! {
            result = &mut renewing => panic!("a renewal finished during reconnect: {}", result.is_ok()),
            sent = request => { sent.unwrap(); }
        }
        state.cache_browser_sign_in(1, renewed("browser", "new-refresh"));
        drop(saving);
        assert!(renewing.await.is_ok_and(|token| token == "browser"));
        assert!(token_in(&state.tokens).as_deref() == Some("browser"));
    }

    #[tokio::test]
    async fn imap_recovery_late_renewal_cannot_replace_the_browser_token() {
        let scope = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send";
        renewal_during_reconnect("200 OK", granted("late", "old-refresh", scope)).await;
    }

    #[tokio::test]
    async fn imap_recovery_late_revocation_cannot_undo_a_reconnect() {
        renewal_during_reconnect("400 Bad Request", serde_json::json!({"error":"invalid_grant"})).await;
    }

    use super::*;
    use crate::calendar::Runtime;
    use crate::server_search::tests::{mailbox, server};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn local_imap() -> (TcpListener, ImapSettings) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let settings = ImapSettings {
            host: "127.0.0.1".into(),
            port: listener.local_addr().unwrap().port(),
            security: Security::None,
            username: "sam@example.test".into(),
            trusted_certificate: None,
        };
        (listener, settings)
    }

    /// One connection. No answer simulates a dropped connection during the handshake.
    async fn answer_login(stream: tokio::net::TcpStream, answer: Option<&str>) {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut server = BufReader::new(stream);
        server.get_mut().write_all(b"* OK ready\r\n").await.unwrap();
        let mut line = String::new();
        server.read_line(&mut line).await.unwrap();
        let tag = line.split_whitespace().next().unwrap().to_string();
        if line.contains("AUTHENTICATE XOAUTH2") {
            server.get_mut().write_all(b"+ \r\n").await.unwrap();
            line.clear();
            server.read_line(&mut line).await.unwrap();
        }
        let Some(answer) = answer else { return };
        server.get_mut().write_all(format!("{tag} {answer}\r\n").as_bytes()).await.unwrap();
        if answer == "OK check inbox" {
            line.clear();
            server.read_line(&mut line).await.unwrap();
            assert!(line.contains(" EXAMINE \"INBOX\""));
            let tag = line.split_whitespace().next().unwrap();
            server.get_mut().write_all(format!("{tag} OK inbox opened\r\n").as_bytes()).await.unwrap();
        }
    }

    #[tokio::test]
    async fn imap_recovery_distinguishes_dropped_connections_from_bad_passwords() {
        for secret in [Secret::Password("example".into()), Secret::OAuthToken("example".into())] {
            let (listener, settings) = local_imap().await;
            tokio::spawn(async move { answer_login(listener.accept().await.unwrap().0, None).await });
            let error = imap::connect_with(&settings, &secret).await.err().unwrap();
            assert!(!error.0.contains("did not accept"));
        }
        let (listener, settings) = local_imap().await;
        tokio::spawn(async move { answer_login(listener.accept().await.unwrap().0, Some("NO [AUTHENTICATIONFAILED] Invalid credentials")).await });
        let error = imap::connect(&settings, "example").await.err().unwrap();
        assert!(error.0.contains("did not accept the sign-in"));
    }

    #[tokio::test]
    async fn imap_recovery_checks_the_inbox_after_a_transient_browser_login_failure() {
        let (listener, settings) = local_imap().await;
        let server = tokio::spawn(async move {
            answer_login(listener.accept().await.unwrap().0, Some("NO AUTHENTICATE failed.")).await;
            answer_login(listener.accept().await.unwrap().0, Some("OK check inbox")).await;
        });
        let session = crate::signin::open_mailbox(Provider::Microsoft, &settings, "example", &settings.username).await;
        assert!(session.is_ok());
        server.await.unwrap();
    }

    fn cached_mailbox(imap: ImapSettings) -> AppState {
        let settings = AccountSettings {
            imap: Some(imap), oauth: true, provider: Some(Provider::Microsoft), ..Default::default()
        };
        let conn = crate::store::open_in_memory().unwrap();
        db::insert_account(&conn, "sam@example.test", "Sam", settings.stored_kind(), &settings).unwrap();
        let state = AppState::new(conn);
        let expires = crate::now() + 3600;
        state.tokens.lock().unwrap().insert(1, ("old".into(), expires));
        state
    }

    #[tokio::test]
    async fn imap_recovery_uses_the_new_token_if_an_old_login_fails_after_reconnect() {
        let (listener, imap) = local_imap().await;
        let state = cached_mailbox(imap);
        let server = async {
            let first = listener.accept().await.unwrap().0;
            state.tokens.lock().unwrap().insert(1, ("new".into(), crate::now() + 3600));
            answer_login(first, Some("NO AUTHENTICATE failed.")).await;
            answer_login(listener.accept().await.unwrap().0, Some("OK authenticated")).await;
        };
        let client = async { assert!(connect_account(&state, 1).await.is_ok()) };
        tokio::join!(client, server);
        assert!(token_in(&state.tokens).as_deref() == Some("new"));
    }

    #[tokio::test]
    async fn imap_recovery_keeps_the_token_on_disconnect_and_drops_it_on_refusal() {
        let (listener, imap) = local_imap().await;
        let state = cached_mailbox(imap);
        let server = tokio::spawn(async move {
            answer_login(listener.accept().await.unwrap().0, None).await;
            answer_login(listener.accept().await.unwrap().0, Some("NO AUTHENTICATE failed.")).await;
        });
        let error = connect_account(&state, 1).await.err().unwrap();
        server.await.unwrap();
        assert!(error.0.contains("IMAP") && !error.0.contains("Sign in again"));
        assert!(token_in(&state.tokens).is_none());
    }

    #[tokio::test]
    async fn imap_recovery_a_revoked_mail_grant_only_requires_reconnection() {
        let state = state_with(Provider::Microsoft);
        let (url, _) = endpoint("400 Bad Request", serde_json::json!({"error":"invalid_grant"})).await;
        let error = renew(&state, 1, "sam@example.com", &microsoft(url), "example", &state.tokens, Grant::Mail)
            .await.unwrap_err();
        assert!(error.0.contains("Sign in again") && !error.0.contains("Remove the account"));
    }

    #[tokio::test]
    async fn a_kept_connection_that_still_answers_is_used_again() {
        let state = mailbox(1).await;
        let (session, heard) = server(1..=1).await;
        state.interactive.lock().await.insert(1, session);
        take_session(&state, 1).await.unwrap().select("INBOX").await.unwrap();
        assert!(heard.lock().unwrap().iter().any(|said| said.starts_with("SELECT")));
    }

    /// The account of this test has no server, so a new connection fails at once.
    #[tokio::test(start_paused = true)]
    async fn a_kept_connection_that_died_silently_is_replaced_within_seconds() {
        let state = mailbox(1).await;
        state.interactive.lock().await.insert(1, crate::server_search::tests::silent_server().await);
        let started = tokio::time::Instant::now();
        assert!(take_session(&state, 1).await.is_err(), "the dead connection was handed out");
        assert!(started.elapsed() <= std::time::Duration::from_secs(5), "{:?}", started.elapsed());
    }

    async fn add_account(state: &AppState, id: i64, address: &'static str) {
        state
            .write(move |conn| {
                conn.execute(
                    "INSERT INTO accounts (id, address, display_name, kind) VALUES (?1, ?2, '', 'imap')",
                    rusqlite::params![id, address],
                )?;
                Ok(())
            })
            .await
            .unwrap();
    }

    /// What account removal does to the account, under the same lock.
    async fn remove_account(state: &AppState, id: i64) {
        let _removing = state.credentials.lock().await;
        state.write(move |conn| crate::db::delete_account(conn, id)).await.unwrap();
        state.tokens.lock().unwrap().remove(&id);
        state.graph_tokens.lock().unwrap().remove(&id);
        state.renewals.lock().unwrap().remove(&id);
    }

    fn renewed(access: &str, refresh: &str) -> crate::oauth::Tokens {
        serde_json::from_value(serde_json::json!({
            "access_token": access,
            "refresh_token": refresh,
            "expires_in": 3600,
        }))
        .unwrap()
    }

    /// Account ids are reused: an account removed while its renewal was out, and another added in
    /// its place, must not receive the removed account's tokens.
    #[tokio::test]
    async fn a_renewal_does_not_reach_an_account_added_at_the_same_id_meanwhile() {
        for graph in [false, true] {
            for other_renewed in [false, true] {
                let state = AppState::new(crate::store::open_in_memory().unwrap());
                add_account(&state, 7, "first@example.com").await;
                let renewal = renewal_of(&state, 7);
                remove_account(&state, 7).await;
                add_account(&state, 7, "second@example.com").await;
                let cache = if graph { &state.graph_tokens } else { &state.tokens };
                if other_renewed {
                    let _ = renewal_of(&state, 7);
                    let until = crate::now() + 3600;
                    cache.lock().unwrap().insert(7, ("second-access".into(), until));
                }
                let kept = keep_renewed(
                    &state,
                    7,
                    &renewal,
                    "first@example.com",
                    "first-refresh",
                    &renewed("first-access", "first-rotated"),
                    cache,
                )
                .await;
                // This refusal comes before the keyring is written to.
                assert_eq!(kept.unwrap_err().0, "This account was removed.");
                let held = cache.lock().unwrap().get(&7).map(|(token, _)| token.clone());
                let expected = other_renewed.then(|| "second-access".to_string());
                assert_eq!(held, expected, "graph: {graph}, other renewed: {other_renewed}");
            }
        }
    }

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
        AppState::new(conn)
    }

    /// Keeps a mail or Graph renewal as `renew` does; the grant is the one whose cache it is.
    async fn keep_renewed(
        state: &AppState,
        account_id: i64,
        renewal: &Renewal,
        address: &str,
        stored: &str,
        tokens: &oauth::Tokens,
        cache: &TokenCache,
    ) -> Result<()> {
        let grant = if std::ptr::eq(cache, &state.graph_tokens) { Grant::Graph } else { Grant::Mail };
        super::keep_renewed(state, account_id, renewal, address, stored, tokens, (cache, grant)).await
    }

    /// Renews as `renewed_token` does once it holds the account's renewal lock.
    async fn renew(
        state: &AppState,
        account_id: i64,
        address: &str,
        config: &oauth::Config,
        stored: &str,
        cache: &TokenCache,
        grant: Grant,
    ) -> Result<String> {
        let renewal = renewal_of(state, account_id);
        let _renewing = renewal.lock().await;
        let generation = state.sign_in_generation(account_id);
        super::renew(state, (account_id, &renewal, generation), address, config, stored, cache, grant).await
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
    async fn graph_rejects_non_microsoft_accounts_before_using_cached_credentials() {
        let state = state_with(Provider::Google);
        state.graph_tokens.lock().unwrap().insert(1, ("fixture".into(), crate::now() + 3600));
        assert!(graph_secret(&state, 1).await.is_err());
        db::update_account(&state.conn(), 1, "", "imap", &Default::default()).unwrap();
        assert!(graph_secret(&state, 1).await.is_err());
    }

    #[tokio::test]
    async fn graph_renewal_waiting_for_credentials_cannot_read_the_replacement_token() {
        let state = state_with(Provider::Microsoft);
        let owner = AccountOwner::new(&state.renewals, 1);
        let removing = state.credentials.lock().await;
        let lookup = renewed_token(&state, &owner, "sam@example.com", Provider::Microsoft, &state.graph_tokens, Grant::Graph);
        tokio::pin!(lookup);
        tokio::select! {
            biased;
            _ = &mut lookup => panic!("credentials were still locked"),
            _ = tokio::task::yield_now() => {}
        }
        db::delete_account(&state.conn(), 1).unwrap();
        retire_account(&state, &Runtime::default(), 1).await;
        add_account(&state, 1, "other@example.test").await;
        state.graph_tokens.lock().unwrap().insert(1, ("fixture".into(), crate::now() + 3600));
        drop(removing);
        assert!(lookup.await.is_err());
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

    /// Removing an account drops every token of it kept in memory, the calendar's too, so that an
    /// account added later at the same id never receives them.
    #[test]
    fn removal_forgets_the_mail_graph_and_calendar_tokens() {
        let state = AppState::new(crate::store::open_in_memory().unwrap());
        let runtime = Runtime::default();
        for id in [1, 2] {
            let later = crate::now() + 3600;
            state.tokens.lock().unwrap().insert(id, ("mail-access".into(), later));
            state.graph_tokens.lock().unwrap().insert(id, ("graph-access".into(), later));
            runtime.tokens.lock().unwrap().insert(id, ("calendar-access".into(), later));
            state.renewals.lock().unwrap().insert(id, Default::default());
        }
        forget_tokens(&state, &runtime, 1);
        for (cache, name) in [(&state.tokens, "mail"), (&state.graph_tokens, "graph"), (&runtime.tokens, "calendar")] {
            let left: Vec<i64> = cache.lock().unwrap().keys().copied().collect();
            assert_eq!(left, [2], "{name}");
        }
        let renewals: Vec<i64> = state.renewals.lock().unwrap().keys().copied().collect();
        assert_eq!(renewals, [2]);
    }
}
