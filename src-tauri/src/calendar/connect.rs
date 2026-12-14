//! Switching Calendar on and off for an account. Google and Microsoft accounts give the
//! separate calendar consent in the browser; nothing is revoked when Calendar is switched off,
//! because mail uses the same grant.

use std::time::Duration;

use super::Runtime;
use crate::db;
use crate::error::{Error, Result};
use crate::model::{CalendarAccount, CalendarSource, Provider};
use crate::oauth;
use crate::sessions::{oauth_config, save_password, CALENDAR_NEEDS_CALDAV};
use crate::signin::Attempt;
use crate::state::AppState;

/// Opens an address in the system browser.
pub(crate) type Open = dyn Fn(String) -> Result<()> + Send + Sync;

fn cancelled() -> Error {
    Error("Sign-in was cancelled.".into())
}

/// Switch Calendar on for an account. Google and Microsoft run the calendar consent in the
/// browser, owned by the sign-in slot `oauth_cancel_sign_in` cancels, and save it only once
/// the provider confirmed the account's own login and the grant.
///
/// A password (IMAP or POP3) account gets an error and the browser never opens: its calendar
/// is reached over CalDAV at `server`, which S14 adds by replacing that branch.
pub(crate) async fn connect(
    state: &AppState,
    runtime: &Runtime,
    account_id: i64,
    _server: Option<String>,
    request_id: String,
    open: &Open,
) -> Result<CalendarAccount> {
    // Account ids can be reused: a token left from an earlier account never serves this one.
    runtime.tokens.lock().unwrap().remove(&account_id);
    let (address, settings) = db::account_settings(&state.conn(), account_id)?;
    let Some(provider) = settings.provider() else {
        return Err(Error(CALENDAR_NEEDS_CALDAV.into()));
    };
    let config = oauth::calendar_config(&oauth_config(state, provider)?);
    let user = settings.imap.map(|imap| imap.username).unwrap_or_default();
    let logins: Vec<&str> = [address.as_str(), user.as_str()]
        .into_iter()
        .filter(|login| !login.is_empty())
        .collect();
    let mut attempt = state.sign_ins.begin(request_id)?;
    let consent = consent_in_browser(&config, &logins, &address, open);
    let tokens = tokio::select! {
        biased;
        _ = attempt.cancelled() => return Err(cancelled()),
        result = consent => result?,
    };
    // The same order as a token renewal: the account's renewal lock, then the credentials lock.
    let renewal = state.renewals.lock().unwrap().entry(account_id).or_default().clone();
    let _renewing = tokio::select! {
        biased;
        _ = attempt.cancelled() => return Err(cancelled()),
        guard = renewal.lock() => guard,
    };
    let _saving = tokio::select! {
        biased;
        _ = attempt.cancelled() => return Err(cancelled()),
        guard = state.credentials.lock() => guard,
    };
    save_consent(state, runtime, &attempt, account_id, &address, provider, tokens).await
}

/// The browser half: open the consent page, wait for the code and trade it, refused unless the
/// identity is one of `logins` and the calendar was granted. Nothing is saved here.
async fn consent_in_browser(
    config: &oauth::Config,
    logins: &[&str],
    hint: &str,
    open: &Open,
) -> Result<oauth::Tokens> {
    let loopback = oauth::Loopback::bind(config).await?;
    let redirect = loopback.redirect_uri.clone();
    let verifier = oauth::random_token()?;
    let csrf = oauth::random_token()?;
    let nonce = oauth::random_token()?;
    let url = oauth::authorize_url(
        config,
        &redirect,
        &oauth::challenge_for(&verifier),
        &csrf,
        &nonce,
        hint,
    )?;
    open(url)?;
    let code = oauth::wait_for_code(loopback, &csrf, Duration::from_secs(300)).await?;
    oauth::exchange_calendar_code(config, &code, &verifier, &redirect, &nonce, logins).await
}

