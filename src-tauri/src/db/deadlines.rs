//! Deadlines: "this needs doing by then", set on a message and kept on this computer.

use chrono::{Local, TimeZone};
use rusqlite::{params, Connection};
use serde::Serialize;

use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Deadline {
    pub id: i64,
    pub due_at: i64,
}

/// Set (or with `None` clear) the deadline of each message. A deadline that moves is announced
/// again; choosing the one already set changes nothing.
pub fn set_deadline(conn: &Connection, ids: &[i64], due_at: Option<i64>) -> Result<()> {
    for id in ids {
        match due_at {
            Some(at) => conn.execute(
                "INSERT INTO deadlines (message_id, due_at) VALUES (?1, ?2)
                 ON CONFLICT (message_id) DO UPDATE SET due_at = excluded.due_at,
                   notified = CASE WHEN deadlines.due_at = excluded.due_at THEN deadlines.notified ELSE 0 END",
                params![id, at],
            )?,
            None => conn.execute("DELETE FROM deadlines WHERE message_id = ?1", [id])?,
        };
    }
    Ok(())
}

/// When a deadline's notice goes: 09:00 local time on the day it is due, or at the deadline
/// itself when that is earlier in the morning.
pub fn notice_time(due_at: i64) -> i64 {
    let Some(due) = Local.timestamp_opt(due_at, 0).single() else { return due_at };
    let nine = due.date_naive().and_hms_opt(9, 0, 0).and_then(|t| Local.from_local_datetime(&t).earliest());
    nine.map_or(due_at, |t| t.timestamp().min(due_at))
}

/// Every deadline, soonest first, as the Due view lists them: mail in Trash or Junk is left out.
pub fn list_deadlines(conn: &Connection) -> Result<Vec<Deadline>> {
    let mut stmt = conn.prepare("SELECT d.message_id, d.due_at FROM deadlines d WHERE NOT EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id
           WHERE mf.message_id = d.message_id AND f.role IN ('trash', 'junk')) ORDER BY d.due_at")?;
    let rows = stmt.query_map([], |r| Ok(Deadline { id: r.get(0)?, due_at: r.get(1)? }))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Deadlines not yet announced whose notice time `remind_at(due_at)` has come: marked as
/// announced, and returned (account, subject).
pub fn announce_deadlines(conn: &Connection, now: i64, remind_at: impl Fn(i64) -> i64) -> Result<Vec<(i64, String)>> {
    let mut stmt = conn.prepare("SELECT d.message_id, d.due_at, m.account_id, m.subject FROM deadlines d JOIN messages m ON m.id = d.message_id WHERE d.notified = 0
           AND NOT EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = m.id AND f.role IN ('trash', 'junk'))")?;
    let rows: Vec<(i64, i64, i64, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for (id, due, account, subject) in rows {
        if now >= remind_at(due) {
            conn.execute("UPDATE deadlines SET notified = 1 WHERE message_id = ?1", [id])?;
            out.push((account, subject));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, subject, date) VALUES (1, 1, 'Contract', 1), (2, 1, 'Launch', 2);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn the_notice_goes_at_nine_on_the_day_or_at_an_earlier_deadline() {
        let at = |h, m| Local.with_ymd_and_hms(2026, 12, 18, h, m, 0).unwrap().timestamp();
        assert_eq!(notice_time(at(18, 0)), at(9, 0));
        assert_eq!(notice_time(at(8, 30)), at(8, 30));
    }

    #[test]
    fn deadlines_are_set_changed_listed_and_cleared() {
        let conn = store();
        set_deadline(&conn, &[1, 2], Some(900)).unwrap();
        set_deadline(&conn, &[2], Some(500)).unwrap();
        assert_eq!(list_deadlines(&conn).unwrap(), vec![Deadline { id: 2, due_at: 500 }, Deadline { id: 1, due_at: 900 }]);
        set_deadline(&conn, &[2], None).unwrap();
        assert_eq!(list_deadlines(&conn).unwrap().len(), 1);
        conn.execute("DELETE FROM messages WHERE id = 1", []).unwrap();
        assert!(list_deadlines(&conn).unwrap().is_empty());
    }

    #[test]
    fn a_deadline_is_announced_once_when_its_notice_time_comes() {
        let conn = store();
        set_deadline(&conn, &[1], Some(1000)).unwrap();
        let morning = |due: i64| due - 100;
        assert!(announce_deadlines(&conn, 899, morning).unwrap().is_empty());
        assert_eq!(announce_deadlines(&conn, 900, morning).unwrap(), vec![(1, "Contract".to_string())]);
        assert!(announce_deadlines(&conn, 2000, morning).unwrap().is_empty());
        // Moving the deadline announces it again.
        set_deadline(&conn, &[1], Some(3000)).unwrap();
        assert_eq!(announce_deadlines(&conn, 2900, morning).unwrap().len(), 1);
    }

    #[test]
    fn a_deadline_on_mail_in_trash_or_junk_is_not_announced() {
        let conn = store();
        conn.execute_batch(
            "INSERT INTO folders (id, account_id, path, name, role) VALUES (1, 1, 'INBOX', 'Inbox', 'inbox'), (2, 1, 'Trash', 'Trash', 'trash');
             INSERT INTO message_folders (message_id, folder_id) VALUES (1, 2), (2, 1);",
        )
        .unwrap();
        set_deadline(&conn, &[1, 2], Some(1000)).unwrap();
        assert_eq!(announce_deadlines(&conn, 1000, |d| d).unwrap(), vec![(1, "Launch".to_string())]);
    }

    #[test]
    fn choosing_the_same_deadline_again_does_not_announce_it_again() {
        let conn = store();
        set_deadline(&conn, &[1], Some(1000)).unwrap();
        assert_eq!(announce_deadlines(&conn, 1000, |d| d).unwrap().len(), 1);
        set_deadline(&conn, &[1], Some(1000)).unwrap();
        assert!(announce_deadlines(&conn, 1100, |d| d).unwrap().is_empty());
    }

    #[test]
    fn a_deadline_on_mail_in_trash_or_junk_is_not_listed() {
        let conn = store();
        conn.execute_batch(
            "INSERT INTO folders (id, account_id, path, name, role) VALUES (1, 1, 'INBOX', 'Inbox', 'inbox'), (2, 1, 'Junk', 'Junk', 'junk');
             INSERT INTO message_folders (message_id, folder_id) VALUES (1, 2), (2, 1);",
        )
        .unwrap();
        set_deadline(&conn, &[1, 2], Some(1000)).unwrap();
        assert_eq!(list_deadlines(&conn).unwrap(), vec![Deadline { id: 2, due_at: 1000 }]);
    }
}
