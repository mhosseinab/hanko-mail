//! Writes from the event dialog and the details panel, for an account with Calendar on: each
//! goes to the provider first (`google/write.rs`, `graph_calendar/write.rs`, `caldav_write.rs`),
//! and then that calendar's window is read again at once, so the cache shows what the provider
//! holds. Nothing is queued: offline, a write fails and changes nothing (plan §4.7).
//!
//! The cache is written only while the account is still the one the write began for (the round
//! identity guard of `sync.rs`). An account without Calendar on is refused before any request.
//!
//! A change starts from the event as the details showed it when the form opened (`opened`): its
//! version and times then. A refresh between opening and saving then makes the provider refuse
//! the save as changed, instead of a title-only save moving the event back to the old times.

use std::sync::Mutex;

use super::caldav_write::{self, Cached};
use super::remote::{self, is_offline, Fetched, Window};
use super::sync::{Access, Owner, Reach};
use super::{google, graph_calendar, Runtime, Source};
use crate::db::{self, EventTarget};
use crate::error::{Error, Result};
use crate::model::{EventDraft, EventResponse, WriteScope};
use crate::state::AppState;

/// What a write answers on an account whose Calendar is not switched on.
pub(crate) const NOT_CONNECTED: &str = "Calendar is not connected";
/// What a write answers when no connection to the provider could be opened.
pub(crate) const OFFLINE: &str = "You're offline. Nothing was changed.";
/// How every provider's "changed since it was read" answer ends.
const REFRESHED: &str = "It was refreshed; try again.";

/// The event whose details were shown last, as they were then: its id and write target.
pub(crate) type Opened = Mutex<Option<(i64, EventTarget)>>;

/// Remembers the event as the details show it now; the edit form opens from these details.
pub(crate) async fn opened(state: &AppState, runtime: &Runtime, event_id: i64) {
    let found = state.read(move |conn| db::event_target(conn, event_id)).await.ok().flatten();
    remember(runtime, event_id, found);
}

/// Remembers `found`, the event as the details show it now.
fn remember(runtime: &Runtime, event_id: i64, found: Option<EventTarget>) {
    *runtime.opened.lock().unwrap() = found.map(|target| (event_id, target));
}

/// Whether the event's account has Calendar on, so an answer goes to the provider.
pub(crate) async fn connected(state: &AppState, event_id: i64) -> Result<bool> {
    state.read(move |conn| has_provider(conn, event_id)).await
}

fn has_provider(conn: &rusqlite::Connection, event_id: i64) -> Result<bool> {
    Ok(db::event_target(conn, event_id)?.is_some_and(|t| t.source.is_some()))
}

/// The cached event a change or delete starts from, refused for a read-only calendar. Its
/// version and times are those the details showed, when they were of this same instance (same
/// account, provider, calendar and key); details of anything else are forgotten.
async fn writable(state: &AppState, runtime: &Runtime, event_id: i64) -> Result<EventTarget> {
    let now = state.read(move |conn| db::event_target(conn, event_id)).await?;
    writable_from(runtime, event_id, now)
}

/// `writable`, from the cached event `now`.
fn writable_from(runtime: &Runtime, event_id: i64, now: Option<EventTarget>) -> Result<EventTarget> {
    let now = now.ok_or_else(|| Error("This event is no longer in the calendar.".into()))?;
    if now.read_only {
        return Err(Error("This calendar is read-only.".into()));
    }
    let mut opened = runtime.opened.lock().unwrap();
    let same = |then: &EventTarget| {
        (then.account_id, then.calendar_id, &then.key, then.source, &then.target.calendar_remote)
            == (now.account_id, now.calendar_id, &now.key, now.source, &now.target.calendar_remote)
    };
    Ok(match opened.take() {
        Some((id, then)) if id == event_id && same(&then) => {
            let kept = EventTarget { read_only: now.read_only, can_invite: now.can_invite, ..then.clone() };
            *opened = Some((id, then));
            kept
        }
        _ => now,
    })
}

/// Forgets the details shown when they are of an account whose Calendar was switched off.
pub(crate) fn forget(runtime: &Runtime, account_id: i64) {
    let mut opened = runtime.opened.lock().unwrap();
    if opened.as_ref().is_some_and(|(_, then)| then.account_id == account_id) {
        *opened = None;
    }
}

/// The account's Calendar connection and how to reach its provider. Refused before any request
/// when Calendar is off for the account.
async fn reach(state: &AppState, runtime: &Runtime, access: Access, account_id: i64) -> Result<(Owner, Reach)> {
    let owner = state.read(move |conn| Owner::now(conn, account_id)).await?.ok_or_else(|| Error(NOT_CONNECTED.into()))?;
    // Renewing the token may find no connection too.
    let reach = access(state, runtime, &owner.account).await.map_err(|e| if is_offline(&e) { Error(OFFLINE.into()) } else { e })?;
    Ok((owner, reach))
}

/// The cached instance as CalDAV's `update` starts from it.
fn cached(event: &EventTarget) -> Cached<'_> {
    Cached {
        key: &event.key,
        etag: event.target.etag.as_deref(),
        start_utc: event.start_utc,
        end_utc: event.end_utc,
        start_date: event.start_date.as_deref(),
        end_date: event.end_date.as_deref(),
    }
}