/// The save half, called under the renewal and credentials locks. Google: the new refresh token,
/// which covers mail and the calendar, replaces the stored one, and its access token is cached
/// for the calendar. Microsoft: nothing from the consent is kept (R-20); the calendar token
/// always comes from the refresh token the mail sign-in stored, which belongs to the mailbox.
pub(crate) async fn save_consent(
    state: &AppState,
    runtime: &Runtime,
    attempt: &Attempt<'_>,
    account_id: i64,
    address: &str,
    provider: Provider,
    tokens: oauth::Tokens,
) -> Result<CalendarAccount> {
    attempt.start_saving()?;
    // The account may have been removed during the browser wait, and its id given to another
    // account: nothing comes back unless it is still the account the consent began for.
    if !same_account(state, account_id, address, provider)? {
        return Err(Error("This account was removed. Nothing was changed.".into()));
    }
    let source = match provider {
        Provider::Google => {
            let refresh = tokens.refresh_token.ok_or(Error(
                "Google did not return a saved sign-in for the calendar. Nothing was changed."
                    .into(),
            ))?;
            save_password(address.to_string(), refresh).await?;
            let expires = crate::now() + tokens.expires_in;
            runtime
                .tokens
                .lock()
                .unwrap()
                .insert(account_id, (tokens.access_token, expires));
            CalendarSource::Google
        }
        Provider::Microsoft => CalendarSource::Microsoft,
    };
    db::enable_calendar(&state.conn(), account_id, source, None)?;
    db::calendar_account(&state.conn(), account_id)?
        .ok_or(Error("This account was removed.".into()))
}

/// Whether `account_id` still has the address and provider captured when connect began.
fn same_account(state: &AppState, account_id: i64, address: &str, provider: Provider) -> Result<bool> {
    let conn = state.conn();
    if !db::account_exists(&conn, account_id)? {
        return Ok(false);
    }
    let (now, settings) = db::account_settings(&conn, account_id)?;
    Ok(now == address && settings.provider() == Some(provider))
}

