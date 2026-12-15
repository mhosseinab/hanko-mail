//! One refresh of an account's calendars: list them, replace each calendar's window of
//! instances unless its marker says nothing changed, prune what ended before the window, and
//! store the account's status. No `tauri` here: `task.rs` runs it and sends the events.

use futures::future::BoxFuture;

use super::remote::{self, is_reconnect, Fetched, Window};
use super::{caldav, connect, google, graph_calendar, Listed, Runtime, Source};
use crate::db::{self, CalendarRow};
use crate::error::{Error, Result};
use crate::model::{CalendarAccount, CalendarSource};
use crate::state::AppState;

/// What a round reads with: the provider, its base address and an access token (empty for
/// CalDAV, whose server carries its own sign-in).
pub(crate) struct Reach {
    pub source: Source,
    pub base: String,
    pub token: String,
}

/// How a round gets its `Reach`. The app passes `live`; the tests a stand-in.
pub(crate) type Access = for<'a> fn(&'a AppState, &'a Runtime, &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>>;

/// What a refresh found.
pub(crate) enum Refreshed {
    /// Calendar is off for the account, or the account is gone: its task ends.
    Gone,
    /// The round ran, and `status` is what is stored now.
    Done { changed: bool, failed: bool, status: CalendarAccount },
}

/// The provider's own address and the calendar's token, or the CalDAV server with the account's
/// password from the keyring.
pub(crate) fn live<'a>(state: &'a AppState, runtime: &'a Runtime, account: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
    Box::pin(async move {
        let (source, base) = match account.source {
            CalendarSource::Google => (Source::Google, google::API),
            CalendarSource::Microsoft => (Source::Microsoft, graph_calendar::ME),
            CalendarSource::Caldav => {
                let dav = Source::CalDav(dav(state, account).await?);
                return Ok(Reach { source: dav, base: String::new(), token: String::new() });
            }
        };
        let token = crate::sessions::calendar_secret(state, runtime, account.account_id).await?;
        Ok(Reach { source, base: base.to_string(), token })
    })
}

/// The account's calendar home, reached with its mail sign-in, as when Calendar was switched on.
async fn dav(state: &AppState, account: &CalendarAccount) -> Result<caldav::Dav> {
    let account_id = account.account_id;
    let (address, settings) = state.read(move |conn| db::account_settings(conn, account_id)).await?;
    let mail = connect::mail_server(&settings)?;
    let home = account.server.as_deref().ok_or(Error("The calendar server's address is not valid.".into()))?;
    let password = crate::sessions::load_password(address.clone()).await?;
    caldav::Dav::at(home, &address, connect::caldav_login(&address, mail, password), Some(mail))
}

/// Refresh the account's calendars at `now` and store how it went: the time when it worked,
/// otherwise the error, and whether only reconnecting helps.
/// A round that finds Calendar off, or connected again, ends as `Gone` without writing.
pub(crate) async fn refresh(state: &AppState, runtime: &Runtime, account_id: i64, access: Access, now: i64) -> Result<Refreshed> {
    let Some(owner) = state.read(move |conn| Owner::now(conn, account_id)).await? else {
        return Ok(Refreshed::Gone);
    };
    let window = Window::around(now);
    let mut changed = false;
    let result = renewed_once(state, runtime, &owner, access, &window, &mut changed).await;
    let failed = result.is_err();
    state
        .write(move |conn| {
            if !owner.holds(conn)? {
                return Ok(Refreshed::Gone);
            }
            match result {
                Ok(notice) => db::set_calendar_sync(conn, account_id, Some(now), notice.as_deref(), false)?,
                Err(e) => db::set_calendar_sync(conn, account_id, None, Some(&e.0), needs_reconnect(&e))?,
            }
            Ok(match db::calendar_account(conn, account_id)? {
                Some(status) => Refreshed::Done { changed, failed, status },
                None => Refreshed::Gone,
            })
        })
        .await
}

/// The account a round began for: its Calendar connection and its address. Account and
/// calendar ids are reused once removed, so every write checks this again, under the same
/// database lock as the write. Writes from the event dialog (`write.rs`) check it the same way.
#[derive(Clone)]
pub(crate) struct Owner {
    pub account: CalendarAccount,
    address: String,
}

impl Owner {
    /// The account's Calendar connection and address now; none while Calendar is off for it.
    pub(crate) fn now(conn: &rusqlite::Connection, account_id: i64) -> Result<Option<Owner>> {
        let Some(account) = db::calendar_account(conn, account_id)? else { return Ok(None) };
        Ok(Some(Owner { address: db::account_settings(conn, account_id)?.0, account }))
    }

    /// Whether the account is still the one the round or write began for.
    pub(crate) fn holds(&self, conn: &rusqlite::Connection) -> Result<bool> {
        let id = self.account.account_id;
        let Some(now) = db::calendar_account(conn, id)? else { return Ok(false) };
        if now.source != self.account.source || now.server != self.account.server {
            return Ok(false);
        }
        Ok(db::account_settings(conn, id)?.0 == self.address)
    }
}

/// What a round says when its account changed under it; `refresh` then ends it as `Gone`.
fn changed_meanwhile() -> Error {
    Error("Calendar was switched off for this account. Nothing was changed.".into())
}

/// A lost grant, from the provider or from renewing the token.
fn needs_reconnect(error: &Error) -> bool {
    is_reconnect(error) || error.0 == crate::oauth::CALENDAR_NOT_GRANTED
}

