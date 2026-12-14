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
    fn migration_7_adds_calendar_accounts_to_a_version_6_store() {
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
                include_str!("../../migrations/0006_calendar.sql"),
            ] {
                conn.execute_batch(sql).unwrap();
            }
            conn.execute_batch(
                "INSERT INTO accounts (id, address, kind) VALUES (1, 'pat@example.com', 'imap');
                 INSERT INTO calendars (account_id, remote_id, name) VALUES (1, 'c', 'Home');
                 PRAGMA user_version = 6;",
            )
            .unwrap();
        }
        let conn = crate::store::open(&path, &key).unwrap();
        assert_eq!(crate::store::schema_version(&conn).unwrap(), 7);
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
}
