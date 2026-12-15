//! Switching Calendar on and off for an account. Google and Microsoft accounts give the
//! separate calendar consent in the browser; nothing is revoked when Calendar is switched off,
//! because mail uses the same grant. Password accounts reach their calendar over CalDAV.

use std::time::Duration;

use super::{caldav, Runtime};
use crate::db;
use crate::error::{Error, Result};
use crate::model::{AccountSettings, CalendarAccount, CalendarSource, Provider, ServerSettings};
use crate::oauth;
use crate::sessions::{load_password, oauth_config, save_password, CALENDAR_NEEDS_CALDAV};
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
/// A password (IMAP or POP3) account never opens the browser: its calendar is found over CalDAV,
/// at `server` when the user typed one, with the mail sign-in and its password.
pub(crate) async fn connect(
    state: &AppState,
    runtime: &Runtime,
    account_id: i64,
    server: Option<String>,
    request_id: String,
    open: &Open,
) -> Result<CalendarAccount> {
    // Account ids can be reused: a token left from an earlier account never serves this one.
    runtime.tokens.lock().unwrap().remove(&account_id);
    let (address, settings) = state.read(move |conn| db::account_settings(conn, account_id)).await?;
    let Some(provider) = settings.provider() else {
        let mail = mail_server(&settings)?;
        let password = load_password(address.clone()).await?;
        return connect_caldav(state, account_id, &address, mail, server.as_deref(), password).await;
    };
    let config = oauth::calendar_config(&oauth_config(state, provider).await?);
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

/// The mail server whose sign-in the calendar server gets. An account without one has nothing
/// to offer it.
pub(crate) fn mail_server(settings: &AccountSettings) -> Result<&ServerSettings> {
    settings.imap.as_ref().or(settings.pop3.as_ref()).ok_or(Error(CALENDAR_NEEDS_CALDAV.into()))
}

/// Finds the CalDAV calendar home (`caldav::discover`) and lists the calendars as proof that the
/// sign-in works there, then switches Calendar on with that home as the account's `server`.
pub(crate) async fn connect_caldav(
    state: &AppState,
    account_id: i64,
    address: &str,
    mail: &ServerSettings,
    typed: Option<&str>,
    password: String,
) -> Result<CalendarAccount> {
    let login = caldav_login(address, mail, password);
    let dav = caldav::discover(address, typed, login, Some(mail)).await?;
    dav.calendars().await?;
    let _saving = state.credentials.lock().await;
    let (address, home) = (address.to_string(), dav.home().to_string());
    state
        .write(move |conn| {
            if !same_account(conn, account_id, &address, None)? {
                return Err(Error("This account was removed. Nothing was changed.".into()));
            }
            db::enable_calendar(conn, account_id, CalendarSource::Caldav, Some(home.as_str()))?;
            switched_on(conn, account_id)
        })
        .await
}

/// The calendar server's sign-in: the mail username, or the address when there is none.
pub(crate) fn caldav_login(address: &str, mail: &ServerSettings, password: String) -> caldav::Login {
    let user = Some(mail.username.trim()).filter(|u| !u.is_empty()).unwrap_or(address);
    caldav::Login { user: user.to_string(), password }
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
    let then = address.to_string();
    if !state.read(move |conn| same_account(conn, account_id, &then, Some(provider))).await? {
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
    state
        .write(move |conn| {
            db::enable_calendar(conn, account_id, source, None)?;
            switched_on(conn, account_id)
        })
        .await
}

/// The account's Calendar connection, just switched on.
fn switched_on(conn: &rusqlite::Connection, account_id: i64) -> Result<CalendarAccount> {
    db::calendar_account(conn, account_id)?.ok_or(Error("This account was removed.".into()))
}

/// Whether `account_id` still has the address and provider (none for a password account)
/// captured when connect began.
fn same_account(conn: &rusqlite::Connection, account_id: i64, address: &str, provider: Option<Provider>) -> Result<bool> {
    if !db::account_exists(conn, account_id)? {
        return Ok(false);
    }
    let (now, settings) = db::account_settings(conn, account_id)?;
    Ok(now == address && settings.provider() == provider)
}

/// Switch Calendar off: the account's calendars and events go, and its calendar token.
/// Nothing is revoked: mail uses the same grant. Under the credentials lock, so a calendar token
/// renewal saving meanwhile caches its token before it goes, or finds Calendar off.
pub(crate) async fn switch_off(state: &AppState, runtime: &Runtime, account_id: i64) -> Result<()> {
    let _saving = state.credentials.lock().await;
    forget_account(runtime, account_id);
    state.write(move |conn| db::disable_calendar(conn, account_id)).await?;
    // Its task finds Calendar off and ends.
    runtime.wake(Some(account_id));
    Ok(())
}

/// `switch_off` on the calling thread, for tests that switch Calendar off between two steps.
#[cfg(test)]
pub(crate) fn disconnect(state: &AppState, runtime: &Runtime, account_id: i64) -> Result<()> {
    forget_account(runtime, account_id);
    db::disable_calendar(&mut state.conn(), account_id)?;
    runtime.wake(Some(account_id));
    Ok(())
}

/// What the app keeps in memory for the account's calendar: its token and the event details
/// shown last.
pub(crate) fn forget_account(runtime: &Runtime, account_id: i64) {
    runtime.tokens.lock().unwrap().remove(&account_id);
    super::write::forget(runtime, account_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccountSettings, Provider};

    fn state(conn: rusqlite::Connection) -> AppState {
        AppState::new(conn)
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
            "Calendar needs this account's incoming mail server. Add it in Settings first."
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
    async fn switching_off_waits_for_a_renewal_that_is_saving() {
        let state = with_account("sam@example.com", Some(Provider::Google));
        let runtime = Runtime::default();
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, None).unwrap();
        // A calendar token renewal holds the credentials lock while it checks and caches.
        let saving = state.credentials.lock().await;
        let off = switch_off(&state, &runtime, 1);
        tokio::pin!(off);
        assert!(tokio::time::timeout(Duration::from_millis(100), &mut off).await.is_err(), "it waits");
        assert_eq!(db::calendar_accounts(&state.conn()).unwrap().len(), 1, "Calendar is still on");
        // The renewal saw Calendar on and cached its token.
        runtime.tokens.lock().unwrap().insert(1, ("made-up-calendar-access".into(), i64::MAX));
        drop(saving);
        off.await.unwrap();
        assert!(runtime.tokens.lock().unwrap().is_empty(), "no token outlives the switch");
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
    fn password_account(address: &str) -> (AppState, ServerSettings) {
        let conn = crate::store::open_in_memory().unwrap();
        let imap = ServerSettings {
            host: "imap.example.test".into(),
            port: 993,
            security: crate::model::Security::Tls,
            username: "sam.login".into(),
            trusted_certificate: None,
        };
        let settings = AccountSettings { imap: Some(imap.clone()), ..Default::default() };
        let id = db::insert_account(&conn, address, "Made Up", settings.stored_kind(), &settings).unwrap();
        assert_eq!(id, 1);
        (state(conn), imap)
    }

    const PRINCIPAL: &str = include_str!("../../tests/fixtures/calendar/caldav/principal.xml");
    const HOME_SET: &str = include_str!("../../tests/fixtures/calendar/caldav/home_set.xml");
    const CALENDARS: &str = include_str!("../../tests/fixtures/calendar/caldav/calendars.xml");

    fn caldav_replies() -> Vec<crate::calendar::remote::stand_in::Reply> {
        use crate::calendar::remote::stand_in::{status, Reply};
        let options = Reply { status: "200 OK", headers: "DAV: 1, calendar-access\r\n".into(), body: String::new() };
        vec![status("207 Multi-Status", PRINCIPAL), status("207 Multi-Status", HOME_SET), status("207 Multi-Status", CALENDARS), options]
    }

    #[tokio::test]
    async fn a_password_account_connects_to_its_caldav_server() {
        let (state, imap) = password_account("sam@example.test");
        let (base, server) = crate::calendar::remote::stand_in::serve(caldav_replies()).await;
        let typed = format!("{base}/dav/");
        let account = connect_caldav(&state, 1, "sam@example.test", &imap, Some(&typed), "made-up-pass".into()).await.unwrap();
        assert_eq!(account.source, CalendarSource::Caldav);
        let home = format!("{base}/dav/calendars/sam/");
        assert_eq!(account.server.as_deref(), Some(home.as_str()));
        assert_eq!(db::calendar_accounts(&state.conn()).unwrap().len(), 1);
        // The mail sign-in's username goes with the password, to the typed server only.
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 4, "the calendars were listed as proof");
        use base64::Engine;
        let basic = base64::engine::general_purpose::STANDARD.encode("sam.login:made-up-pass");
        assert!(requests.iter().all(|r| r.contains(&format!("Basic {basic}"))));
    }

    #[tokio::test]
    async fn a_refused_caldav_sign_in_switches_nothing_on() {
        let (state, imap) = password_account("sam@example.test");
        let refused = vec![crate::calendar::remote::stand_in::status("401 Unauthorized", "")];
        let (base, _server) = crate::calendar::remote::stand_in::serve(refused).await;
        let typed = format!("{base}/dav/");
        let error = connect_caldav(&state, 1, "sam@example.test", &imap, Some(&typed), "made-up-pass".into()).await.unwrap_err();
        assert_eq!(error.0, "127.0.0.1 did not accept this account's password.");
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_caldav_connect_for_a_removed_account_saves_nothing() {
        let (state, imap) = password_account("sam@example.test");
        db::delete_account(&state.conn(), 1).unwrap();
        let (base, _server) = crate::calendar::remote::stand_in::serve(caldav_replies()).await;
        let typed = format!("{base}/dav/");
        let error = connect_caldav(&state, 1, "sam@example.test", &imap, Some(&typed), "made-up-pass".into()).await.unwrap_err();
        assert_eq!(error.0, "This account was removed. Nothing was changed.");
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty());
    }
}