/// Creates the draft's event at its calendar's provider. Answers the account, whose calendars
/// changed.
pub(crate) async fn create(state: &AppState, runtime: &Runtime, access: Access, draft: &EventDraft, now: i64) -> Result<i64> {
    let calendar_id = draft.calendar_id;
    let (calendar, remote_id) = state.read(move |conn| target_calendar(conn, calendar_id)).await?;
    let (owner, reach) = reach(state, runtime, access, calendar.account_id).await?;
    let client = remote::http()?;
    let (base, token) = (reach.base.as_str(), reach.token.as_str());
    let sent = match &reach.source {
        Source::Google => google::write::create(&client, base, token, &remote_id, draft).await.map(drop),
        Source::Microsoft => graph_calendar::write::create(&client, base, token, &remote_id, draft).await.map(drop),
        Source::CalDav(dav) => caldav_write::create(dav, &remote_id, calendar.can_invite, draft).await.map(drop),
    };
    finish(state, runtime, (&owner, &reach), (calendar.id, &remote_id), sent, now).await
}

/// The calendar a new event goes to, and its id at the provider; refused when read-only.
fn target_calendar(conn: &rusqlite::Connection, calendar_id: i64) -> Result<(crate::model::CalendarInfo, String)> {
    let calendar = db::calendars(conn)?.into_iter().find(|c| c.id == calendar_id);
    let calendar = calendar.ok_or_else(|| Error("This calendar is no longer here.".into()))?;
    if calendar.read_only {
        return Err(Error("This calendar is read-only.".into()));
    }
    let remote_ids = db::account_calendars(conn, calendar.account_id)?;
    let remote_id = remote_ids.into_iter().find(|(id, ..)| *id == calendar.id).map(|(_, remote, _)| remote);
    let remote_id = remote_id.ok_or_else(|| Error("This calendar is no longer here.".into()))?;
    Ok((calendar, remote_id))
}

/// Changes the event, this instance or its whole series, to the draft. It stays in its calendar.
pub(crate) async fn update(state: &AppState, runtime: &Runtime, access: Access, (event_id, draft, scope): (i64, &EventDraft, WriteScope), now: i64) -> Result<i64> {
    let event = writable(state, runtime, event_id).await?;
    if draft.calendar_id != event.calendar_id {
        return Err(Error("An event cannot move to another calendar here. Nothing was changed.".into()));
    }
    let (owner, reach) = reach(state, runtime, access, event.account_id).await?;
    let client = remote::http()?;
    let (base, token, target) = (reach.base.as_str(), reach.token.as_str(), &event.target);
    let sent = match &reach.source {
        Source::Google => google::write::update(&client, base, token, target, draft, scope).await,
        Source::Microsoft => graph_calendar::write::update(&client, base, token, target, draft, scope).await,
        Source::CalDav(dav) => caldav_write::update(dav, &cached(&event), draft, scope, event.can_invite).await,
    };
    finish(state, runtime, (&owner, &reach), (event.calendar_id, &target.calendar_remote), sent, now).await
}

/// Deletes the event, this instance or its whole series.
pub(crate) async fn delete(state: &AppState, runtime: &Runtime, access: Access, (event_id, scope): (i64, WriteScope), now: i64) -> Result<i64> {
    let event = writable(state, runtime, event_id).await?;
    let (owner, reach) = reach(state, runtime, access, event.account_id).await?;
    let client = remote::http()?;
    let (base, token, target) = (reach.base.as_str(), reach.token.as_str(), &event.target);
    let sent = match &reach.source {
        Source::Google => google::write::delete(&client, base, token, target, scope).await,
        Source::Microsoft => graph_calendar::write::delete(&client, base, token, target, scope).await,
        Source::CalDav(dav) => caldav_write::delete(dav, &event.key, target.etag.as_deref(), scope).await,
    };
    finish(state, runtime, (&owner, &reach), (event.calendar_id, &target.calendar_remote), sent, now).await
}

/// Answers an invitation at the provider first, which tells the organizer; then the answer is
/// recorded in the cache, and the calendar read again.
pub(crate) async fn respond(state: &AppState, runtime: &Runtime, access: Access, (event_id, response): (i64, EventResponse), now: i64) -> Result<i64> {
    if response == EventResponse::NeedsAction {
        return Err(Error("Answer Yes, Maybe or No.".into()));
    }
    let event = writable(state, runtime, event_id).await?;
    let (owner, reach) = reach(state, runtime, access, event.account_id).await?;
    let client = remote::http()?;
    let (base, token, target) = (reach.base.as_str(), reach.token.as_str(), &event.target);
    let sent = match &reach.source {
        Source::Google => google::write::respond(&client, base, token, target, response).await,
        Source::Microsoft => graph_calendar::write::respond(&client, base, token, target, response).await,
        Source::CalDav(dav) => caldav_write::respond(dav, &event.key, response).await,
    };
    if sent.is_ok() {
        let (held, key, calendar_id) = (owner.clone(), event.key.clone(), event.calendar_id);
        state
            .write(move |conn| {
                let same = db::event_target(conn, event_id)?.is_some_and(|now| now.key == key && now.calendar_id == calendar_id);
                if held.holds(conn)? && same {
                    // Shown at once; the refresh that follows writes what the provider holds.
                    let _ = db::respond(conn, event_id, response);
                }
                Ok(())
            })
            .await?;
    }
    finish(state, runtime, (&owner, &reach), (event.calendar_id, &target.calendar_remote), sent, now).await
}

