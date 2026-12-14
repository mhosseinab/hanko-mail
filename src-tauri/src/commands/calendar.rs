//! The commands that read calendars and their events, and choose which calendars are shown.
//! What is read and written lives in `db/calendar.rs`.

use tauri::State;

use crate::db;
use crate::error::Result;
use crate::model::{CalendarEvent, CalendarInfo};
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
}
