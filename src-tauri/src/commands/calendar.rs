//! The commands that read calendars and their events, choose which calendars are shown, and
//! answer invitations.
//! What is read and written lives in `db/calendar.rs`.

use tauri::{AppHandle, State};

use crate::calendar::{connect, task, Runtime};
use crate::db;
use crate::error::{Error, Result};
use crate::model::{CalendarAccount, CalendarEvent, CalendarInfo, EventResponse};
use crate::parse;
use crate::state::AppState;

#[tauri::command]
pub fn list_calendars(state: State<'_, AppState>) -> Result<Vec<CalendarInfo>> {
    db::calendars(&state.conn())
}

/// The instances of shown calendars that overlap [from_utc, to_utc). All-day ones come widened
/// by a day on each side; the interface keeps the days it shows. They come without their
/// descriptions, which only `get_event` gives, sanitised.
#[tauri::command]
pub fn list_events(state: State<'_, AppState>, from_utc: i64, to_utc: i64) -> Result<Vec<CalendarEvent>> {
    events_in(&state, from_utc, to_utc)
}

fn events_in(state: &AppState, from_utc: i64, to_utc: i64) -> Result<Vec<CalendarEvent>> {
    let mut events = db::events_between(&state.conn(), from_utc, to_utc)?;
    for event in &mut events {
        event.description.clear();
    }
    Ok(events)
}

/// One event with its guests, organizer first. An HTML description comes sanitised as mail is;
/// the interface still blocks its remote images and checks its links.
#[tauri::command]
pub fn get_event(state: State<'_, AppState>, event_id: i64) -> Result<CalendarEvent> {
    event_in(&state, event_id)
}

fn event_in(state: &AppState, event_id: i64) -> Result<CalendarEvent> {
    let found = db::event(&state.conn(), event_id)?;
    let mut event = found.ok_or_else(|| Error("This event is no longer in the calendar.".into()))?;
    if event.description_is_html {
        event.description = parse::sanitize_html(&event.description);
    }
    Ok(event)
}

/// Answer an invitation: Yes, Maybe or No. The answer is recorded in the cache, on the event and
/// on the account's own row among its guests; a read-only calendar is refused. Contract: S15B
/// sends it to the provider.
#[tauri::command]
pub fn respond_to_event(state: State<'_, AppState>, event_id: i64, response: EventResponse) -> Result<()> {
    respond(&state, event_id, response)
}

fn respond(state: &AppState, event_id: i64, response: EventResponse) -> Result<()> {
    db::respond(&mut state.conn(), event_id, response)
}

/// Show a calendar's events in the views, or hide them.
#[tauri::command]
pub fn set_calendar_shown(state: State<'_, AppState>, calendar_id: i64, shown: bool) -> Result<()> {
    db::set_shown(&state.conn(), calendar_id, shown)
}

/// Switch Calendar on for an account: the provider's calendar consent in the browser.
#[tauri::command]
pub async fn connect_calendar(
    app: AppHandle,
    state: State<'_, AppState>,
    runtime: State<'_, Runtime>,
    account_id: i64,
    server: Option<String>,
    request_id: String,
) -> Result<CalendarAccount> {
    use tauri_plugin_opener::OpenerExt;
    let handle = app.clone();
    let open = move |url: String| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| Error(format!("Could not open the browser: {e}")))
    };
    let account = connect::connect(&state, &runtime, account_id, server, request_id, &open).await?;
    task::spawn(&handle, account_id);
    Ok(account)
}

/// Switch Calendar off for an account. Its mail and its sign-in stay.
#[tauri::command]
pub fn disconnect_calendar(state: State<'_, AppState>, runtime: State<'_, Runtime>, account_id: i64) -> Result<()> {
    connect::disconnect(&state, &runtime, account_id)
}

/// Refresh one account's calendars now, or every account's. How it went comes as
/// `calendar-status`.
#[tauri::command]
pub fn refresh_calendars(app: AppHandle, state: State<'_, AppState>, runtime: State<'_, Runtime>, account_id: Option<i64>) {
    for missing in task::without_task(&state, &runtime, account_id) {
        task::spawn(&app, missing);
    }
    runtime.wake(account_id);
}

