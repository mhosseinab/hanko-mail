//! Which accounts have Calendar switched on, and how their calendars last synced.

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error::Result;
use crate::model::{CalendarAccount, CalendarSource};

fn source_text(source: CalendarSource) -> &'static str {
    match source {
        CalendarSource::Google => "google",
        CalendarSource::Microsoft => "microsoft",
        CalendarSource::Caldav => "caldav",
    }
}

fn calendar_account_row(r: &Row) -> rusqlite::Result<CalendarAccount> {
    let source = match r.get::<_, String>(1)?.as_str() {
        "google" => CalendarSource::Google,
        "microsoft" => CalendarSource::Microsoft,
        _ => CalendarSource::Caldav,
    };
    Ok(CalendarAccount {
        account_id: r.get(0)?,
        source,
        server: r.get(2)?,
        last_synced: r.get(3)?,
        error: r.get(4)?,
        reconnect: r.get(5)?,
        reminders: r.get(6)?,
    })
}

const COLUMNS: &str =
    "SELECT account_id, source, server, last_synced, error, reconnect, reminders FROM calendar_accounts";

/// Switch Calendar on for an account, or again: one row, with any error and reconnect cleared.
pub fn enable_calendar(
    conn: &Connection,
    account_id: i64,
    source: CalendarSource,
    server: Option<&str>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO calendar_accounts (account_id, source, server) VALUES (?1, ?2, ?3)
         ON CONFLICT (account_id) DO UPDATE SET
           source = excluded.source, server = excluded.server, error = NULL, reconnect = 0",
        params![account_id, source_text(source), server],
    )?;
    Ok(())
}

/// Switch Calendar off: the account's calendars (their events and attendees follow) and its
/// row go together.
pub fn disable_calendar(conn: &mut Connection, account_id: i64) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM calendars WHERE account_id = ?1", [account_id])?;
    tx.execute("DELETE FROM calendar_accounts WHERE account_id = ?1", [account_id])?;
    tx.commit()?;
    Ok(())
}

