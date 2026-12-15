//! The commands that read calendars and their events, choose which calendars are shown, answer
//! invitations, and create, change and delete events.
//! What is read and written lives in `db/calendar.rs`.

use rusqlite::Connection;
use tauri::{AppHandle, Manager, State};

use crate::calendar::write::{self, NOT_CONNECTED};
use crate::calendar::{connect, sync, task, Runtime};
use crate::db;
use crate::error::{Error, Result};
use crate::events::Events;
use crate::model::{CalendarAccount, CalendarEvent, CalendarInfo, EventDraft, EventResponse, WriteScope};
use crate::parse;
use crate::state::AppState;

#[tauri::command]
pub async fn list_calendars(state: State<'_, AppState>) -> Result<Vec<CalendarInfo>> {
    state.read(db::calendars).await
}

/// The instances of shown calendars that overlap [from_utc, to_utc). All-day ones come widened
/// by a day on each side; the interface keeps the days it shows. They come without their
/// descriptions, which only `get_event` gives, sanitised.
#[tauri::command]
pub async fn list_events(state: State<'_, AppState>, from_utc: i64, to_utc: i64) -> Result<Vec<CalendarEvent>> {
    state.read(move |conn| listed_events(conn, from_utc, to_utc)).await
}

fn listed_events(conn: &Connection, from_utc: i64, to_utc: i64) -> Result<Vec<CalendarEvent>> {
    let mut events = db::events_between(conn, from_utc, to_utc)?;
    for event in &mut events {
        event.description.clear();
    }
    Ok(events)
}

/// One event with its guests, organizer first. An HTML description comes sanitised as mail is;
/// the interface still blocks its remote images and checks its links. The edit form opens from
/// these details, so a later change starts from the event as they show it.
#[tauri::command]
pub async fn get_event(state: State<'_, AppState>, runtime: State<'_, Runtime>, event_id: i64) -> Result<CalendarEvent> {
    let event = details(state.read(move |conn| db::event(conn, event_id)).await?)?;
    write::opened(&state, &runtime, event_id).await;
    Ok(event)
}

/// The cached event `found`, its description sanitised.
fn details(found: Option<CalendarEvent>) -> Result<CalendarEvent> {
    let mut event = found.ok_or_else(|| Error("This event is no longer in the calendar.".into()))?;
    if event.description_is_html {
        event.description = parse::sanitize_html(&event.description);
    }
    Ok(event)
}

/// Answer an invitation: Yes, Maybe or No; a read-only calendar is refused. With Calendar on for
/// the account, the answer goes to the provider first, which tells the organizer; then it is
/// recorded in the cache and the calendar is read again ("calendar-changed"). Offline it fails
/// with "You're offline. Nothing was changed." Without Calendar on, it is recorded in the cache
/// only, on the event and on the account's own row among its guests.
#[tauri::command]
pub async fn respond_to_event(app: AppHandle, state: State<'_, AppState>, runtime: State<'_, Runtime>, event_id: i64, response: EventResponse) -> Result<()> {
    if !write::connected(&state, event_id).await? {
        return state.write(move |conn| db::respond(conn, event_id, response)).await;
    }
    let account = write::respond(&state, &runtime, sync::live, (event_id, response), crate::now()).await?;
    written(&app, &runtime, account);
    Ok(())
}

/// A write went through: the interface reads the account's calendars again, and reminders are
/// picked anew.
fn written(app: &AppHandle, runtime: &Runtime, account_id: i64) {
    Events::new(app).calendar_changed(account_id);
    runtime.reminders_wake.notify_one();
}

/// Create an event from the dialog's draft. The draft is checked first: the times (the end after
/// the start; an all-day end exclusive), the guests' addresses, the video link, and a calendar that
/// is writable and, with guests, can invite. A write on an account whose Calendar is not connected
/// fails with "Calendar is not connected" and changes nothing. Otherwise it goes to the provider
/// at once, and then that calendar is read again ("calendar-changed"); offline it fails with
/// "You're offline. Nothing was changed." and nothing is queued.
#[tauri::command]
pub async fn create_event(app: AppHandle, state: State<'_, AppState>, runtime: State<'_, Runtime>, draft: EventDraft) -> Result<()> {
    let checked = draft.clone();
    state.read(move |conn| check_create(conn, &checked)).await?;
    let account = write::create(&state, &runtime, sync::live, &draft, crate::now()).await?;
    written(&app, &runtime, account);
    Ok(())
}