/// After the provider answered: offline is said plainly, and nothing was sent. A write refused
/// as changed meanwhile, and every write that went through, reads the calendar again at once.
/// After anything sent, the account's task is woken: a round already under way may store what
/// it read before the write, and the woken task runs another right after it. Answers the account.
async fn finish(state: &AppState, runtime: &Runtime, (owner, reach): (&Owner, &Reach), calendar: (i64, &str), sent: Result<()>, now: i64) -> Result<i64> {
    let account_id = owner.account.account_id;
    match &sent {
        Err(e) if is_offline(e) => return Err(Error(OFFLINE.into())),
        // The details are stale: the next try starts from the cache as refreshed.
        Err(e) if e.0.ends_with(REFRESHED) => *runtime.opened.lock().unwrap() = None,
        // Refused, or not known whether it was taken (a timeout after sending).
        Err(_) => {
            runtime.wake(Some(account_id));
            return sent.map(|()| account_id);
        }
        Ok(()) => {}
    }
    // A failed read is left to the woken task.
    let _ = refresh(state, owner, reach, calendar, now).await;
    runtime.wake(Some(account_id));
    sent.map(|()| account_id)
}

/// Reads one calendar's window again and stores it, while the account is still the one the
/// write began for and the calendar id still names that calendar. The calendar's marker is
/// cleared, so the next round reads it in full.
async fn refresh(state: &AppState, owner: &Owner, reach: &Reach, (id, remote_id): (i64, &str), now: i64) -> Result<()> {
    let client = remote::http()?;
    let listed = reach.source.calendars(&client, &reach.base, &reach.token).await?;
    let Some(calendar) = listed.iter().find(|l| l.row.remote_id == remote_id) else { return Ok(()) };
    let window = Window::around(now);
    let (fetched, _) = reach.source.instances(&client, (&reach.base, &reach.token), calendar, &window, None).await?;
    let Fetched::Rows { rows, .. } = fetched else { return Ok(()) };
    let (held, remote_id) = (owner.clone(), remote_id.to_string());
    state
        .write(move |conn| {
            if held.holds(conn)? && db::calendar_of(conn, id, held.account.account_id, &remote_id)? {
                db::replace_window(conn, id, window.from, window.to, &rows)?;
                db::set_change_marker(conn, id, None)?;
            }
            Ok(())
        })
        .await
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use futures::future::BoxFuture;

    use super::*;
    use crate::calendar::caldav::{Dav, Login};
    use crate::calendar::caldav_write::NO_INVITATIONS;
    use crate::calendar::remote::stand_in::{ok, serve, status, Reply};
    use crate::db::{CalendarRow, EventRow};
    use crate::model::{AccountSettings, Attendee, CalendarAccount, CalendarSource, Guest, Provider, Security, ServerSettings};

    /// `opened`, `connected` and `writable` on the test's own connection.
    fn opened(state: &AppState, runtime: &Runtime, event_id: i64) {
        remember(runtime, event_id, db::event_target(&state.conn(), event_id).ok().flatten());
    }

    fn connected(state: &AppState, event_id: i64) -> Result<bool> {
        has_provider(&state.conn(), event_id)
    }

    fn writable(state: &AppState, runtime: &Runtime, event_id: i64) -> Result<EventTarget> {
        let now = db::event_target(&state.conn(), event_id)?;
        writable_from(runtime, event_id, now)
    }

    const NOW: i64 = 1_797_263_232; // 2026-12-14 15:47:12 UTC
    const AT_15: i64 = 1_797_325_200; // 2026-12-15 09:00:00 UTC
    const LIST: &str = r##"{"items":[{"id":"cal-1","summary":"Home","accessRole":"owner","backgroundColor":"#4986e7"}]}"##;
    const PLANNING: &str = "/dav/calendars/sam/work/planning.ics";
    const WORK: &str = "/dav/calendars/sam/work/";
    const CALENDARS_XML: &str = include_str!("../../tests/fixtures/calendar/caldav/calendars.xml");
    const EXPANDED: &str = include_str!("../../tests/fixtures/calendar/caldav/events_expanded.xml");

    fn state(settings: AccountSettings) -> AppState {
        let conn = crate::store::open_in_memory().unwrap();
        db::insert_account(&conn, "sam@example.test", "Sam", settings.stored_kind(), &settings).unwrap();
        AppState::new(conn)
    }

    fn row(remote_id: &str, key: &str, title: &str, etag: &str) -> EventRow {
        EventRow {
            remote_id: remote_id.into(),
            instance_key: key.into(),
            series_id: None,
            title: title.into(),
            location: String::new(),
            description: String::new(),
            description_is_html: false,
            start_utc: Some(AT_15),
            end_utc: Some(AT_15 + 3600),
            start_date: None,
            end_date: None,
            zone: None,
            status: "confirmed".into(),
            busy: true,
            private: false,
            organizer: "lee@example.test".into(),
            my_response: None,
            video_url: None,
            reminder_minutes: None,
            etag: etag.into(),
            attendees: vec![],
        }
    }

    /// One calendar of account 1 holding `event`; answers the calendar's and the event's ids.
    fn cached(state: &AppState, calendar: CalendarRow, event: EventRow) -> (i64, i64) {
        let mut conn = state.conn();
        let id = db::upsert_calendars(&mut conn, 1, &[calendar]).unwrap()[0];
        let window = Window::around(NOW);
        db::replace_window(&mut conn, id, window.from, window.to, &[event]).unwrap();
        let event = conn.query_row("SELECT id FROM events", [], |r| r.get(0)).unwrap();
        (id, event)
    }

    fn calendar(remote_id: &str, read_only: bool, can_invite: bool) -> CalendarRow {
        CalendarRow { remote_id: remote_id.into(), name: "Home".into(), color: 0, read_only, can_invite }
    }

    /// A Google account whose stand-in API is at `base`, with one made-up event in "cal-1".
    fn google(base: &str, read_only: bool) -> (AppState, i64, i64) {
        let state = state(AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() });
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some(base)).unwrap();
        let (calendar, event) = cached(&state, calendar("cal-1", read_only, true), row("ev-1", "ev-1", "Made-up dentist", "\"e1\""));
        (state, calendar, event)
    }

    /// A password account whose stand-in calendar home is under `base`, with the planning
    /// meeting cached in its work calendar.
    fn caldav(base: &str, can_invite: bool) -> (AppState, i64, i64) {
        let imap = ServerSettings { host: "127.0.0.1".into(), port: 993, security: Security::Tls, username: "sam@example.test".into(), trusted_certificate: None };
        let state = state(AccountSettings { imap: Some(imap), ..Default::default() });
        db::enable_calendar(&state.conn(), 1, CalendarSource::Caldav, Some(&format!("{base}/dav/calendars/sam/"))).unwrap();
        let (calendar, event) = cached(&state, calendar(WORK, false, can_invite), row(PLANNING, PLANNING, "Planning", "\"e1\""));
        (state, calendar, event)
    }

    fn google_access<'a>(_: &'a AppState, _: &'a Runtime, account: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async move { Ok(Reach { source: Source::Google, base: account.server.clone().unwrap(), token: "made-up-token".into() }) })
    }

    fn caldav_access<'a>(_: &'a AppState, _: &'a Runtime, account: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async move {
            let login = Login { user: "sam@example.test".into(), password: "made-up-pass".into() };
            let dav = Dav::at(account.server.as_deref().unwrap(), "sam@example.test", login, None)?;
            Ok(Reach { source: Source::CalDav(dav), base: String::new(), token: String::new() })
        })
    }

    fn never<'a>(_: &'a AppState, _: &'a Runtime, _: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        panic!("no provider is reached")
    }

    /// A draft of the cached event with a new title, as the dialog sends an edit it left alone
    /// otherwise.
    fn draft(calendar_id: i64, title: &str) -> EventDraft {
        let wire = serde_json::json!({
            "calendarId": calendar_id, "title": title, "startUtc": AT_15, "endUtc": AT_15 + 3600,
            "startDate": null, "endDate": null, "zone": "Europe/Berlin", "repeat": "none", "guests": [],
            "guestsCanInvite": null, "videoUrl": "", "location": "", "reminderMinutes": null,
            "description": null, "visibility": null, "busy": true,
        });
        serde_json::from_value(wire).unwrap()
    }

    fn events(body: &str) -> String {
        format!(r#"{{"items":[{{"id":"ev-1","status":"confirmed","summary":"{body}","start":{{"dateTime":"2026-12-15T09:00:00Z"}},"end":{{"dateTime":"2026-12-15T10:00:00Z"}}}}]}}"#)
    }

    fn titles(state: &AppState) -> Vec<String> {
        let window = Window::around(NOW);
        db::events_between(&state.conn(), window.from, window.to).unwrap().into_iter().map(|e| e.title).collect()
    }

    fn markers(state: &AppState) -> Vec<Option<String>> {
        db::account_calendars(&state.conn(), 1).unwrap().into_iter().map(|(_, _, m)| m).collect()
    }

    fn multi(body: &str) -> Reply {
        status("207 Multi-Status", body)
    }

    fn options() -> Reply {
        Reply { status: "200 OK", headers: "DAV: 1, 2, calendar-access\r\n".into(), body: String::new() }
    }

    fn got(object: &str, etag: &str) -> Reply {
        Reply { status: "200 OK", headers: format!("ETag: {etag}\r\n"), body: object.into() }
    }

    fn body(request: &str) -> &str {
        request.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or_default()
    }

    /// The planning meeting as the server holds it, with an alarm set in another app.
    fn planning() -> String {
        [
            "BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Example//Made-up//EN", "BEGIN:VEVENT", "UID:planning-1",
            "DTSTAMP:20261101T120000Z", "DTSTART:20261215T090000Z", "DTEND:20261215T100000Z", "SUMMARY:Planning",
            "BEGIN:VALARM", "ACTION:DISPLAY", "DESCRIPTION:Reminder", "TRIGGER:-PT10M", "END:VALARM", "END:VEVENT", "END:VCALENDAR",
        ]
        .iter()
        .map(|l| format!("{l}\r\n"))
        .collect()
    }

    #[tokio::test]
    async fn a_write_goes_to_the_provider_then_refreshes_that_calendar() {
        let instance = r#"{"id":"ev-1","etag":"\"e1\"","summary":"Made-up dentist","start":{"dateTime":"2026-12-15T09:00:00Z"},"end":{"dateTime":"2026-12-15T10:00:00Z"}}"#;
        let (base, server) = serve(vec![ok(instance), ok("{}"), ok(LIST), ok(&events("Made-up dentist v2"))]).await;
        let (state, calendar, event) = google(&base, false);
        db::set_change_marker(&state.conn(), calendar, Some("made-up-marker")).unwrap();
        let runtime = Runtime::default();
        let edit = draft(calendar, "Made-up dentist v2");
        assert_eq!(update(&state, &runtime, google_access, (event, &edit, WriteScope::This), NOW).await.unwrap(), 1);
        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("GET /calendars/cal-1/events/ev-1"), "{}", requests[0]);
        assert!(requests[1].starts_with("PATCH /calendars/cal-1/events/ev-1") && body(&requests[1]).contains("Made-up dentist v2"), "{}", requests[1]);
        assert!(requests[2].contains("calendarList"), "then the calendar is read again: {}", requests[2]);
        assert!(requests[3].starts_with("GET /calendars/cal-1/events?"), "{}", requests[3]);
        assert_eq!(titles(&state), ["Made-up dentist v2"], "the cache holds what the provider sent back");
        assert_eq!(markers(&state), [None], "the next round reads the calendar in full");

        // A new event: POST to its calendar, then the same read.
        let (base, server) = serve(vec![ok(r#"{"id":"ev-2"}"#), ok(LIST), ok(&events("Made-up lunch"))]).await;
        let (state, calendar, _) = google(&base, false);
        create(&state, &runtime, google_access, &draft(calendar, "Made-up lunch"), NOW).await.unwrap();
        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("POST /calendars/cal-1/events?"), "{}", requests[0]);
        assert_eq!(titles(&state), ["Made-up lunch"]);

        // CalDAV: deleted with its version, then the work calendar is listed and read again.
        let (base, server) = serve(vec![status("204 No Content", ""), multi(CALENDARS_XML), options(), multi(EXPANDED)]).await;
        let (state, _, event) = caldav(&base, false);
        delete(&state, &runtime, caldav_access, (event, WriteScope::This), NOW).await.unwrap();
        let requests = server.await.unwrap();
        let delete_request = requests[0].to_ascii_lowercase();
        assert!(requests[0].starts_with(&format!("DELETE {PLANNING}")) && delete_request.contains("if-match: \"e1\""), "{}", requests[0]);
        assert!(requests[3].starts_with(&format!("REPORT {WORK}")), "{}", requests[3]);
        assert!(titles(&state).len() > 1, "the calendar's instances as the server expands them");
    }

    #[tokio::test]
    async fn a_read_only_calendar_is_refused_before_any_request() {
        let (base, server) = serve(vec![]).await;
        let (state, calendar, event) = google(&base, true);
        let runtime = Runtime::default();
        let read_only = "This calendar is read-only.";
        assert_eq!(create(&state, &runtime, never, &draft(calendar, "New"), NOW).await.err().unwrap().0, read_only);
        assert_eq!(update(&state, &runtime, never, (event, &draft(calendar, "New"), WriteScope::This), NOW).await.err().unwrap().0, read_only);
        assert_eq!(delete(&state, &runtime, never, (event, WriteScope::This), NOW).await.err().unwrap().0, read_only);
        assert_eq!(respond(&state, &runtime, never, (event, EventResponse::Accepted), NOW).await.err().unwrap().0, read_only);
        assert!(server.await.unwrap().is_empty());
        assert_eq!(titles(&state), ["Made-up dentist"]);
    }

    #[tokio::test]
    async fn caldav_guests_need_a_scheduling_server() {
        let (base, server) = serve(vec![]).await;
        let (state, calendar, event) = caldav(&base, false);
        let runtime = Runtime::default();
        let with_guest = EventDraft { guests: vec![Guest { address: "kim@example.test".into(), name: "Kim".into() }], ..draft(calendar, "Planning") };
        assert_eq!(create(&state, &runtime, caldav_access, &with_guest, NOW).await.err().unwrap().0, NO_INVITATIONS);
        let error = update(&state, &runtime, caldav_access, (event, &with_guest, WriteScope::This), NOW).await.err().unwrap();
        assert_eq!(error.0, NO_INVITATIONS);
        assert!(server.await.unwrap().is_empty(), "refused before any request");
    }

    #[tokio::test]
    async fn offline_writes_fail_and_queue_nothing() {
        // Nothing listens on the discard port.
        let nowhere = "http://127.0.0.1:9";
        let runtime = Runtime::default();
        let (state, calendar, event) = google(nowhere, false);
        assert_eq!(update(&state, &runtime, google_access, (event, &draft(calendar, "Moved"), WriteScope::This), NOW).await.err().unwrap().0, OFFLINE);
        assert_eq!(create(&state, &runtime, google_access, &draft(calendar, "New"), NOW).await.err().unwrap().0, OFFLINE);
        let (caldav_state, _, caldav_event) = caldav(nowhere, false);
        assert_eq!(delete(&caldav_state, &runtime, caldav_access, (caldav_event, WriteScope::This), NOW).await.err().unwrap().0, OFFLINE);
        for state in [&state, &caldav_state] {
            let conn = state.conn();
            for table in ["pending_ops", "outbox"] {
                let queued: i64 = conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap();
                assert_eq!(queued, 0, "{table}");
            }
        }
        assert_eq!(titles(&state), ["Made-up dentist"], "the cache is as it was");
        assert_eq!(titles(&caldav_state), ["Planning"]);
    }

    #[tokio::test]
    async fn an_rsvp_on_a_connected_account_reaches_the_provider_first() {
        let invited = |state: &AppState, event: i64| {
            let conn = state.conn();
            conn.execute("UPDATE events SET my_response = 'needs-action' WHERE id = ?1", [event]).unwrap();
            conn.execute("INSERT INTO attendees (event_id, address, name, response, organizer) VALUES (?1, 'sam@example.test', 'Sam', 'needs-action', 0)", [event]).unwrap();
        };
        let answer = |state: &AppState, event: i64| db::event(&state.conn(), event).unwrap().unwrap().my_response;
        let instance = r#"{"id":"ev-1","etag":"\"e1\"","attendees":[{"email":"sam@example.test","self":true,"responseStatus":"needsAction"}]}"#;
        let runtime = Runtime::default();

        // The provider refuses: nothing is recorded, and nothing more is asked.
        let (base, server) = serve(vec![status("500 Internal Server Error", "{}")]).await;
        let (state, _, event) = google(&base, false);
        invited(&state, event);
        assert!(write_respond(&state, &runtime, event).await.is_err());
        assert_eq!(server.await.unwrap().len(), 1);
        assert_eq!(answer(&state, event), Some(EventResponse::NeedsAction));

        // The provider takes it: then it is in the cache, even when the read after it fails.
        let (base, server) = serve(vec![ok(instance), ok("{}")]).await;
        let (state, _, event) = google(&base, false);
        invited(&state, event);
        assert!(connected(&state, event).unwrap());
        write_respond(&state, &runtime, event).await.unwrap();
        let requests = server.await.unwrap();
        assert!(requests[1].starts_with("PATCH ") && body(&requests[1]).contains("\"accepted\""), "{}", requests[1]);
        assert_eq!(answer(&state, event), Some(EventResponse::Accepted));
        let me: Vec<Attendee> = db::event(&state.conn(), event).unwrap().unwrap().attendees;
        assert_eq!(me[0].response, EventResponse::Accepted);
    }

    async fn write_respond(state: &AppState, runtime: &Runtime, event: i64) -> Result<i64> {
        respond(state, runtime, google_access, (event, EventResponse::Accepted), NOW).await
    }

    #[tokio::test]
    async fn an_account_without_calendar_keeps_the_documented_behaviour() {
        // Calendar never switched on: the calendar and its event are in the cache all the same.
        let state = state(AccountSettings { oauth: true, provider: Some(Provider::Google), ..Default::default() });
        let (calendar, event) = cached(&state, self::calendar("cal-1", false, true), row("ev-1", "ev-1", "Made-up dentist", "\"e1\""));
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty(), "no calendar_accounts row");
        let runtime = Runtime::default();
        assert!(!connected(&state, event).unwrap(), "an answer stays in the cache (S9)");
        let edit = draft(calendar, "New");
        assert_eq!(create(&state, &runtime, never, &edit, NOW).await.err().unwrap().0, NOT_CONNECTED);
        assert_eq!(update(&state, &runtime, never, (event, &edit, WriteScope::This), NOW).await.err().unwrap().0, NOT_CONNECTED);
        assert_eq!(delete(&state, &runtime, never, (event, WriteScope::This), NOW).await.err().unwrap().0, NOT_CONNECTED);
        assert_eq!(respond(&state, &runtime, never, (event, EventResponse::Accepted), NOW).await.err().unwrap().0, NOT_CONNECTED);
        assert_eq!(titles(&state), ["Made-up dentist"]);
    }

    #[tokio::test]
    async fn an_untouched_caldav_event_keeps_the_alarm_set_elsewhere() {
        let (base, server) = serve(vec![got(&planning(), "\"e1\""), status("204 No Content", "")]).await;
        let (state, calendar, event) = caldav(&base, false);
        let runtime = Runtime::default();
        // CalDAV reminders are not read, so the form shows none and sends null (keep).
        let edit = draft(calendar, "Planning 2");
        assert_eq!(edit.reminder_minutes, None);
        update(&state, &runtime, caldav_access, (event, &edit, WriteScope::This), NOW).await.unwrap();
        let requests = server.await.unwrap();
        assert!(requests[1].starts_with("PUT "), "{}", requests[1]);
        assert_eq!(body(&requests[1]), planning().replace("SUMMARY:Planning\r\n", "SUMMARY:Planning 2\r\n"), "alarm kept");
    }

    #[tokio::test]
    async fn a_save_starts_from_the_event_as_its_details_showed_it() {
        // The details are shown; then a refresh brings the event moved an hour in another app.
        let moved = planning().replace("T090000Z", "T100000Z").replace("DTEND:20261215T100000Z", "DTEND:20261215T110000Z");
        let replies = vec![got(&moved, "\"e2\""), multi(CALENDARS_XML), options(), multi(EXPANDED)];
        let (base, server) = serve(replies).await;
        let (state, calendar, event) = caldav(&base, false);
        let runtime = Runtime::default();
        opened(&state, &runtime, event);
        state.conn().execute("UPDATE events SET etag = '\"e2\"', start_utc = start_utc + 3600, end_utc = end_utc + 3600 WHERE id = ?1", [event]).unwrap();
        // The form, opened before, saves a new title with the times it showed.
        let error = update(&state, &runtime, caldav_access, (event, &draft(calendar, "Planning 2"), WriteScope::This), NOW).await.err().unwrap();
        assert_eq!(error.0, caldav_write::CHANGED, "refused, not moved back");
        let requests = server.await.unwrap();
        assert!(requests.iter().all(|r| !r.starts_with("PUT ")), "nothing written");
        assert!(runtime.opened.lock().unwrap().is_none(), "the next try starts from the refreshed cache");
    }

    /// Google, as `google_access`; but Calendar is switched off and on again for another server
    /// while the write is under way.
    fn switched_meanwhile<'a>(state: &'a AppState, runtime: &'a Runtime, account: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async move {
            let reach = google_access(state, runtime, account).await?;
            db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some("http://127.0.0.1:9/other")).unwrap();
            Ok(reach)
        })
    }

    #[tokio::test]
    async fn an_account_changed_during_the_write_keeps_its_cache() {
        let instance = r#"{"id":"ev-1","etag":"\"e1\"","attendees":[{"email":"sam@example.test","self":true,"responseStatus":"needsAction"}]}"#;
        let (base, server) = serve(vec![ok(instance), ok("{}"), ok(LIST), ok(&events("Made-up dentist v2"))]).await;
        let (state, _, event) = google(&base, false);
        state.conn().execute("UPDATE events SET my_response = 'needs-action' WHERE id = ?1", [event]).unwrap();
        let runtime = Runtime::default();
        respond(&state, &runtime, switched_meanwhile, (event, EventResponse::Accepted), NOW).await.unwrap();
        assert_eq!(server.await.unwrap().len(), 4);
        assert_eq!(titles(&state), ["Made-up dentist"], "the refreshed window is not stored");
        assert_eq!(db::event(&state.conn(), event).unwrap().unwrap().my_response, Some(EventResponse::NeedsAction), "nor the answer");
    }

    #[tokio::test]
    async fn an_edit_stays_in_its_calendar() {
        let (base, server) = serve(vec![]).await;
        let (state, _, event) = google(&base, false);
        let other = db::upsert_calendars(&mut state.conn(), 1, &[calendar("cal-1", false, true), calendar("cal-2", false, true)]).unwrap()[1];
        let runtime = Runtime::default();
        let error = update(&state, &runtime, google_access, (event, &draft(other, "Moved"), WriteScope::This), NOW).await.err().unwrap();
        assert_eq!(error.0, "An event cannot move to another calendar here. Nothing was changed.");
        assert!(server.await.unwrap().is_empty());
    }

    /// The account's task, as `task::spawn` registers it.
    fn task_waker(runtime: &Runtime) -> Arc<tokio::sync::Notify> {
        let wake = Arc::new(tokio::sync::Notify::new());
        runtime.wakers.lock().unwrap().insert(1, wake.clone());
        wake
    }

    async fn woken(wake: &tokio::sync::Notify) -> bool {
        tokio::time::timeout(std::time::Duration::from_millis(50), wake.notified()).await.is_ok()
    }

    #[tokio::test]
    async fn every_write_the_provider_may_have_taken_wakes_the_account_task() {
        // A round already under way may store what it read before the write; the task, woken,
        // runs another round right after it (Notify keeps the wake for it).
        let (base, server) = serve(vec![ok(r#"{"id":"ev-2"}"#), ok(LIST), ok(&events("Made-up lunch"))]).await;
        let (state, calendar, event) = google(&base, false);
        let runtime = Runtime::default();
        let wake = task_waker(&runtime);
        create(&state, &runtime, google_access, &draft(calendar, "Made-up lunch"), NOW).await.unwrap();
        server.await.unwrap();
        assert!(woken(&wake).await, "after a write that went through and was read again");

        // Refused, or not known whether it went through (a 404, a timeout after sending): woken too.
        let (base, server) = serve(vec![status("404 Not Found", "{}")]).await;
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some(&base)).unwrap();
        assert!(update(&state, &runtime, google_access, (event, &draft(calendar, "Gone"), WriteScope::This), NOW).await.is_err());
        server.await.unwrap();
        assert!(woken(&wake).await, "after a refused write");

        // Offline: nothing was sent, so nothing to catch up on.
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some("http://127.0.0.1:9")).unwrap();
        assert_eq!(update(&state, &runtime, google_access, (event, &draft(calendar, "Gone"), WriteScope::This), NOW).await.err().unwrap().0, OFFLINE);
        assert!(!woken(&wake).await);
    }

    /// As the app's access for Google, but the saved sign-in is renewed at a token endpoint that
    /// cannot be reached.
    fn renewal_offline<'a>(_: &'a AppState, _: &'a Runtime, _: &'a CalendarAccount) -> BoxFuture<'a, Result<Reach>> {
        Box::pin(async move {
            let config = crate::oauth::Config { token_url: "http://127.0.0.1:9/token".into(), ..crate::oauth::Config::google("client-123".into(), "made-up".into()) };
            let tokens = crate::oauth::calendar_token(&config, "made-up-refresh").await?;
            Ok(Reach { source: Source::Google, base: String::new(), token: tokens.access_token })
        })
    }

    #[tokio::test]
    async fn offline_while_renewing_the_token_says_so() {
        let (base, server) = serve(vec![]).await;
        let (state, calendar, event) = google(&base, false);
        let runtime = Runtime::default();
        assert_eq!(update(&state, &runtime, renewal_offline, (event, &draft(calendar, "Moved"), WriteScope::This), NOW).await.err().unwrap().0, OFFLINE);
        assert_eq!(create(&state, &runtime, renewal_offline, &draft(calendar, "New"), NOW).await.err().unwrap().0, OFFLINE);
        assert!(server.await.unwrap().is_empty());
        assert_eq!(titles(&state), ["Made-up dentist"]);
    }

    #[tokio::test]
    async fn the_opened_event_counts_only_for_the_same_source_and_calendar() {
        let (base, _server) = serve(vec![]).await;
        let (state, _, event) = google(&base, false);
        let runtime = Runtime::default();
        opened(&state, &runtime, event);
        state.conn().execute("UPDATE events SET etag = '\"e2\"' WHERE id = ?1", [event]).unwrap();
        assert_eq!(writable(&state, &runtime, event).unwrap().target.etag.as_deref(), Some("\"e1\""), "as opened");
        // Connected again through another provider: the details shown are of another event.
        db::enable_calendar(&state.conn(), 1, CalendarSource::Microsoft, Some(&base)).unwrap();
        assert_eq!(writable(&state, &runtime, event).unwrap().target.etag.as_deref(), Some("\"e2\""));
        assert!(runtime.opened.lock().unwrap().is_none(), "dropped");
        // The calendar's provider id changed under the same calendar id.
        db::enable_calendar(&state.conn(), 1, CalendarSource::Google, Some(&base)).unwrap();
        opened(&state, &runtime, event);
        state.conn().execute("UPDATE calendars SET remote_id = 'cal-other'", []).unwrap();
        assert_eq!(writable(&state, &runtime, event).unwrap().target.calendar_remote, "cal-other");
        assert!(runtime.opened.lock().unwrap().is_none());
        // Switching Calendar off forgets it.
        opened(&state, &runtime, event);
        crate::calendar::connect::disconnect(&state, &runtime, 1).unwrap();
        assert!(runtime.opened.lock().unwrap().is_none());
    }

    /// A Google stand-in that answers connections at the same time: the first window read waits
    /// for `gate` and sends the event as it was before the write ("v1"); later ones send "v2".
    async fn google_meanwhile(gate: tokio::sync::oneshot::Receiver<()>, asked: Arc<tokio::sync::Notify>) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let gate = Arc::new(tokio::sync::Mutex::new(Some(gate)));
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let (gate, reads, asked) = (gate.clone(), reads.clone(), asked.clone());
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                        let mut buffer = [0u8; 4096];
                        let n = stream.read(&mut buffer).await.unwrap();
                        request.extend_from_slice(&buffer[..n]);
                    }
                    let head = String::from_utf8_lossy(&request).to_string();
                    let body = if head.contains("calendarList") {
                        LIST.to_string()
                    } else if head.starts_with("GET /calendars/cal-1/events?") {
                        if reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                            asked.notify_one();
                            let gate = gate.lock().await.take().unwrap();
                            gate.await.unwrap();
                            events("v1")
                        } else {
                            events("v2")
                        }
                    } else if head.starts_with("GET /calendars/cal-1/events/ev-1") {
                        r#"{"id":"ev-1","etag":"\"e1\"","summary":"v1"}"#.to_string()
                    } else {
                        "{}".to_string()
                    };
                    let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    let _ = stream.write_all(reply.as_bytes()).await;
                });
            }
        });
        base
    }

    #[tokio::test]
    async fn a_round_that_ends_after_a_write_is_followed_by_another() {
        let (release, gate) = tokio::sync::oneshot::channel();
        let asked = Arc::new(tokio::sync::Notify::new());
        let base = google_meanwhile(gate, asked.clone()).await;
        let (state, calendar, event) = google(&base, false);
        let runtime = Runtime::default();
        let wake = task_waker(&runtime);
        // A round reads the window; while its answer is on the way, the user saves "v2".
        let round = super::super::sync::refresh(&state, &runtime, 1, google_access, NOW);
        let save = async {
            asked.notified().await;
            update(&state, &runtime, google_access, (event, &draft(calendar, "v2"), WriteScope::This), NOW).await.unwrap();
            assert_eq!(titles(&state), ["v2"]);
            release.send(()).unwrap();
        };
        let (finished, ()) = tokio::join!(round, save);
        finished.unwrap();
        assert_eq!(titles(&state), ["v1"], "the round stored what it read before the write");
        // The task was woken by the write, so it runs another round once this one ends.
        assert!(woken(&wake).await);
        super::super::sync::refresh(&state, &runtime, 1, google_access, NOW).await.unwrap();
        assert_eq!(titles(&state), ["v2"]);
    }
}