/// Every account with Calendar switched on, by account.
pub fn calendar_accounts(conn: &Connection) -> Result<Vec<CalendarAccount>> {
    let mut stmt = conn.prepare(&format!("{COLUMNS} ORDER BY account_id"))?;
    let rows = stmt.query_map([], calendar_account_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The account's row; none when Calendar is off for it.
pub fn calendar_account(conn: &Connection, account_id: i64) -> Result<Option<CalendarAccount>> {
    Ok(conn
        .query_row(&format!("{COLUMNS} WHERE account_id = ?1"), [account_id], calendar_account_row)
        .optional()?)
}

/// How the account's calendars last synced: `synced` (Unix seconds) when the round worked,
/// otherwise the time before stays; `error` for a failure or a notice; `reconnect` when only
/// connecting again helps.
pub fn set_calendar_sync(
    conn: &Connection,
    account_id: i64,
    synced: Option<i64>,
    error: Option<&str>,
    reconnect: bool,
) -> Result<()> {
    conn.execute(
        "UPDATE calendar_accounts SET last_synced = coalesce(?2, last_synced), error = ?3, reconnect = ?4
         WHERE account_id = ?1",
        params![account_id, synced, error, reconnect],
    )?;
    Ok(())
}

/// Switch desktop reminders on or off for an account's calendars. Refused when Calendar is off
/// for the account.
pub fn set_calendar_reminders(conn: &Connection, account_id: i64, on: bool) -> Result<()> {
    let changed = conn.execute(
        "UPDATE calendar_accounts SET reminders = ?2 WHERE account_id = ?1",
        params![account_id, on],
    )?;
    if changed == 0 {
        return Err(crate::error::Error("Calendar is not on for this account.".into()));
    }
    Ok(())
}

/// An instance with a reminder, with what decides whether it shows (`calendar/reminders.rs`).
#[derive(Debug, Clone, PartialEq)]
pub struct ReminderRow {
    pub calendar_id: i64,
    pub instance_key: String,
    pub title: String,
    pub start_utc: Option<i64>,
    /// An all-day instance's first day (YYYY-MM-DD).
    pub start_date: Option<String>,
    pub minutes: i64,
    /// The event has a video call link.
    pub video: bool,
    pub cancelled: bool,
    pub declined: bool,
    /// The calendar is shown in the views.
    pub shown: bool,
    /// Reminders are on for the account.
    pub reminders: bool,
}

/// The instances of accounts with Calendar on whose reminder falls from a minute before `now`
/// to 15 minutes after it. All-day instances come a day early on each side: their reminders
/// count from local midnight, which the caller works out.
pub fn reminder_rows(conn: &Connection, now: i64) -> Result<Vec<ReminderRow>> {
    let mut stmt = conn.prepare(
        "SELECT e.calendar_id, e.instance_key, e.title, e.start_utc, e.start_date, e.reminder_minutes,
           coalesce(e.video_url, '') != '', e.status = 'cancelled', coalesce(e.my_response = 'declined', 0),
           c.shown, a.reminders
         FROM events e JOIN calendars c ON c.id = e.calendar_id
           JOIN calendar_accounts a ON a.account_id = c.account_id
         WHERE e.reminder_minutes >= 0 AND (
           (e.start_utc >= ?1 AND e.start_utc - e.reminder_minutes * 60 <= ?2)
           OR (e.start_date >= date(?1, 'unixepoch', '-1 day')
               AND CAST(strftime('%s', e.start_date) AS INTEGER) - e.reminder_minutes * 60 <= ?2 + 86400))
         ORDER BY e.id",
    )?;
    let rows = stmt.query_map(params![now - 60, now + 15 * 60], |r| {
        Ok(ReminderRow {
            calendar_id: r.get(0)?,
            instance_key: r.get(1)?,
            title: r.get(2)?,
            start_utc: r.get(3)?,
            start_date: r.get(4)?,
            minutes: r.get(5)?,
            video: r.get(6)?,
            cancelled: r.get(7)?,
            declined: r.get(8)?,
            shown: r.get(9)?,
            reminders: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{replace_window, upsert_calendars, CalendarRow, EventRow};
    use crate::model::{Attendee, EventResponse};

    /// 2027-02-01 00:00 UTC.
    const FEB: i64 = 1_801_440_000;

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn two_accounts() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'sam@example.com', 'gmail');
             INSERT INTO accounts (id, address, kind) VALUES (2, 'pat@example.com', 'imap');",
        )
        .unwrap();
        conn
    }

    fn calendar_with_an_event(conn: &mut Connection, account_id: i64) {
        let cal = CalendarRow {
            remote_id: format!("cal-{account_id}"),
            name: "Home".into(),
            color: 1,
            read_only: false,
            can_invite: true,
        };
        let id = upsert_calendars(conn, account_id, &[cal]).unwrap()[0];
        let event = EventRow {
            remote_id: "r".into(),
            instance_key: "k".into(),
            series_id: None,
            title: "Made-up lunch".into(),
            location: String::new(),
            description: String::new(),
            description_is_html: false,
            start_utc: Some(FEB + 3600),
            end_utc: Some(FEB + 7200),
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
            attendees: vec![Attendee {
                address: "kim@example.com".into(),
                name: String::new(),
                response: EventResponse::Accepted,
                organizer: false,
            }],
        };
        replace_window(conn, id, FEB, FEB + 86_400, &[event]).unwrap();
    }

    #[test]
    fn migration_10_adds_calendar_accounts_to_a_version_9_store() {
        let path = std::env::temp_dir().join(format!("hankomail-calendar-accounts-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let key = "cd".repeat(32);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(&format!("PRAGMA key = \"x'{key}'\";")).unwrap();
            for sql in [
                include_str!("../../migrations/0001_initial.sql"),
                include_str!("../../migrations/0002_send_local_categories.sql"),
                include_str!("../../migrations/0003_index_labelled_messages.sql"),
                include_str!("../../migrations/0004_pop3.sql"),
                include_str!("../../migrations/0005_pop3_keep.sql"),
                include_str!("../../migrations/0006_files.sql"),
                include_str!("../../migrations/0008_remove_meaning.sql"),
                include_str!("../../migrations/0009_calendar.sql"),
            ] {
                conn.execute_batch(sql).unwrap();
            }
            conn.execute_batch(
                "INSERT INTO accounts (id, address, kind) VALUES (1, 'pat@example.com', 'imap');
                 INSERT INTO calendars (account_id, remote_id, name) VALUES (1, 'c', 'Home');
                 PRAGMA user_version = 9;",
            )
            .unwrap();
        }
        let conn = crate::store::open(&path, &key).unwrap();
        assert_eq!(crate::store::schema_version(&conn).unwrap(), 21);
        assert_eq!(count(&conn, "SELECT count(*) FROM calendars"), 1);
        assert!(calendar_accounts(&conn).unwrap().is_empty(), "existing accounts stay off");
        assert_eq!(calendar_account(&conn, 1).unwrap(), None);
        drop(conn);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn enabling_twice_keeps_one_row_and_clears_the_error() {
        let conn = two_accounts();
        enable_calendar(&conn, 1, CalendarSource::Google, None).unwrap();
        conn.execute(
            "UPDATE calendar_accounts SET error = 'Offline', reconnect = 1, last_synced = 5, reminders = 0",
            [],
        )
        .unwrap();
        enable_calendar(&conn, 1, CalendarSource::Google, None).unwrap();
        assert_eq!(
            calendar_accounts(&conn).unwrap(),
            vec![CalendarAccount {
                account_id: 1,
                source: CalendarSource::Google,
                server: None,
                last_synced: Some(5),
                error: None,
                reconnect: false,
                reminders: false,
            }]
        );
        enable_calendar(&conn, 2, CalendarSource::Caldav, Some("https://dav.example.com/home/")).unwrap();
        let second = calendar_account(&conn, 2).unwrap().unwrap();
        assert_eq!(second.source, CalendarSource::Caldav);
        assert_eq!(second.server.as_deref(), Some("https://dav.example.com/home/"));
        assert!(second.reminders, "reminders are on by default");
        assert_eq!(calendar_accounts(&conn).unwrap().len(), 2);
    }

    #[test]
    fn disabling_removes_that_accounts_calendars_and_events_only() {
        let mut conn = two_accounts();
        calendar_with_an_event(&mut conn, 1);
        calendar_with_an_event(&mut conn, 2);
        enable_calendar(&conn, 1, CalendarSource::Google, None).unwrap();
        enable_calendar(&conn, 2, CalendarSource::Microsoft, None).unwrap();
        disable_calendar(&mut conn, 1).unwrap();
        assert_eq!(calendar_account(&conn, 1).unwrap(), None);
        assert_eq!(calendar_account(&conn, 2).unwrap().unwrap().source, CalendarSource::Microsoft);
        assert_eq!(count(&conn, "SELECT count(*) FROM calendars WHERE account_id = 1"), 0);
        assert_eq!(count(&conn, "SELECT count(*) FROM calendars WHERE account_id = 2"), 1);
        assert_eq!(count(&conn, "SELECT count(*) FROM events"), 1);
        assert_eq!(count(&conn, "SELECT count(*) FROM attendees"), 1);
        assert_eq!(count(&conn, "SELECT count(*) FROM accounts"), 2, "the account stays");
    }

    #[test]
    fn removing_the_account_removes_its_calendar_switch() {
        let conn = two_accounts();
        enable_calendar(&conn, 1, CalendarSource::Google, None).unwrap();
        enable_calendar(&conn, 2, CalendarSource::Microsoft, None).unwrap();
        crate::db::delete_account(&conn, 1).unwrap();
        assert_eq!(
            calendar_accounts(&conn).unwrap().iter().map(|a| a.account_id).collect::<Vec<_>>(),
            vec![2]
        );
    }

    #[test]
    fn the_source_check_rejects_an_unknown_source() {
        let conn = two_accounts();
        assert!(conn
            .execute("INSERT INTO calendar_accounts (account_id, source) VALUES (1, 'exchange')", [])
            .is_err());
        assert!(conn
            .execute("INSERT INTO calendar_accounts (account_id, source) VALUES (1, 'google')", [])
            .is_ok());
    }

    #[test]
    fn reminders_switch_per_account_and_only_where_calendar_is_on() {
        let conn = two_accounts();
        enable_calendar(&conn, 1, CalendarSource::Google, None).unwrap();
        enable_calendar(&conn, 2, CalendarSource::Microsoft, None).unwrap();
        set_calendar_reminders(&conn, 1, false).unwrap();
        assert!(!calendar_account(&conn, 1).unwrap().unwrap().reminders);
        assert!(calendar_account(&conn, 2).unwrap().unwrap().reminders, "the other account keeps its own");
        set_calendar_reminders(&conn, 1, true).unwrap();
        assert!(calendar_account(&conn, 1).unwrap().unwrap().reminders);
        let mut conn = conn;
        disable_calendar(&mut conn, 2).unwrap();
        assert!(set_calendar_reminders(&conn, 2, true).is_err(), "Calendar is off for it");
        assert_eq!(calendar_account(&conn, 2).unwrap(), None);
    }

    #[test]
    fn reminder_rows_carry_what_the_reminder_rules_need() {
        let mut conn = two_accounts();
        calendar_with_an_event(&mut conn, 1);
        enable_calendar(&conn, 1, CalendarSource::Google, None).unwrap();
        // No reminder minutes: nothing to remind of.
        assert!(reminder_rows(&conn, FEB).unwrap().is_empty());
        conn.execute_batch(
            "UPDATE events SET reminder_minutes = 10, status = 'cancelled', my_response = 'declined',
               video_url = 'https://meet.example.com/abc';
             UPDATE calendars SET shown = 0;
             UPDATE calendar_accounts SET reminders = 0;",
        )
        .unwrap();
        let rows = reminder_rows(&conn, FEB + 3000).unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!((row.instance_key.as_str(), row.title.as_str()), ("k", "Made-up lunch"));
        assert_eq!((row.start_utc, row.start_date.as_deref(), row.minutes), (Some(FEB + 3600), None, 10));
        assert!(row.video && row.cancelled && row.declined && !row.shown && !row.reminders);
        // Long started, or not near yet: left out.
        assert!(reminder_rows(&conn, FEB + 3600 + 61).unwrap().is_empty());
        assert!(reminder_rows(&conn, FEB - 3600).unwrap().is_empty());
        // An account with Calendar off has no rows.
        disable_calendar(&mut conn, 1).unwrap();
        assert!(reminder_rows(&conn, FEB + 3000).unwrap().is_empty());
    }

    #[test]
    fn all_day_reminder_rows_come_with_their_date() {
        let mut conn = two_accounts();
        calendar_with_an_event(&mut conn, 2);
        enable_calendar(&conn, 2, CalendarSource::Caldav, None).unwrap();
        conn.execute(
            "UPDATE events SET start_utc = NULL, end_utc = NULL, start_date = '2027-02-02',
               end_date = '2027-02-03', reminder_minutes = 0",
            [],
        )
        .unwrap();
        let rows = reminder_rows(&conn, FEB + 86_400 - 600).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].start_utc, rows[0].start_date.as_deref()), (None, Some("2027-02-02")));
        assert!(!rows[0].video && !rows[0].cancelled && !rows[0].declined && rows[0].shown && rows[0].reminders);
        assert!(reminder_rows(&conn, FEB + 4 * 86_400).unwrap().is_empty(), "days ago");
    }
}