/// The accounts with Calendar switched on, with their stored status.
#[tauri::command]
pub fn calendar_status(state: State<'_, AppState>) -> Result<Vec<CalendarAccount>> {
    db::calendar_accounts(&state.conn())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::db::{CalendarRow, EventRow};
    use crate::model::{Attendee, EventResponse};

    /// 2027-02-01 00:00 UTC.
    const FEB: i64 = 1_801_440_000;
    const DAY: i64 = 86_400;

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

    fn row(key: &str, start: i64) -> EventRow {
        EventRow {
            remote_id: format!("r-{key}"),
            instance_key: key.into(),
            series_id: None,
            title: format!("Event {key}"),
            location: String::new(),
            description: String::new(),
            description_is_html: false,
            start_utc: Some(start),
            end_utc: Some(start + 1800),
            start_date: None,
            end_date: None,
            zone: None,
            status: "confirmed".into(),
            busy: true,
            private: false,
            organizer: "sam@example.com".into(),
            my_response: None,
            video_url: None,
            reminder_minutes: None,
            etag: "e".into(),
            attendees: vec![],
        }
    }

    #[test]
    fn list_events_returns_the_stored_instances_in_the_range() {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'sam@example.com', 'imap')", []).unwrap();
        let cal = CalendarRow { remote_id: "c".into(), name: "Home".into(), color: 1, read_only: false, can_invite: true };
        let ids = db::upsert_calendars(&mut conn, 1, &[cal]).unwrap();
        let rows = [row("before", FEB - 2 * DAY), row("inside", FEB + DAY), row("after", FEB + 9 * DAY)];
        db::replace_window(&mut conn, ids[0], FEB - 30 * DAY, FEB + 30 * DAY, &rows).unwrap();
        let state = state(conn);

        let found = events_in(&state, FEB, FEB + 7 * DAY).unwrap();
        assert_eq!(found.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["Event inside"]);
        assert_eq!(found[0].calendar_id, ids[0]);

        db::set_shown(&state.conn(), ids[0], false).unwrap();
        assert!(events_in(&state, FEB, FEB + 7 * DAY).unwrap().is_empty(), "a hidden calendar lists nothing");
    }

    #[test]
    fn disconnect_keeps_the_mail_token_and_drops_the_calendar_token() {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'sam@example.com', 'gmail')", []).unwrap();
        let cal = CalendarRow { remote_id: "c".into(), name: "Home".into(), color: 1, read_only: false, can_invite: true };
        let ids = db::upsert_calendars(&mut conn, 1, &[cal]).unwrap();
        db::replace_window(&mut conn, ids[0], FEB - DAY, FEB + DAY, &[row("a", FEB)]).unwrap();
        db::enable_calendar(&conn, 1, crate::model::CalendarSource::Google, None).unwrap();
        let state = state(conn);
        let runtime = Runtime::default();
        let later = crate::now() + 3600;
        state.tokens.lock().unwrap().insert(1, ("mail-access".into(), later));
        state.graph_tokens.lock().unwrap().insert(1, ("graph-access".into(), later));
        runtime.tokens.lock().unwrap().insert(1, ("calendar-access".into(), later));

        connect::disconnect(&state, &runtime, 1).unwrap();
        assert!(runtime.tokens.lock().unwrap().is_empty());
        assert_eq!(state.tokens.lock().unwrap().get(&1).unwrap().0, "mail-access");
        assert_eq!(state.graph_tokens.lock().unwrap().get(&1).unwrap().0, "graph-access");
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty());
        assert!(db::calendars(&state.conn()).unwrap().is_empty());
        assert!(events_in(&state, FEB - DAY, FEB + DAY).unwrap().is_empty());
        assert!(db::account_exists(&state.conn(), 1).unwrap(), "the mail account stays");
    }

    #[test]
    fn calendar_status_lists_connected_accounts() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'sam@example.com', 'gmail');
             INSERT INTO accounts (id, address, kind) VALUES (2, 'kim@example.com', 'imap');
             INSERT INTO accounts (id, address, kind) VALUES (3, 'pat@example.com', 'imap');",
        )
        .unwrap();
        db::enable_calendar(&conn, 3, crate::model::CalendarSource::Microsoft, None).unwrap();
        db::enable_calendar(&conn, 1, crate::model::CalendarSource::Google, None).unwrap();
        let state = state(conn);
        let listed = db::calendar_accounts(&state.conn()).unwrap();
        assert_eq!(listed.iter().map(|a| a.account_id).collect::<Vec<_>>(), vec![1, 3]);
        assert_eq!(listed[1].source, crate::model::CalendarSource::Microsoft);
        assert!(!listed[0].reconnect && listed[0].error.is_none() && listed[0].reminders);
    }

    /// An account without a `calendar_accounts` row (Calendar never switched on), with one
    /// invitation from made-up people in a calendar of `read_only`.
    fn invited(read_only: bool) -> (AppState, i64) {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'Sam@Example.com', 'imap')", []).unwrap();
        let cal = CalendarRow { remote_id: "c".into(), name: "Home".into(), color: 1, read_only, can_invite: true };
        let ids = db::upsert_calendars(&mut conn, 1, &[cal]).unwrap();
        let mut invite = row("invite", FEB);
        invite.organizer = "kim@example.org".into();
        invite.my_response = Some(EventResponse::NeedsAction);
        invite.attendees = vec![
            Attendee { address: "kim@example.org".into(), name: "Kim".into(), response: EventResponse::Accepted, organizer: true },
            Attendee { address: "sam@example.com".into(), name: "Sam".into(), response: EventResponse::NeedsAction, organizer: false },
        ];
        db::replace_window(&mut conn, ids[0], FEB - DAY, FEB + DAY, &[invite]).unwrap();
        let state = state(conn);
        let id = events_in(&state, FEB - DAY, FEB + DAY).unwrap()[0].id;
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty(), "no calendar_accounts row");
        (state, id)
    }

    #[test]
    fn get_event_gives_the_guests_and_a_sanitised_html_description() {
        let (state, id) = invited(false);
        let hostile = "<p>Agenda</p><script>alert(1)</script><img src=\"https://pixel.example.net/t.gif\" onerror=\"alert(2)\"><a href=\"javascript:alert(3)\">Open</a>";
        state.conn().execute("UPDATE events SET description = ?1, description_is_html = 1 WHERE id = ?2", rusqlite::params![hostile, id]).unwrap();
        let event = event_in(&state, id).unwrap();
        assert_eq!(event.attendees.len(), 2);
        assert!(event.attendees[0].organizer);
        assert!(event.description.contains("<p>Agenda</p>"));
        for gone in ["<script", "alert(1)", "onerror", "javascript:"] {
            assert!(!event.description.contains(gone), "{gone} is removed");
        }
    }

    #[test]
    fn get_event_keeps_a_plain_text_description_as_it_is() {
        let (state, id) = invited(false);
        let text = "Line one\nLine two <not a tag> & more";
        state.conn().execute("UPDATE events SET description = ?1 WHERE id = ?2", rusqlite::params![text, id]).unwrap();
        assert_eq!(event_in(&state, id).unwrap().description, text);
        assert!(event_in(&state, id + 100).is_err(), "an event no longer cached is an error");
    }

    #[test]
    fn respond_without_calendar_connected_records_the_answer_in_the_cache_only() {
        let (state, id) = invited(false);
        respond(&state, id, EventResponse::Declined).unwrap();
        let event = event_in(&state, id).unwrap();
        assert_eq!(event.my_response, Some(EventResponse::Declined));
        assert_eq!(event.attendees[1].response, EventResponse::Declined, "the account's own guest row follows");
        assert_eq!(event.attendees[0].response, EventResponse::Accepted, "other guests stay");
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty(), "nothing is connected by answering");
        respond(&state, id, EventResponse::Tentative).unwrap();
        assert_eq!(event_in(&state, id).unwrap().my_response, Some(EventResponse::Tentative));
    }

    #[test]
    fn respond_refuses_a_read_only_calendar_an_uninvited_event_and_no_answer() {
        let (state, id) = invited(true);
        assert!(respond(&state, id, EventResponse::Accepted).is_err());
        assert_eq!(event_in(&state, id).unwrap().my_response, Some(EventResponse::NeedsAction));

        let (state, id) = invited(false);
        assert!(respond(&state, id, EventResponse::NeedsAction).is_err(), "only Yes, Maybe or No");
        state.conn().execute("UPDATE events SET my_response = NULL WHERE id = ?1", [id]).unwrap();
        assert!(respond(&state, id, EventResponse::Accepted).is_err(), "not invited");
        assert!(respond(&state, id + 100, EventResponse::Accepted).is_err(), "not cached");
    }

    #[test]
    fn list_events_carries_no_description_so_no_raw_html() {
        let (state, id) = invited(false);
        let hostile = "<iframe src=\"https://frame.example.net/\"></iframe><object data=\"x\"></object><form action=\"https://post.example.net/\"></form><meta http-equiv=\"refresh\" content=\"0\">";
        state.conn().execute("UPDATE events SET description = ?1, description_is_html = 1 WHERE id = ?2", rusqlite::params![hostile, id]).unwrap();
        let listed = events_in(&state, FEB - DAY, FEB + DAY).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].description, "", "the list leaves the description out");
        let detail = event_in(&state, id).unwrap();
        for gone in ["<iframe", "<object", "<form", "<meta"] {
            assert!(!detail.description.contains(gone), "{gone} is removed from the details too");
        }
    }
}