/// A round; when Google or Microsoft refuse the token, the cached one is dropped (only the
/// calendar's, never the mail one), renewed, and the round tried once more.
async fn renewed_once(
    state: &AppState,
    runtime: &Runtime,
    owner: &Owner,
    access: Access,
    window: &Window,
    changed: &mut bool,
) -> Result<Option<String>> {
    let reach = access(state, runtime, &owner.account).await?;
    let oauth = !matches!(reach.source, Source::CalDav(_));
    match round(state, owner, &reach, window, changed).await {
        Err(e) if oauth && is_reconnect(&e) => {
            runtime.tokens.lock().unwrap().remove(&owner.account.account_id);
            let reach = access(state, runtime, &owner.account).await?;
            round(state, owner, &reach, window, changed).await
        }
        other => other,
    }
}

/// The stored marker: the provider's, behind the window's end, so a window that grows is read
/// again even when its start and the provider's marker are the same.
fn stored_marker(window: &Window, provider: &str) -> String {
    format!("{}|{provider}", window.to)
}

fn provider_marker<'a>(window: &Window, stored: &'a str) -> Option<&'a str> {
    stored.strip_prefix(&format!("{}|", window.to))
}

/// Lists the calendars and reads each one, hidden ones too. A calendar that fails leaves its
/// instances and marker as they were, and the others are still read; the first failure is the
/// round's error. A lost grant stops the round at once. Returns the notices of what was left out.
async fn round(
    state: &AppState,
    owner: &Owner,
    reach: &Reach,
    window: &Window,
    changed: &mut bool,
) -> Result<Option<String>> {
    let client = remote::http()?;
    let listed = reach.source.calendars(&client, &reach.base, &reach.token).await?;
    let stored = store_calendars(state, owner, &listed, changed).await?;
    let (mut notices, mut failure) = (Vec::<String>::new(), None);
    for (calendar, (id, marker)) in listed.iter().zip(stored) {
        let marker = marker.as_deref().and_then(|m| provider_marker(window, m));
        match reach.source.instances(&client, (&reach.base, &reach.token), calendar, window, marker).await {
            Ok((Fetched::Unchanged, _)) => {}
            Ok((Fetched::Rows { rows, marker }, notice)) => {
                // A calendar with something left out is read in full each time, so its notice stays.
                let keep = marker.filter(|_| notice.is_none()).map(|m| stored_marker(window, &m));
                if !store_window(state, owner, (id, &calendar.row.remote_id), window, rows, keep).await? {
                    continue;
                }
                notices.extend(notice.filter(|n| !notices.contains(n)));
                *changed = true;
            }
            Err(e) if is_reconnect(&e) => return Err(e),
            Err(e) => failure = failure.or(Some(e)),
        }
    }
    let (held, from) = (owner.clone(), window.from);
    let pruned = state
        .write(move |conn| {
            if !held.holds(conn)? {
                return Err(changed_meanwhile());
            }
            db::prune_before(conn, held.account.account_id, from)
        })
        .await?;
    if pruned > 0 {
        *changed = true;
    }
    match failure {
        Some(e) => Err(e),
        None => Ok((!notices.is_empty()).then(|| notices.join(" "))),
    }
}

/// Stores a calendar's window of instances and its marker, while the account is still the one
/// the round began for. False when the calendar was removed meanwhile, and its id perhaps given
/// to another calendar: it is left alone then.
async fn store_window(
    state: &AppState,
    owner: &Owner,
    (id, remote_id): (i64, &str),
    window: &Window,
    rows: Vec<db::EventRow>,
    marker: Option<String>,
) -> Result<bool> {
    let (held, remote_id, window) = (owner.clone(), remote_id.to_string(), *window);
    state
        .write(move |conn| {
            if !held.holds(conn)? {
                return Err(changed_meanwhile());
            }
            if !db::calendar_of(conn, id, held.account.account_id, &remote_id)? {
                return Ok(false);
            }
            db::replace_window(conn, id, window.from, window.to, &rows)?;
            db::set_change_marker(conn, id, marker.as_deref())?;
            Ok(true)
        })
        .await
}