/// Switch Calendar off: the account's calendars and events go, and its calendar token.
/// Nothing is revoked: mail uses the same grant.
pub(crate) fn disconnect(state: &AppState, runtime: &Runtime, account_id: i64) -> Result<()> {
    runtime.tokens.lock().unwrap().remove(&account_id);
    db::disable_calendar(&mut state.conn(), account_id)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::model::{AccountSettings, Provider};

    fn state(conn: rusqlite::Connection) -> AppState {
        AppState {
            db: Arc::new(Mutex::new(conn)),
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

    fn with_account(address: &str, provider: Option<Provider>) -> AppState {
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings {
            oauth: provider.is_some(),
            provider,
            ..Default::default()
        };
        let id = db::insert_account(&conn, address, "Made Up", settings.stored_kind(), &settings).unwrap();
        assert_eq!(id, 1);
        state(conn)
    }

    fn never_open() -> Box<Open> {
        Box::new(|_| panic!("the browser must not open"))
    }

    fn tokens() -> oauth::Tokens {
        serde_json::from_value(serde_json::json!({
            "access_token": "made-up-calendar-access", "refresh_token": "made-up-calendar-refresh",
            "expires_in": 3599, "token_type": "Bearer"
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn a_password_account_never_opens_the_browser() {
        let state = with_account("sam@calendar.invalid", None);
        let runtime = Runtime::default();
        let open = never_open();
        let result = connect(&state, &runtime, 1, None, "req-1".into(), &*open).await;
        assert_eq!(
            result.unwrap_err().0,
            "Calendar for this account needs its CalDAV server, which this build cannot reach yet."
        );
        assert!(state.sign_ins.begin("req-2".into()).is_ok(), "no sign-in slot was taken");
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_consent_for_a_removed_account_saves_nothing() {
        let state = with_account("sam@example.com", Some(Provider::Google));
        let runtime = Runtime::default();
        db::delete_account(&state.conn(), 1).unwrap();
        let attempt = state.sign_ins.begin("req-1".into()).unwrap();
        // Google: had it gone on, the keyring would have been written. It must stop first.
        let result = save_consent(&state, &runtime, &attempt, 1, "sam@example.com", Provider::Google, tokens()).await;
        assert_eq!(result.unwrap_err().0, "This account was removed. Nothing was changed.");
        assert!(runtime.tokens.lock().unwrap().is_empty());
        assert!(state.tokens.lock().unwrap().is_empty());
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty());
    }

    /// The account the consent began for was removed and another took its id. Microsoft, so a
    /// regression shows as a calendar row or a cached token, never as a keyring write.
    async fn consent_for_a_reused_id(address: &str, provider: Option<Provider>) {
        let state = with_account("alice@example.com", Some(Provider::Microsoft));
        let runtime = Runtime::default();
        db::delete_account(&state.conn(), 1).unwrap();
        let settings = AccountSettings { oauth: provider.is_some(), provider, ..Default::default() };
        let id = db::insert_account(&state.conn(), address, "Made Up", settings.stored_kind(), &settings).unwrap();
        assert_eq!(id, 1, "the id was reused");
        let attempt = state.sign_ins.begin("req-1".into()).unwrap();
        let result = save_consent(&state, &runtime, &attempt, 1, "alice@example.com", Provider::Microsoft, tokens()).await;
        assert_eq!(result.unwrap_err().0, "This account was removed. Nothing was changed.");
        assert!(runtime.tokens.lock().unwrap().is_empty());
        assert!(state.tokens.lock().unwrap().is_empty());
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_consent_never_lands_on_an_account_that_reused_the_id() {
        consent_for_a_reused_id("bob@calendar.invalid", None).await;
        consent_for_a_reused_id("bob@example.com", Some(Provider::Microsoft)).await;
        consent_for_a_reused_id("alice@example.com", Some(Provider::Google)).await;
    }

    #[tokio::test]
    async fn a_password_account_error_is_worded_one_way() {
        let state = with_account("sam@calendar.invalid", None);
        let runtime = Runtime::default();
        let open = never_open();
        let connecting = connect(&state, &runtime, 1, None, "req-1".into(), &*open).await;
        let renewing = crate::sessions::calendar_secret(&state, &runtime, 1).await;
        assert_eq!(connecting.unwrap_err().0, renewing.unwrap_err().0);
    }

    #[tokio::test]
    async fn a_cancelled_consent_saves_nothing() {
        let state = with_account("pat@example.com", Some(Provider::Microsoft));
        let runtime = Runtime::default();
        let attempt = state.sign_ins.begin("req-1".into()).unwrap();
        state.sign_ins.cancel("req-1").unwrap();
        let result = save_consent(&state, &runtime, &attempt, 1, "pat@example.com", Provider::Microsoft, tokens()).await;
        assert_eq!(result.unwrap_err().0, "Sign-in was cancelled.");
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty());
    }

    #[tokio::test]
    async fn connecting_forgets_a_stale_calendar_token() {
        // Connect stops early (no client ID, or the browser does not open), after forgetting it.
        let state = with_account("sam@example.com", Some(Provider::Google));
        let runtime = Runtime::default();
        runtime.tokens.lock().unwrap().insert(1, ("stale-calendar".into(), crate::now() + 3600));
        state.tokens.lock().unwrap().insert(1, ("mail".into(), crate::now() + 3600));
        let open: Box<Open> = Box::new(|_| Err(Error("No browser in this test.".into())));
        assert!(connect(&state, &runtime, 1, None, "req-1".into(), &*open).await.is_err());
        assert!(runtime.tokens.lock().unwrap().is_empty());
        assert_eq!(state.tokens.lock().unwrap().get(&1).unwrap().0, "mail", "the mail token stays");
    }
}
