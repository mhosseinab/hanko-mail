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
    let (address, settings) = state.read(move |conn| db::account_settings(conn, account_id)).await?;
    let Some(provider) = settings.provider() else {
        let stored = load_password(address.clone()).await?;
        return Ok((address, settings, Secret::Password(stored)));
    };
    let token = renewed_token(state, account_id, &address, provider, false).await?;
    Ok((address, settings, Secret::OAuthToken(token)))
}

/// A Microsoft Graph token for an Outlook account's categories.
pub(crate) async fn graph_secret(state: &AppState, account_id: i64) -> Result<String> {
    let (address, _) = state.read(move |conn| db::account_settings(conn, account_id)).await?;
    renewed_token(state, account_id, &address, Provider::Microsoft, true).await
}

type TokenCache = std::sync::Mutex<std::collections::HashMap<i64, (String, i64)>>;

fn cached(cache: &TokenCache, account_id: i64) -> Option<String> {
    let (token, expires) = cache.lock().unwrap().get(&account_id).cloned()?;
    (expires > crate::now() + 60).then_some(token)
}

type Renewal = std::sync::Arc<tokio::sync::Mutex<()>>;

/// The lock that one renewal of the account holds at a time.
fn renewal_of(state: &AppState, account_id: i64) -> Renewal {
    state
        .renewals
        .lock()
        .unwrap()
        .entry(account_id)
        .or_default()
        .clone()
}

/// An access token from the cache, or renewed with the refresh token in the keyring.
/// Graph tokens, for Outlook's categories, are kept apart from the mail ones.
async fn renewed_token(
    state: &AppState,
    account_id: i64,
    address: &str,
    provider: Provider,
    graph: bool,
) -> Result<String> {
    let cache = if graph {
        &state.graph_tokens
    } else {
        &state.tokens
    };
    if let Some(token) = cached(cache, account_id) {
        return Ok(token);
    }
    // Only one caller per account can use and replace its refresh token at a time. Recheck
    // the cache after waiting: the caller before may have renewed it already.
    let renewal = renewal_of(state, account_id);
    let _renewing = renewal.lock().await;
    if let Some(token) = cached(cache, account_id) {
        return Ok(token);
    }
    let stored = load_password(address.to_string()).await?;
    // For these accounts the keyring holds the refresh token.
    let config = oauth_config(state, provider).await?;
    let tokens = if graph {
        oauth::graph_token(&config, &stored).await?
    } else {
        oauth::refresh(&config, &stored).await?
    };
    keep_renewed(state, account_id, &renewal, address, &stored, &tokens, cache).await?;
    Ok(tokens.access_token)
}

/// Keep what a renewal brought: the rotated refresh token in the keyring, the access token in
/// the cache.
async fn keep_renewed(
    state: &AppState,
    account_id: i64,
    renewal: &Renewal,
    address: &str,
    stored: &str,
    tokens: &oauth::Tokens,
    cache: &TokenCache,
) -> Result<()> {
    // The account may have been removed while the provider was answering. Its token
    // must not come back into the keyring then: removal waits for this lock too.
    let _saving = state.credentials.lock().await;
    // Removal also drops the account's renewal lock, and ids are reused: when the lock this
    // renewal holds is no longer the account's, another account may have its id now.
    let same = state
        .renewals
        .lock()
        .unwrap()
        .get(&account_id)
        .is_some_and(|now| std::sync::Arc::ptr_eq(now, renewal));
    if !same || !state.read(move |conn| db::account_exists(conn, account_id)).await? {
        return Err(Error("This account was removed.".into()));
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

pub(crate) async fn connect_account(state: &AppState, account_id: i64) -> Result<Session> {
    let (_, settings, secret) = account_secret(state, account_id).await?;
    let imap = settings
        .imap
        .ok_or(Error("This account has no IMAP server.".into()))?;
    imap::connect_with(&imap, &secret).await
}

/// How long a kept connection may take to show that it still works.
const STILL_THERE: std::time::Duration = std::time::Duration::from_secs(3);

/// Borrow the account's interactive connection, opening one if needed. One that the server or a
/// router on the way gave up while it was idle is replaced: waiting for it would take minutes.
pub(crate) async fn take_session(state: &AppState, account_id: i64) -> Result<Session> {
    let kept = state.interactive.lock().await.remove(&account_id);
    if let Some(mut session) = kept {
        if matches!(tokio::time::timeout(STILL_THERE, session.noop()).await, Ok(Ok(_))) {
            return Ok(session);
        }
    }
    connect_account(state, account_id).await
}

pub(crate) async fn return_session(state: &AppState, account_id: i64, session: Session) {
    state.interactive.lock().await.insert(account_id, session);
}

#[cfg(test)]
mod tests {
    use super::{built_in, keep_renewed, renewal_of, take_session};
    use crate::state::AppState;
    use crate::server_search::tests::{mailbox, server};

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
}
