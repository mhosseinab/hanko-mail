//! The commands that read calendars and their events, and choose which calendars are shown.
//! What is read and written lives in `db/calendar.rs`.

use tauri::{AppHandle, State};

use crate::calendar::{connect, task, Runtime};
use crate::db;
use crate::error::{Error, Result};
use crate::model::{CalendarAccount, CalendarEvent, CalendarInfo};
use crate::state::AppState;

#[tauri::command]
pub fn list_calendars(state: State<'_, AppState>) -> Result<Vec<CalendarInfo>> {
    db::calendars(&state.conn())
}

/// The instances of shown calendars that overlap [from_utc, to_utc). All-day ones come widened
/// by a day on each side; the interface keeps the days it shows.
#[tauri::command]
pub fn list_events(state: State<'_, AppState>, from_utc: i64, to_utc: i64) -> Result<Vec<CalendarEvent>> {
    events_in(&state, from_utc, to_utc)
}

fn events_in(state: &AppState, from_utc: i64, to_utc: i64) -> Result<Vec<CalendarEvent>> {
    db::events_between(&state.conn(), from_utc, to_utc)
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
}