/// Stores the listed calendars, removing those gone, and returns each one's id and marker, in
/// the listing's order. Refused when Calendar was switched off or changed during the round.
async fn store_calendars(
    state: &AppState,
    owner: &Owner,
    listed: &[Listed],
    changed: &mut bool,
) -> Result<Vec<(i64, Option<String>)>> {
    let held = owner.clone();
    let rows: Vec<CalendarRow> = listed.iter().map(|l| l.row.clone()).collect();
    let (stored, differs) = state
        .write(move |conn| {
            let id = held.account.account_id;
            if !held.holds(conn)? {
                return Err(changed_meanwhile());
            }
            let mine = |conn: &rusqlite::Connection| -> Result<Vec<_>> {
                Ok(db::calendars(conn)?.into_iter().filter(|c| c.account_id == id).collect())
            };
            let before = mine(conn)?;
            let ids = db::upsert_calendars(conn, id, &rows)?;
            let differs = mine(conn)? != before;
            let mut markers: std::collections::HashMap<i64, Option<String>> =
                db::account_calendars(conn, id)?.into_iter().map(|(c, _, m)| (c, m)).collect();
            let stored: Vec<_> = ids.into_iter().map(|c| (c, markers.remove(&c).flatten())).collect();
            Ok((stored, differs))
        })
        .await?;
    *changed |= differs;
    Ok(stored)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::calendar::caldav::{Dav, Login, NOT_EXPANDED};
    use crate::calendar::remote::stand_in::{ok, serve, status as answer, Reply};
    use crate::calendar::remote::{is_reconnect, DAY};
    use crate::db::{self, CalendarRow, EventRow};
    use crate::error::Error;
    use crate::model::{AccountSettings, CalendarSource, Provider, Security, ServerSettings};

    const NOW: i64 = 1_797_263_232; // 2026-12-14 15:47:12 UTC
    const LIST: &str = r##"{"items":[{"id":"cal-1","summary":"Home","accessRole":"owner","backgroundColor":"#4986e7"}]}"##;
    const EVENTS: &str = r#"{"items":[{"id":"ev-1","status":"confirmed","summary":"Made-up dentist","start":{"dateTime":"2026-12-15T09:00:00Z"},"end":{"dateTime":"2026-12-15T10:00:00Z"}}]}"#;
    const CALENDARS_XML: &str = include_str!("../../tests/fixtures/calendar/caldav/calendars.xml");
    const EXPANDED: &str = include_str!("../../tests/fixtures/calendar/caldav/events_expanded.xml");
    const NOT_EXPANDED_XML: &str = include_str!("../../tests/fixtures/calendar/caldav/events_not_expanded.xml");

    fn state(settings: AccountSettings) -> AppState {
        let conn = crate::store::open_in_memory().unwrap();
        db::insert_account(&conn, "sam@example.test", "Sam", settings.stored_kind(), &settings).unwrap();
        AppState::new(conn)
    }

    /// A Google account whose stand-in API is at `base` (kept as the row's server for the test).
    fn google(base: &str) -> AppState {
        let state = state(AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() });
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some(base)).unwrap();
        state
    }

    /// A password account whose stand-in calendar home is under `base`.
    fn caldav(base: &str) -> AppState {
        let imap = ServerSettings {
            host: "127.0.0.1".into(),
            port: 993,
            security: Security::Tls,
            username: "sam@example.test".into(),
            trusted_certificate: None,
        };
        let state = state(AccountSettings { imap: Some(imap), ..Default::default() });
        db::enable_calendar(&state.conn(), 1, CalendarSource::Caldav, Some(&format!("{base}/dav/calendars/sam/"))).unwrap();
        state
    }

    /// Google with the cached token, or a "renewed" one when the cache is empty, as
    /// `sessions::calendar_secret` does.
    fn google_access<'a>(_: &'a AppState, runtime: &'a Runtime, account: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async move {
            let mut tokens = runtime.tokens.lock().unwrap();
            let token = tokens.entry(account.account_id).or_insert(("renewed-token".into(), i64::MAX)).0.clone();
            Ok(Reach { source: Source::Google, base: account.server.clone().unwrap(), token })
        })
    }

    fn caldav_access<'a>(_: &'a AppState, _: &'a Runtime, account: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async move {
            let login = Login { user: "sam@example.test".into(), password: "made-up-pass".into() };
            let dav = Dav::at(account.server.as_deref().unwrap(), "sam@example.test", login, None)?;
            Ok(Reach { source: Source::CalDav(dav), base: String::new(), token: String::new() })
        })
    }

    fn lost_grant<'a>(_: &'a AppState, _: &'a Runtime, _: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async { Err(Error(crate::sessions::CALENDAR_RECONNECT.into())) })
    }

    fn not_granted<'a>(_: &'a AppState, _: &'a Runtime, _: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async { Err(Error(crate::oauth::CALENDAR_NOT_GRANTED.into())) })
    }

    fn offline<'a>(_: &'a AppState, _: &'a Runtime, _: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async { Err(Error("Could not read the password from the system keyring: made-up.".into())) })
    }

    fn events_reply(etag: &str, body: &str) -> Reply {
        Reply { status: "200 OK", headers: format!("ETag: {etag}\r\n"), body: body.into() }
    }

    fn multi(body: &str) -> Reply {
        answer("207 Multi-Status", body)
    }

    fn options() -> Reply {
        Reply { status: "200 OK", headers: "DAV: 1, 2, calendar-access\r\n".into(), body: String::new() }
    }

    async fn round(state: &AppState, runtime: &Runtime, access: Access) -> (bool, bool, CalendarAccount) {
        match refresh(state, runtime, 1, access, NOW).await.unwrap() {
            Refreshed::Done { changed, failed, status } => (changed, failed, status),
            Refreshed::Gone => panic!("the account has Calendar on"),
        }
    }

    fn titles(state: &AppState) -> Vec<String> {
        let window = Window::around(NOW);
        let conn = state.conn();
        let shown: Vec<String> = db::events_between(&conn, window.from, window.to).unwrap().into_iter().map(|e| e.title).collect();
        let all: i64 = conn.query_row("SELECT count(*) FROM events", [], |r| r.get(0)).unwrap();
        assert_eq!(all as usize, shown.len(), "every stored instance is in the window and shown");
        shown
    }

    fn markers(state: &AppState) -> Vec<Option<String>> {
        db::account_calendars(&state.conn(), 1).unwrap().into_iter().map(|(_, _, m)| m).collect()
    }

    fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
        request.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()))
    }

    #[tokio::test]
    async fn a_refresh_replaces_the_window_and_stores_the_marker() {
        let (base, server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        let (changed, failed, status) = round(&state, &runtime, google_access).await;
        assert!(changed && !failed);
        assert_eq!((status.last_synced, status.error, status.reconnect), (Some(NOW), None, false));
        assert_eq!(titles(&state), ["Made-up dentist"]);
        let window = Window::around(NOW);
        // Google's own marker, kept as it is, behind the window's end.
        assert_eq!(markers(&state), [Some(format!("{}|{}|\"etag-1\"", window.to, window.from))]);
        let requests = server.await.unwrap();
        let events = &requests[1];
        assert!(events.contains("/calendars/cal-1/events?"), "{events}");
        assert!(events.contains("timeMin=2026-10-15T00%3A00%3A00Z") && events.contains("timeMax=2028-01-18T00%3A00%3A00Z"), "midnight window: {events}");
        assert_eq!(header(events, "authorization"), Some("Bearer renewed-token"));

        // CalDAV: the calendars of the home, and the instances of each.
        let (base, _server) = serve(vec![multi(CALENDARS_XML), options(), multi(EXPANDED), multi(EXPANDED)]).await;
        let state = caldav(&base);
        let (changed, failed, status) = round(&state, &runtime, caldav_access).await;
        assert!(changed && !failed && status.error.is_none());
        assert_eq!(titles(&state).len(), 8, "four instances in each of the two calendars");
        assert_eq!(markers(&state)[0], Some(format!("{}|{}|ctag-work-1", window.to, window.from)));
    }

    #[tokio::test]
    async fn an_unchanged_marker_leaves_the_calendar_untouched() {
        let not_modified = answer("304 Not Modified", "");
        let (base, server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS), ok(LIST), not_modified]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        round(&state, &runtime, google_access).await;
        // Marked, so that a rewrite would show; and hidden, which is refreshed all the same.
        state.conn().execute("UPDATE events SET title = 'Kept as it was'", []).unwrap();
        let before = markers(&state);
        let (changed, failed, status) = round(&state, &runtime, google_access).await;
        assert!(!changed && !failed && status.error.is_none());
        assert_eq!(titles(&state), ["Kept as it was"]);
        assert_eq!(markers(&state), before);
        let requests = server.await.unwrap();
        assert_eq!(header(&requests[3], "if-none-match"), Some("\"etag-1\""), "the provider's marker, as it gave it");

        // CalDAV: the same ctag asks for nothing more than the list.
        let (base, server) = serve(vec![multi(CALENDARS_XML), options(), multi(EXPANDED), multi(EXPANDED), multi(CALENDARS_XML), options()]).await;
        let state = caldav(&base);
        round(&state, &runtime, caldav_access).await;
        let (changed, failed, _) = round(&state, &runtime, caldav_access).await;
        assert!(!changed && !failed);
        assert_eq!(server.await.unwrap().len(), 6);
    }

    #[tokio::test]
    async fn a_wider_window_is_read_again() {
        let (base, server) = serve(vec![ok(LIST), events_reply("\"etag-2\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        let window = Window::around(NOW);
        let cal = CalendarRow { remote_id: "cal-1".into(), name: "Home".into(), color: 0, read_only: false, can_invite: true };
        let id = db::upsert_calendars(&mut state.conn(), 1, &[cal]).unwrap()[0];
        // The same start, a window that ended earlier.
        let narrower = format!("{}|{}|\"etag-1\"", window.to - 100 * DAY, window.from);
        db::set_change_marker(&state.conn(), id, Some(&narrower)).unwrap();
        let (changed, _, _) = round(&state, &runtime, google_access).await;
        assert!(changed);
        let requests = server.await.unwrap();
        assert_eq!(header(&requests[1], "if-none-match"), None);
        assert_eq!(markers(&state), [Some(format!("{}|{}|\"etag-2\"", window.to, window.from))]);
    }

    #[tokio::test]
    async fn a_notice_stays_while_the_calendar_is_unchanged() {
        let replies = vec![multi(CALENDARS_XML), options(), multi(NOT_EXPANDED_XML), multi(EXPANDED), multi(CALENDARS_XML), options(), multi(NOT_EXPANDED_XML)];
        let (base, server) = serve(replies).await;
        let state = caldav(&base);
        let runtime = Runtime::default();
        let (_, failed, status) = round(&state, &runtime, caldav_access).await;
        assert!(!failed);
        assert_eq!(status.error.as_deref(), Some(NOT_EXPANDED));
        assert!(!status.reconnect);
        // The calendar with something left out is read again; the other one is not.
        let (_, failed, status) = round(&state, &runtime, caldav_access).await;
        assert!(!failed);
        assert_eq!(status.error.as_deref(), Some(NOT_EXPANDED));
        assert_eq!(server.await.unwrap().len(), 7);
    }

    fn event(key: &str, start: i64, end: i64) -> EventRow {
        EventRow {
            remote_id: key.into(),
            instance_key: key.into(),
            series_id: None,
            title: key.into(),
            location: String::new(),
            description: String::new(),
            description_is_html: false,
            start_utc: Some(start),
            end_utc: Some(end),
            start_date: None,
            end_date: None,
            zone: None,
            status: "confirmed".into(),
            busy: true,
            private: false,
            organizer: String::new(),
            my_response: None,
            video_url: None,
            reminder_minutes: None,
            etag: String::new(),
            attendees: vec![],
        }
    }

    #[tokio::test]
    async fn instances_that_ended_before_the_window_are_pruned() {
        let (base, _server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        let from = Window::around(NOW).from;
        let other = AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() };
        db::insert_account(&state.conn(), "kim@example.test", "Kim", other.stored_kind(), &other).unwrap();
        let cal = |id: &str| CalendarRow { remote_id: id.into(), name: "Home".into(), color: 0, read_only: false, can_invite: true };
        let mine = db::upsert_calendars(&mut state.conn(), 1, &[cal("cal-1")]).unwrap()[0];
        let theirs = db::upsert_calendars(&mut state.conn(), 2, &[cal("cal-k")]).unwrap()[0];
        let old_day = EventRow { start_utc: None, end_utc: None, start_date: Some("2026-10-13".into()), end_date: Some("2026-10-15".into()), ..event("old-day", 0, 0) };
        let mut kept = vec![event("old", from - DAY, from), old_day, event("starts-at-from", from, from)];
        kept.push(EventRow { start_utc: None, end_utc: None, start_date: Some("2026-10-14".into()), end_date: Some("2026-10-16".into()), ..event("into-window", 0, 0) });
        db::replace_window(&mut state.conn(), mine, from - 30 * DAY, from + DAY, &kept).unwrap();
        db::replace_window(&mut state.conn(), theirs, from - 30 * DAY, from, &[event("theirs", from - DAY, from - 1)]).unwrap();
        db::set_shown(&state.conn(), theirs, false).unwrap();

        let (changed, failed, _) = round(&state, &runtime, google_access).await;
        assert!(changed && !failed);
        let left: Vec<String> = {
            let conn = state.conn();
            let mut stmt = conn.prepare("SELECT instance_key FROM events ORDER BY instance_key").unwrap();
            stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
        };
        // The window's own listing replaced what overlapped it; another account is left alone.
        assert_eq!(left, ["ev-1", "theirs"]);
    }

    #[tokio::test]
    async fn instances_ending_before_the_window_go_even_when_nothing_changed() {
        let not_modified = answer("304 Not Modified", "");
        let (base, _server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS), ok(LIST), not_modified]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        round(&state, &runtime, google_access).await;
        let from = Window::around(NOW).from;
        let id = db::account_calendars(&state.conn(), 1).unwrap()[0].0;
        let old = [event("old", from - 2 * DAY, from - DAY), event("old-edge", from - DAY, from)];
        db::replace_window(&mut state.conn(), id, from - 3 * DAY, from, &old).unwrap();
        let (changed, _, _) = round(&state, &runtime, google_access).await;
        assert!(changed, "pruning changes what is shown");
        assert_eq!(titles(&state), ["Made-up dentist"]);
    }

    #[tokio::test]
    async fn a_failed_fetch_keeps_the_cache_and_the_old_marker() {
        let paged = r#"{"items":[],"nextPageToken":"page-2"}"#;
        let replies = vec![ok(LIST), events_reply("\"etag-1\"", EVENTS), ok(LIST), events_reply("\"etag-2\"", paged), answer("500 Internal Server Error", "")];
        let (base, server) = serve(replies).await;
        let state = google(&base);
        let runtime = Runtime::default();
        round(&state, &runtime, google_access).await;
        let before = markers(&state);
        let (changed, failed, status) = round(&state, &runtime, google_access).await;
        assert!(failed && !changed, "a listing cut short is an error");
        assert_eq!(status.error.as_deref(), Some("Google Calendar refused the request (500 Internal Server Error)."));
        assert!(!status.reconnect);
        assert_eq!(status.last_synced, Some(NOW), "the last good round stays");
        assert_eq!(titles(&state), ["Made-up dentist"]);
        assert_eq!(markers(&state), before);
        assert_eq!(server.await.unwrap().len(), 5);
    }

    #[tokio::test]
    async fn one_failing_calendar_does_not_stop_the_others() {
        let replies = vec![multi(CALENDARS_XML), options(), answer("500 Internal Server Error", ""), multi(EXPANDED)];
        let (base, _server) = serve(replies).await;
        let state = caldav(&base);
        let runtime = Runtime::default();
        let (changed, failed, status) = round(&state, &runtime, caldav_access).await;
        assert!(changed && failed);
        assert!(status.error.unwrap().contains("refused the request (500"));
        assert_eq!(titles(&state).len(), 4, "the second calendar was read");
        assert_eq!(markers(&state)[0], None, "the failed one has no marker");
        assert!(markers(&state)[1].is_some());
    }

    #[tokio::test]
    async fn an_expired_token_is_renewed_once() {
        let (base, server) = serve(vec![answer("401 Unauthorized", ""), ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        runtime.tokens.lock().unwrap().insert(1, ("stale-token".into(), i64::MAX));
        let (changed, failed, status) = round(&state, &runtime, google_access).await;
        assert!(changed && !failed && !status.reconnect && status.error.is_none());
        let requests = server.await.unwrap();
        assert_eq!(header(&requests[0], "authorization"), Some("Bearer stale-token"));
        assert_eq!(header(&requests[1], "authorization"), Some("Bearer renewed-token"));
        assert_eq!(runtime.tokens.lock().unwrap()[&1].0, "renewed-token");

        // Refused again: once only, then "Reconnect calendar".
        let (base, server) = serve(vec![answer("401 Unauthorized", ""), answer("401 Unauthorized", ""), ok(LIST)]).await;
        let state = google(&base);
        runtime.tokens.lock().unwrap().insert(1, ("stale-token".into(), i64::MAX));
        let (_, failed, status) = round(&state, &runtime, google_access).await;
        assert!(failed && status.reconnect);
        assert!(is_reconnect(&Error(status.error.unwrap())));
        server.abort();
        // A password account is not asked twice: its password does not change by asking.
        let (base, server) = serve(vec![answer("401 Unauthorized", ""), answer("401 Unauthorized", "")]).await;
        let state = caldav(&base);
        let (_, failed, status) = round(&state, &runtime, caldav_access).await;
        assert!(failed && !status.reconnect);
        assert!(status.error.unwrap().contains("did not accept this account's password"));
        server.abort();
    }

    #[tokio::test]
    async fn a_lost_grant_sets_reconnect() {
        let runtime = Runtime::default();
        for access in [lost_grant as Access, not_granted] {
            let state = google("http://127.0.0.1:9");
            let (changed, failed, status) = round(&state, &runtime, access).await;
            assert!(failed && !changed && status.reconnect, "{:?}", status.error);
            assert!(status.error.is_some());
        }
        let state = google("http://127.0.0.1:9");
        let (_, failed, status) = round(&state, &runtime, offline).await;
        assert!(failed && !status.reconnect);
        // Working again clears both.
        let (base, _server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some(&base)).unwrap();
        db::set_calendar_sync(&state.conn(), 1, None, Some("old"), true).unwrap();
        let (_, failed, status) = round(&state, &runtime, google_access).await;
        assert!(!failed && !status.reconnect && status.error.is_none());
    }

    #[tokio::test]
    async fn cached_events_are_listed_without_a_network() {
        let (base, server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        round(&state, &runtime, google_access).await;
        server.await.unwrap();
        // Nothing answers any more.
        let (changed, failed, status) = round(&state, &runtime, google_access).await;
        assert!(failed && !changed);
        assert!(status.error.unwrap().starts_with("Google Calendar could not be reached"));
        assert_eq!(titles(&state), ["Made-up dentist"]);
    }

    #[tokio::test]
    async fn a_calendar_failure_leaves_the_mail_task_alone() {
        let (base, server) = serve(vec![answer("401 Unauthorized", ""), answer("401 Unauthorized", "")]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        let (wake, retry) = (Arc::new(tokio::sync::Notify::new()), Arc::new(tokio::sync::Notify::new()));
        state.wakers.lock().unwrap().insert(1, wake.clone());
        state.retries.lock().unwrap().insert(1, retry.clone());
        state.tokens.lock().unwrap().insert(1, ("mail-access".into(), i64::MAX));
        state.graph_tokens.lock().unwrap().insert(1, ("graph-access".into(), i64::MAX));
        runtime.tokens.lock().unwrap().insert(1, ("stale-token".into(), i64::MAX));
        let (_, failed, _) = round(&state, &runtime, google_access).await;
        assert!(failed);
        server.await.unwrap();
        assert!(Arc::ptr_eq(&state.wakers.lock().unwrap()[&1], &wake));
        assert!(Arc::ptr_eq(&state.retries.lock().unwrap()[&1], &retry));
        assert_eq!(state.tokens.lock().unwrap()[&1], ("mail-access".to_string(), i64::MAX));
        assert_eq!(state.graph_tokens.lock().unwrap()[&1], ("graph-access".to_string(), i64::MAX));
        assert_eq!(runtime.tokens.lock().unwrap()[&1].0, "renewed-token", "only the calendar's own token was dropped");
        // Neither mail wake was used.
        assert!(tokio::time::timeout(std::time::Duration::from_millis(50), wake.notified()).await.is_err());
        assert!(tokio::time::timeout(std::time::Duration::from_millis(50), retry.notified()).await.is_err());
    }

    #[tokio::test]
    async fn a_refused_token_stops_the_round_before_the_next_calendar() {
        let two = r#"{"items":[{"id":"cal-1","summary":"Home","accessRole":"owner"},{"id":"cal-2","summary":"Work","accessRole":"owner"}]}"#;
        let replies = vec![ok(two), answer("401 Unauthorized", ""), ok(two), events_reply("\"e1\"", EVENTS), events_reply("\"e2\"", EVENTS)];
        let (base, server) = serve(replies).await;
        let state = google(&base);
        let runtime = Runtime::default();
        let (_, failed, _) = round(&state, &runtime, google_access).await;
        assert!(!failed);
        let requests = server.await.unwrap();
        let paths: Vec<&str> = requests.iter().map(|r| r.split(['?', ' ']).nth(1).unwrap()).collect();
        assert_eq!(paths, ["/users/me/calendarList", "/calendars/cal-1/events", "/users/me/calendarList", "/calendars/cal-1/events", "/calendars/cal-2/events"]);
    }

    /// Switches Calendar off while the provider is being asked.
    fn switched_off_meanwhile<'a>(state: &'a AppState, runtime: &'a Runtime, account: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async move {
            let reach = google_access(state, runtime, account).await;
            db::disable_calendar(&mut state.conn(), account.account_id).unwrap();
            reach
        })
    }

    #[tokio::test]
    async fn calendar_switched_off_during_a_round_stores_nothing() {
        let (base, _server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        let result = refresh(&state, &runtime, 1, switched_off_meanwhile, NOW).await.unwrap();
        assert!(matches!(result, Refreshed::Gone));
        assert!(db::calendars(&state.conn()).unwrap().is_empty());
        let events: i64 = state.conn().query_row("SELECT count(*) FROM events", [], |r| r.get(0)).unwrap();
        assert_eq!(events, 0);
    }

    /// The stand-in, but before answering request `at` it says so on `asked` and waits for `go`.
    async fn paused(replies: Vec<Reply>, at: usize) -> (String, Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let (asked, go) = (Arc::new(tokio::sync::Notify::new()), Arc::new(tokio::sync::Notify::new()));
        let (tell, wait) = (asked.clone(), go.clone());
        tokio::spawn(async move {
            for (number, reply) in replies.into_iter().enumerate() {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = vec![0u8; 8192];
                let mut request = String::new();
                while !request.contains("\r\n\r\n") {
                    let n = stream.read(&mut buffer).await.unwrap();
                    request.push_str(&String::from_utf8_lossy(&buffer[..n]));
                }
                if number == at {
                    tell.notify_one();
                    wait.notified().await;
                }
                let head = format!("HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n", reply.status, reply.body.len(), reply.headers);
                let _ = stream.write_all(format!("{head}{}", reply.body).as_bytes()).await;
            }
        });
        (base, asked, go)
    }

    const TWO: &str = r#"{"items":[{"id":"cal-1","summary":"Home","accessRole":"owner"},{"id":"cal-2","summary":"Work","accessRole":"owner"}]}"#;

    /// Account 1's round, paused before the second calendar's events while `meanwhile` runs.
    async fn round_across(state: &AppState, meanwhile: impl FnOnce(&AppState)) -> Refreshed {
        let second = EVENTS.replace("ev-1", "ev-2").replace("Made-up dentist", "Made-up second");
        let replies = vec![ok(TWO), events_reply("\"e1\"", EVENTS), events_reply("\"e2\"", &second)];
        let (base, asked, go) = paused(replies, 2).await;
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some(&base)).unwrap();
        let runtime = Runtime::default();
        let (result, ()) = tokio::join!(refresh(state, &runtime, 1, google_access, NOW), async {
            asked.notified().await;
            meanwhile(state);
            go.notify_one();
        });
        result.unwrap()
    }

    fn count(state: &AppState, sql: &str) -> i64 {
        state.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[tokio::test]
    async fn a_round_never_writes_into_calendar_ids_another_account_reused() {
        let state = google("http://127.0.0.1:9");
        let result = round_across(&state, |state| {
            crate::calendar::connect::disconnect(state, &Runtime::default(), 1).unwrap();
            let other = AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() };
            let conn = state.conn();
            assert_eq!(db::insert_account(&conn, "kim@example.test", "Kim", other.stored_kind(), &other).unwrap(), 2);
            db::enable_calendar(&conn, 2, CalendarSource::Google, None).unwrap();
            drop(conn);
            let cal = |id: &str| CalendarRow { remote_id: id.into(), name: "Kim".into(), color: 0, read_only: false, can_invite: true };
            let ids = db::upsert_calendars(&mut state.conn(), 2, &[cal("cal-1"), cal("cal-2")]).unwrap();
            assert_eq!(ids, [1, 2], "the ids account 1's round holds");
        })
        .await;
        assert!(matches!(result, Refreshed::Gone));
        assert_eq!(count(&state, "SELECT count(*) FROM events"), 0, "nothing lands in Kim's calendars");
        assert_eq!(count(&state, "SELECT count(*) FROM calendars WHERE change_marker IS NOT NULL"), 0);
        let kim = db::calendar_account(&state.conn(), 2).unwrap().unwrap();
        assert_eq!((kim.last_synced, kim.error, kim.reconnect), (None, None, false));
    }

    #[tokio::test]
    async fn a_round_never_writes_into_an_account_that_reused_the_id() {
        let state = google("http://127.0.0.1:9");
        let result = round_across(&state, |state| {
            let conn = state.conn();
            db::delete_account(&conn, 1).unwrap();
            let settings = AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() };
            assert_eq!(db::insert_account(&conn, "pat@example.test", "Pat", settings.stored_kind(), &settings).unwrap(), 1);
            let server = db::calendar_account(&conn, 1).unwrap();
            assert_eq!(server, None);
        })
        .await;
        // The same id, source and server, with Calendar on: but another account.
        assert!(matches!(result, Refreshed::Gone));
        assert_eq!(count(&state, "SELECT count(*) FROM events"), 0);
    }

    #[tokio::test]
    async fn a_round_never_writes_the_status_of_an_account_that_reused_the_id() {
        let state = google("http://127.0.0.1:9");
        let base = std::sync::Mutex::new(String::new());
        let result = round_across(&state, |state| {
            let conn = state.conn();
            *base.lock().unwrap() = db::calendar_account(&conn, 1).unwrap().unwrap().server.unwrap();
            db::delete_account(&conn, 1).unwrap();
            let settings = AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() };
            assert_eq!(db::insert_account(&conn, "pat@example.test", "Pat", settings.stored_kind(), &settings).unwrap(), 1);
            db::enable_calendar(&conn, 1, CalendarSource::Google, Some(&base.lock().unwrap())).unwrap();
        })
        .await;
        assert!(matches!(result, Refreshed::Gone), "Pat's own task refreshes Pat");
        let pat = db::calendar_account(&state.conn(), 1).unwrap().unwrap();
        assert_eq!((pat.last_synced, pat.error, pat.reconnect), (None, None, false));
        assert_eq!(count(&state, "SELECT count(*) FROM events"), 0);
        assert_eq!(count(&state, "SELECT count(*) FROM calendars"), 0);
    }

    fn reconnected_as(state: &AppState, address: &str, order: [&str; 2]) {
        let base = db::calendar_account(&state.conn(), 1).unwrap().unwrap().server.unwrap();
        crate::calendar::connect::disconnect(state, &Runtime::default(), 1).unwrap();
        let conn = state.conn();
        if address != "sam@example.test" {
            db::delete_account(&conn, 1).unwrap();
            let settings = AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() };
            assert_eq!(db::insert_account(&conn, address, "Pat", settings.stored_kind(), &settings).unwrap(), 1);
        }
        db::enable_calendar(&conn, 1, CalendarSource::Google, Some(&base)).unwrap();
        drop(conn);
        let cal = |id: &str| CalendarRow { remote_id: id.into(), name: id.into(), color: 0, read_only: false, can_invite: true };
        assert_eq!(db::upsert_calendars(&mut state.conn(), 1, &[cal(order[0]), cal(order[1])]).unwrap(), [1, 2]);
    }

    fn titles_in(state: &AppState, remote_id: &str) -> Vec<String> {
        let conn = state.conn();
        let mut stmt = conn.prepare("SELECT e.title FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE c.remote_id = ?1").unwrap();
        stmt.query_map([remote_id], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
    }

    #[tokio::test]
    async fn a_calendar_id_given_to_another_calendar_of_the_account_is_left_alone() {
        let state = google("http://127.0.0.1:9");
        // Calendar switched off and on again: the same account and connection, ids swapped.
        let result = round_across(&state, |state| reconnected_as(state, "sam@example.test", ["cal-2", "cal-1"])).await;
        let Refreshed::Done { failed, .. } = result else { panic!("the same account") };
        assert!(!failed);
        assert!(titles_in(&state, "cal-1").is_empty(), "cal-2's events never land in cal-1");
        assert!(titles_in(&state, "cal-2").is_empty());
    }

    #[tokio::test]
    async fn the_same_calendar_ids_of_an_account_that_reused_the_id_are_left_alone() {
        let state = google("http://127.0.0.1:9");
        let result = round_across(&state, |state| reconnected_as(state, "pat@example.test", ["cal-1", "cal-2"])).await;
        assert!(matches!(result, Refreshed::Gone));
        assert_eq!(count(&state, "SELECT count(*) FROM events"), 0, "nothing lands in Pat's calendars");
    }

    /// Points Calendar at another server while the provider is being asked.
    fn moved_meanwhile<'a>(state: &'a AppState, runtime: &'a Runtime, account: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async move {
            let reach = google_access(state, runtime, account).await;
            db::enable_calendar(&state.conn(), account.account_id, CalendarSource::Google, Some("https://elsewhere.example.test")).unwrap();
            reach
        })
    }

    #[tokio::test]
    async fn a_round_for_a_calendar_connected_again_elsewhere_stores_nothing() {
        let (base, _server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        let result = refresh(&state, &runtime, 1, moved_meanwhile, NOW).await.unwrap();
        assert!(matches!(result, Refreshed::Gone), "the task goes on with the new connection");
        assert!(db::calendars(&state.conn()).unwrap().is_empty());
        let now = db::calendar_account(&state.conn(), 1).unwrap().unwrap();
        assert_eq!((now.last_synced, now.error, now.reconnect), (None, None, false));
    }

    #[tokio::test]
    async fn a_failed_round_later_keeps_the_time_of_the_last_good_one() {
        let (base, server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        round(&state, &runtime, google_access).await;
        server.await.unwrap();
        let Refreshed::Done { failed, status, .. } = refresh(&state, &runtime, 1, google_access, NOW + 60).await.unwrap() else {
            panic!("Calendar is on")
        };
        assert!(failed);
        assert_eq!(status.last_synced, Some(NOW));
    }

    #[tokio::test]
    async fn an_account_without_calendar_is_gone_and_not_asked() {
        let state = state(AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() });
        let runtime = Runtime::default();
        let result = refresh(&state, &runtime, 1, lost_grant, NOW).await.unwrap();
        assert!(matches!(result, Refreshed::Gone));
        let result = refresh(&state, &runtime, 7, lost_grant, NOW).await.unwrap();
        assert!(matches!(result, Refreshed::Gone), "no such account");
    }

    /// A stand-in like `serve`, which runs `meanwhile` once request `at` (from 0) has come in,
    /// before it answers.
    async fn serve_then(replies: Vec<Reply>, at: usize, meanwhile: impl FnOnce() + Send + 'static) -> (String, tokio::task::JoinHandle<usize>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let task = tokio::spawn(async move {
            let mut meanwhile = Some(meanwhile);
            for (n, reply) in replies.into_iter().enumerate() {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let mut buffer = [0u8; 4096];
                    let read = stream.read(&mut buffer).await.unwrap();
                    assert_ne!(read, 0);
                    request.extend_from_slice(&buffer[..read]);
                }
                if n == at {
                    meanwhile.take().unwrap()();
                }
                let head = format!("HTTP/1.1 {}\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n", reply.status, reply.body.len(), reply.headers);
                let _ = stream.write_all(format!("{head}{}", reply.body).as_bytes()).await;
            }
            at
        });
        (base, task)
    }

    #[tokio::test]
    async fn an_account_changed_before_the_prune_keeps_its_old_events() {
        let (base, server) = serve(vec![ok(LIST), events_reply("\"etag-1\"", EVENTS)]).await;
        let state = google(&base);
        let runtime = Runtime::default();
        round(&state, &runtime, google_access).await;
        server.await.unwrap();
        // An instance that ended before the window, which a round prunes.
        let window = Window::around(NOW);
        let id = db::account_calendars(&state.conn(), 1).unwrap()[0].0;
        let old = event("old", window.from - 10 * DAY, window.from - 10 * DAY + 3600);
        db::replace_window(&mut state.conn(), id, window.from - 20 * DAY, window.from, &[old]).unwrap();
        // Unchanged, so only the prune is left to write; Calendar is connected again elsewhere first.
        let db = state.db.clone();
        let moved = move || db::enable_calendar(&db.lock().unwrap(), 1, CalendarSource::Google, Some("http://127.0.0.1:9/other")).unwrap();
        let (base, server) = serve_then(vec![ok(LIST), answer("304 Not Modified", "")], 1, moved).await;
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some(&base)).unwrap();
        assert!(matches!(refresh(&state, &runtime, 1, google_access, NOW).await.unwrap(), Refreshed::Gone));
        server.await.unwrap();
        let kept: i64 = state.conn().query_row("SELECT count(*) FROM events WHERE instance_key = 'old'", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, 1, "nothing pruned for the account connected elsewhere");
    }
}