/// Change an event, this instance or its whole series, to the draft; checked and answered as
/// `create_event`. The event stays in its calendar. The change starts from the event as its
/// details showed it, so one changed meanwhile is refused, not moved back.
#[tauri::command]
pub async fn update_event(app: AppHandle, state: State<'_, AppState>, runtime: State<'_, Runtime>, event_id: i64, draft: EventDraft, scope: WriteScope) -> Result<()> {
    let checked = draft.clone();
    state.read(move |conn| check_update(conn, event_id, &checked, scope)).await?;
    let account = write::update(&state, &runtime, sync::live, (event_id, &draft, scope), crate::now()).await?;
    written(&app, &runtime, account);
    Ok(())
}

/// Delete an event, this instance or its whole series; a read-only calendar is refused. Answered as
/// `create_event`.
#[tauri::command]
pub async fn delete_event(app: AppHandle, state: State<'_, AppState>, runtime: State<'_, Runtime>, event_id: i64, scope: WriteScope) -> Result<()> {
    state.read(move |conn| check_delete(conn, event_id, scope)).await?;
    let account = write::delete(&state, &runtime, sync::live, (event_id, scope), crate::now()).await?;
    written(&app, &runtime, account);
    Ok(())
}

/// The checks before a create: the draft, and Calendar on for its account.
fn check_create(conn: &Connection, draft: &EventDraft) -> Result<()> {
    let calendar = check_draft(conn, draft)?;
    connected(conn, calendar.account_id)
}

fn check_update(conn: &Connection, event_id: i64, draft: &EventDraft, scope: WriteScope) -> Result<()> {
    let current = writable_event(conn, event_id, scope)?;
    let target = check_draft(conn, draft)?;
    if target.account_id != current.account_id {
        return Err(Error("An event cannot move to another account's calendar.".into()));
    }
    connected(conn, current.account_id)
}

fn check_delete(conn: &Connection, event_id: i64, scope: WriteScope) -> Result<()> {
    let calendar = writable_event(conn, event_id, scope)?;
    connected(conn, calendar.account_id)
}

/// A write goes ahead only for an account with Calendar on.
fn connected(conn: &rusqlite::Connection, account_id: i64) -> Result<()> {
    match db::calendar_account(conn, account_id)? {
        Some(_) => Ok(()),
        None => Err(Error(NOT_CONNECTED.into())),
    }
}

/// The calendar of a cached event that may be changed in `scope`.
fn writable_event(conn: &rusqlite::Connection, event_id: i64, scope: WriteScope) -> Result<CalendarInfo> {
    let event = db::event(conn, event_id)?.ok_or_else(|| Error("This event is no longer in the calendar.".into()))?;
    let calendar = writable_calendar(conn, event.calendar_id)?;
    if scope == WriteScope::Series && event.series_id.is_none() {
        return Err(Error("This event does not repeat.".into()));
    }
    Ok(calendar)
}

fn writable_calendar(conn: &rusqlite::Connection, calendar_id: i64) -> Result<CalendarInfo> {
    let found = db::calendars(conn)?.into_iter().find(|c| c.id == calendar_id);
    let calendar = found.ok_or_else(|| Error("This calendar is no longer here.".into()))?;
    if calendar.read_only {
        return Err(Error("This calendar is read-only.".into()));
    }
    Ok(calendar)
}

/// The draft's calendar, once the draft may be written to it.
fn check_draft(conn: &rusqlite::Connection, draft: &EventDraft) -> Result<CalendarInfo> {
    let calendar = writable_calendar(conn, draft.calendar_id)?;
    let order = match (draft.start_utc, draft.end_utc, day_of(&draft.start_date), day_of(&draft.end_date)) {
        (Some(start), Some(end), None, None) if draft.start_date.is_none() && draft.end_date.is_none() => end.cmp(&start),
        (None, None, Some(start), Some(end)) => end.cmp(&start),
        _ => return Err(Error("Choose when the event starts and ends.".into())),
    };
    if order != std::cmp::Ordering::Greater {
        return Err(Error("The end must be after the start.".into()));
    }
    if draft.guests.iter().any(|g| g.address.trim() != g.address || g.address.parse::<lettre::Address>().is_err()) {
        return Err(Error("A guest's address is not valid.".into()));
    }
    if !draft.guests.is_empty() && !calendar.can_invite {
        return Err(Error("Events in this calendar cannot have guests.".into()));
    }
    if !draft.video_url.is_empty() && !https_link(&draft.video_url) {
        return Err(Error("The video call link must be a secure https link.".into()));
    }
    if matches!(draft.reminder_minutes, Some(crate::model::Reminder::Minutes(m)) if m < 0) {
        return Err(Error("A reminder comes before the start.".into()));
    }
    Ok(calendar)
}

/// A date as YYYY-MM-DD that exists in the calendar.
fn day_of(value: &Option<String>) -> Option<chrono::NaiveDate> {
    value.as_deref().and_then(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").ok())
}

/// An https link with a host and no name or password before it.
fn https_link(value: &str) -> bool {
    reqwest::Url::parse(value).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| !h.is_empty()) && u.username().is_empty() && u.password().is_none())
}

/// Show a calendar's events in the views, or hide them.
#[tauri::command]
pub async fn set_calendar_shown(state: State<'_, AppState>, calendar_id: i64, shown: bool) -> Result<()> {
    state.write(move |conn| db::set_shown(conn, calendar_id, shown)).await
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
pub async fn disconnect_calendar(state: State<'_, AppState>, runtime: State<'_, Runtime>, account_id: i64) -> Result<()> {
    connect::switch_off(&state, &runtime, account_id).await
}

/// Refresh one account's calendars now, or every account's. How it went comes as
/// `calendar-status`.
#[tauri::command]
pub async fn refresh_calendars(app: AppHandle, account_id: Option<i64>) {
    let (state, runtime) = (app.state::<AppState>(), app.state::<Runtime>());
    for missing in task::without_task(&state, &runtime, account_id).await {
        task::spawn(&app, missing);
    }
    runtime.wake(account_id);
}

/// Switch desktop reminders on or off for an account's calendars.
#[tauri::command]
pub async fn set_calendar_reminders(state: State<'_, AppState>, account_id: i64, on: bool) -> Result<()> {
    state.write(move |conn| db::set_calendar_reminders(conn, account_id, on)).await
}

/// The accounts with Calendar switched on, with their stored status.
#[tauri::command]
pub async fn calendar_status(state: State<'_, AppState>) -> Result<Vec<CalendarAccount>> {
    state.read(db::calendar_accounts).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{CalendarRow, EventRow};
    use crate::model::{Attendee, EventDraft, EventResponse, Guest, Repeat, Visibility};

    /// 2027-02-01 00:00 UTC.
    const FEB: i64 = 1_801_440_000;
    const DAY: i64 = 86_400;

    fn state(conn: rusqlite::Connection) -> AppState {
        AppState::new(conn)
    }

    /// The checks and reads of the commands, on the test's own connection.
    fn events_in(state: &AppState, from_utc: i64, to_utc: i64) -> Result<Vec<CalendarEvent>> {
        listed_events(&state.conn(), from_utc, to_utc)
    }

    fn event_in(state: &AppState, event_id: i64) -> Result<CalendarEvent> {
        details(db::event(&state.conn(), event_id)?)
    }

    fn respond(state: &AppState, event_id: i64, response: EventResponse) -> Result<()> {
        db::respond(&mut state.conn(), event_id, response)
    }

    fn create(state: &AppState, draft: &EventDraft) -> Result<()> {
        check_create(&state.conn(), draft)
    }

    fn update(state: &AppState, event_id: i64, draft: &EventDraft, scope: WriteScope) -> Result<()> {
        check_update(&state.conn(), event_id, draft, scope)
    }

    fn delete(state: &AppState, event_id: i64, scope: WriteScope) -> Result<()> {
        check_delete(&state.conn(), event_id, scope)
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

    /// A draft of a one-hour event on 1 February 2027 in `calendar_id`, with made-up guests.
    fn draft(calendar_id: i64) -> EventDraft {
        EventDraft {
            calendar_id,
            title: "Planning".into(),
            start_utc: Some(FEB + 9 * 3600),
            end_utc: Some(FEB + 10 * 3600),
            start_date: None,
            end_date: None,
            zone: "Europe/Berlin".into(),
            repeat: Some(Repeat::None),
            guests: vec![Guest { address: "kim@example.org".into(), name: "Kim".into() }],
            guests_can_invite: Some(true),
            video_url: String::new(),
            location: String::new(),
            reminder_minutes: Some(crate::model::Reminder::Minutes(10)),
            description: Some(String::new()),
            visibility: Some(Visibility::Default),
            busy: true,
        }
    }

    fn calendar_of(state: &AppState, id: i64) -> i64 {
        event_in(state, id).unwrap().calendar_id
    }

    fn refused(result: Result<()>) -> String {
        result.expect_err("refused").0
    }

    #[test]
    fn writes_on_an_account_without_calendar_connected_say_so_after_checking_the_draft() {
        let (state, id) = invited(false);
        let cal = calendar_of(&state, id);
        assert_eq!(refused(create(&state, &draft(cal))), NOT_CONNECTED);
        assert_eq!(refused(update(&state, id, &draft(cal), WriteScope::This)), NOT_CONNECTED);
        assert_eq!(refused(delete(&state, id, WriteScope::This)), NOT_CONNECTED);
        let mut untitled = draft(cal);
        untitled.title = "   ".into();
        assert_eq!(refused(create(&state, &untitled)), NOT_CONNECTED, "no title is allowed: \"(No title)\" is shown");
        assert!(db::calendar_accounts(&state.conn()).unwrap().is_empty(), "nothing is connected by writing");
        assert_eq!(event_in(&state, id).unwrap().title, "Event invite", "the cache is unchanged");
    }

    #[test]
    fn a_draft_must_end_after_it_starts() {
        let (state, id) = invited(false);
        let mut d = draft(calendar_of(&state, id));
        d.end_utc = d.start_utc;
        assert_eq!(refused(create(&state, &d)), "The end must be after the start.");
        d.end_utc = Some(FEB);
        assert_eq!(refused(create(&state, &d)), "The end must be after the start.");
        d.end_utc = None;
        assert_eq!(refused(create(&state, &d)), "Choose when the event starts and ends.");
    }

    #[test]
    fn an_all_day_draft_has_dates_with_an_exclusive_end() {
        let (state, id) = invited(false);
        let mut d = draft(calendar_of(&state, id));
        (d.start_utc, d.end_utc) = (None, None);
        (d.start_date, d.end_date) = (Some("2027-02-01".into()), Some("2027-02-02".into()));
        assert_eq!(refused(create(&state, &d)), NOT_CONNECTED, "one day: the end is the next day");
        d.end_date = Some("2027-02-01".into());
        assert_eq!(refused(create(&state, &d)), "The end must be after the start.");
        d.end_date = Some("2027-02-31".into());
        assert_eq!(refused(create(&state, &d)), "Choose when the event starts and ends.");
        d.start_utc = Some(FEB);
        d.end_date = Some("2027-02-02".into());
        assert_eq!(refused(create(&state, &d)), "Choose when the event starts and ends.", "timed or all day, not both");
    }

    #[test]
    fn a_guest_address_must_be_valid() {
        let (state, id) = invited(false);
        let mut d = draft(calendar_of(&state, id));
        for bad in ["kim", "kim@", "@example.org", "kim example@example.org", ""] {
            d.guests = vec![Guest { address: bad.into(), name: String::new() }];
            assert_eq!(refused(create(&state, &d)), "A guest's address is not valid.", "{bad:?}");
        }
    }

    #[test]
    fn guest_addresses_are_checked_as_the_dialog_checks_them() {
        // The same list as src/lib/calendar/draft.test.ts. The dialog refuses a few the engine
        // would take (a quoted name, a host with no dot); never the other way round.
        let list: serde_json::Value = serde_json::from_str(include_str!("../../tests/fixtures/calendar/guest_addresses.json")).unwrap();
        let (state, id) = invited(false);
        let mut d = draft(calendar_of(&state, id));
        let mut check = |key: &str, expected: &str| {
            for address in list[key].as_array().unwrap() {
                d.guests = vec![Guest { address: address.as_str().unwrap().into(), name: String::new() }];
                assert_eq!(refused(create(&state, &d)), expected, "{key}: {address}");
            }
        };
        check("valid", NOT_CONNECTED);
        check("engineOnly", NOT_CONNECTED);
        check("invalid", "A guest's address is not valid.");
    }

    #[test]
    fn a_video_link_must_be_https_with_no_name_before_the_host() {
        let (state, id) = invited(false);
        let mut d = draft(calendar_of(&state, id));
        for bad in ["http://meet.example.com/a", "javascript:alert(1)", "https://user@meet.example.com/a", "meet"] {
            d.video_url = bad.into();
            assert_eq!(refused(create(&state, &d)), "The video call link must be a secure https link.", "{bad:?}");
        }
        d.video_url = "https://meet.example.com/abc".into();
        assert_eq!(refused(create(&state, &d)), NOT_CONNECTED);
    }

    #[test]
    fn a_negative_reminder_is_refused() {
        use crate::model::Reminder;
        let (state, id) = invited(false);
        let mut d = draft(calendar_of(&state, id));
        d.reminder_minutes = Some(Reminder::Minutes(-5));
        assert_eq!(refused(create(&state, &d)), "A reminder comes before the start.");
        for fine in [Some(Reminder::Minutes(0)), Some(Reminder::None), None] {
            d.reminder_minutes = fine;
            assert_eq!(refused(create(&state, &d)), NOT_CONNECTED, "{fine:?}");
        }
    }

    #[test]
    fn a_read_only_calendar_is_refused() {
        let (state, id) = invited(true);
        let cal = calendar_of(&state, id);
        assert_eq!(refused(create(&state, &draft(cal))), "This calendar is read-only.");
        assert_eq!(refused(update(&state, id, &draft(cal), WriteScope::This)), "This calendar is read-only.");
        assert_eq!(refused(delete(&state, id, WriteScope::This)), "This calendar is read-only.");
        assert_eq!(refused(create(&state, &draft(cal + 100))), "This calendar is no longer here.");
    }

    #[test]
    fn guests_need_a_calendar_that_can_invite() {
        let (state, id) = invited(false);
        let cal = calendar_of(&state, id);
        state.conn().execute("UPDATE calendars SET can_invite = 0 WHERE id = ?1", [cal]).unwrap();
        assert_eq!(refused(create(&state, &draft(cal))), "Events in this calendar cannot have guests.");
        let mut alone = draft(cal);
        alone.guests.clear();
        assert_eq!(refused(create(&state, &alone)), NOT_CONNECTED);
    }

    #[test]
    fn a_series_change_needs_a_repeating_event_and_an_edit_stays_in_its_account() {
        let (state, id) = invited(false);
        let cal = calendar_of(&state, id);
        assert_eq!(refused(update(&state, id, &draft(cal), WriteScope::Series)), "This event does not repeat.");
        assert_eq!(refused(delete(&state, id, WriteScope::Series)), "This event does not repeat.");
        state.conn().execute("UPDATE events SET series_id = 's1' WHERE id = ?1", [id]).unwrap();
        assert_eq!(refused(update(&state, id, &draft(cal), WriteScope::Series)), NOT_CONNECTED);
        assert_eq!(refused(delete(&state, id, WriteScope::Series)), NOT_CONNECTED);
        assert_eq!(refused(update(&state, id + 100, &draft(cal), WriteScope::This)), "This event is no longer in the calendar.");

        let mut conn = state.conn();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (2, 'kim@example.org', 'imap')", []).unwrap();
        let other = CalendarRow { remote_id: "o".into(), name: "Other".into(), color: 2, read_only: false, can_invite: true };
        let other = db::upsert_calendars(&mut conn, 2, &[other]).unwrap()[0];
        drop(conn);
        assert_eq!(refused(update(&state, id, &draft(other), WriteScope::This)), "An event cannot move to another account's calendar.");
    }

    #[test]
    fn an_edit_may_keep_the_description_it_does_not_show() {
        let (state, id) = invited(false);
        let mut d = draft(calendar_of(&state, id));
        d.description = None;
        let wire = serde_json::to_value(&d).unwrap();
        assert!(wire["description"].is_null(), "null on the wire keeps the description");
        let back: EventDraft = serde_json::from_value(wire).unwrap();
        assert_eq!(refused(update(&state, id, &back, WriteScope::This)), NOT_CONNECTED);
    }
}
