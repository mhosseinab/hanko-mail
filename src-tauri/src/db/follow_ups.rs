//! Follow-up reminders: "remind me if nobody replies to this by then". Kept on this computer.
//! A reply is any message in the account, from someone other than the account itself, whose
//! In-Reply-To or References names the sent message. Checked when the time comes, so the order
//! in which mail syncs does not matter.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::Result;

/// Whether a reply to follow-up `u` has arrived (SQL, for `u` a row of follow_ups).
pub(crate) const REPLIED: &str = "EXISTS (SELECT 1 FROM messages r JOIN accounts a ON a.id = r.account_id
      WHERE r.account_id = u.account_id AND lower(r.from_address) != lower(a.address)
        AND ((' ' || coalesce(r.in_reply_to, '') || ' ' || coalesce(r.refs, '') || ' ') LIKE '% ' || u.message_id || ' %'))";

/// Whether the sent message of follow-up `u` is where the Follow up list shows it: in a Sent
/// folder (or in no folder yet). A sent message moved to Trash or elsewhere is not reminded of.
const SENT_COPY: &str = "EXISTS (SELECT 1 FROM messages s WHERE s.account_id = u.account_id AND s.message_id = u.message_id
      AND (EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = s.id AND f.role = 'sent')
        OR NOT EXISTS (SELECT 1 FROM message_folders mf WHERE mf.message_id = s.id)))";

/// Whether follow-up `u` can still fire: its message is stored (in Sent or anywhere) or waits in
/// the outbox.
const MESSAGE_KEPT: &str = "(EXISTS (SELECT 1 FROM messages s WHERE s.account_id = u.account_id AND s.message_id = u.message_id)
      OR EXISTS (SELECT 1 FROM outbox o WHERE o.account_id = u.account_id AND instr(CAST(o.raw AS TEXT), '<' || u.message_id || '>') > 0))";

/// How long past its time a reminder waits for its sent copy to sync before it is dropped.
const COPY_GRACE: i64 = 7 * 86_400;

/// A message's reminder, for the reading pane.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct FollowUp {
    pub due_at: i64,
    /// The time came and nobody had replied.
    pub fired: bool,
}

/// Remind about `message_id` (a Message-ID, without angle brackets) at `due_at`; `None` removes it.
pub fn set_follow_up(conn: &Connection, account_id: i64, message_id: &str, subject: &str, due_at: Option<i64>) -> Result<()> {
    match due_at {
        Some(at) => conn.execute(
            "INSERT INTO follow_ups (account_id, message_id, subject, due_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (account_id, message_id) DO UPDATE SET due_at = excluded.due_at, fired = 0",
            params![account_id, message_id, subject, at],
        )?,
        None => conn.execute("DELETE FROM follow_ups WHERE account_id = ?1 AND message_id = ?2", params![account_id, message_id])?,
    };
    Ok(())
}

/// The reminder on a stored message, unless a reply has come.
pub fn follow_up_of(conn: &Connection, id: i64) -> Result<Option<FollowUp>> {
    Ok(conn
        .query_row(
            &format!("SELECT u.due_at, u.fired FROM follow_ups u JOIN messages m ON m.account_id = u.account_id AND m.message_id = u.message_id
              WHERE m.id = ?1 AND NOT {REPLIED}"),
            [id],
            |r| Ok(FollowUp { due_at: r.get(0)?, fired: r.get(1)? }),
        )
        .optional()?)
}

/// The account and Message-ID of a stored message, for setting its reminder.
pub fn message_key(conn: &Connection, id: i64) -> Result<Option<(i64, String, String)>> {
    Ok(conn
        .query_row("SELECT account_id, message_id, subject FROM messages WHERE id = ?1 AND message_id IS NOT NULL", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?)
}

/// Reminders whose time has come: those answered meanwhile are dropped, the others are marked
/// fired and returned (account, subject) for a notice. A message still in the outbox waits; one
/// whose message is gone is dropped after a grace. Only those in Sent are searched for a reply,
/// so one moved elsewhere costs no search of the mailbox each second.
pub fn fire_due_follow_ups(conn: &Connection, now: i64) -> Result<Vec<(i64, String)>> {
    conn.execute(&format!("DELETE FROM follow_ups AS u WHERE fired = 0 AND due_at <= ?1 AND NOT {MESSAGE_KEPT}"), [now - COPY_GRACE])?;
    conn.execute(&format!("DELETE FROM follow_ups AS u WHERE fired = 0 AND due_at <= ?1 AND CASE WHEN {SENT_COPY} THEN {REPLIED} ELSE 0 END"), [now])?;
    let mut stmt = conn.prepare(&format!("SELECT u.id, u.account_id, u.subject FROM follow_ups u WHERE fired = 0 AND due_at <= ?1 AND {SENT_COPY}"))?;
    let due: Vec<(i64, i64, String)> = stmt.query_map([now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    for (id, ..) in &due {
        conn.execute("UPDATE follow_ups SET fired = 1 WHERE id = ?1", [id])?;
    }
    Ok(due.into_iter().map(|(_, account, subject)| (account, subject)).collect())
}

/// How many sent messages wait for a reply past their reminder.
pub fn fired_follow_ups(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(&format!("SELECT count(*) FROM follow_ups u WHERE fired = 1 AND NOT {REPLIED} AND {SENT_COPY}"), [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Account 1 is ann@work.example; message 1 is what she sent, id "sent-1@work.example".
    fn store() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, message_id, subject, from_address, date) VALUES (1, 1, 'sent-1@work.example', 'Sign-off', 'ann@work.example', 100);",
        )
        .unwrap();
        conn
    }
    fn arrive(conn: &Connection, id: i64, from: &str, in_reply_to: &str, refs: &str) {
        conn.execute("INSERT INTO messages (id, account_id, message_id, from_address, in_reply_to, refs, date) VALUES (?1, 1, ?2, ?3, ?4, ?5, 200)", params![id, format!("m{id}@x.example"), from, in_reply_to, refs]).unwrap();
    }

    #[test]
    fn a_reply_naming_several_messages_in_in_reply_to_counts() {
        let conn = store();
        set_follow_up(&conn, 1, "sent-1@work.example", "Sign-off", Some(500)).unwrap();
        arrive(&conn, 2, "ben@x.example", "a@x.example sent-1@work.example", "");
        assert!(fire_due_follow_ups(&conn, 500).unwrap().is_empty());
    }

    #[test]
    fn a_fired_reminder_whose_sent_message_is_gone_is_not_counted() {
        let conn = store();
        set_follow_up(&conn, 1, "sent-1@work.example", "Sign-off", Some(500)).unwrap();
        fire_due_follow_ups(&conn, 500).unwrap();
        conn.execute("DELETE FROM messages WHERE id = 1", []).unwrap();
        assert_eq!(fired_follow_ups(&conn).unwrap(), 0);
    }

    #[test]
    fn with_no_reply_the_reminder_fires_once() {
        let conn = store();
        set_follow_up(&conn, 1, "sent-1@work.example", "Sign-off", Some(500)).unwrap();
        assert!(fire_due_follow_ups(&conn, 499).unwrap().is_empty());
        assert_eq!(fire_due_follow_ups(&conn, 500).unwrap(), vec![(1, "Sign-off".to_string())]);
        assert!(fire_due_follow_ups(&conn, 600).unwrap().is_empty());
        assert_eq!(follow_up_of(&conn, 1).unwrap(), Some(FollowUp { due_at: 500, fired: true }));
        assert_eq!(fired_follow_ups(&conn).unwrap(), 1);
    }

    #[test]
    fn a_reply_from_someone_else_clears_it_but_your_own_follow_up_does_not() {
        let conn = store();
        set_follow_up(&conn, 1, "sent-1@work.example", "Sign-off", Some(500)).unwrap();
        arrive(&conn, 2, "Ann@Work.example", "sent-1@work.example", "");
        assert_eq!(fire_due_follow_ups(&conn, 500).unwrap().len(), 1);
        arrive(&conn, 3, "lena@work.example", "", "root@x.example sent-1@work.example");
        assert_eq!(follow_up_of(&conn, 1).unwrap(), None);
        assert_eq!(fired_follow_ups(&conn).unwrap(), 0);
    }

    #[test]
    fn a_reply_before_the_time_drops_the_reminder_without_a_notice() {
        let conn = store();
        set_follow_up(&conn, 1, "sent-1@work.example", "Sign-off", Some(500)).unwrap();
        arrive(&conn, 2, "lena@work.example", "sent-1@work.example", "");
        assert!(fire_due_follow_ups(&conn, 500).unwrap().is_empty());
        assert_eq!(conn.query_row("SELECT count(*) FROM follow_ups", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn a_message_not_yet_sent_waits_and_none_removes_the_reminder() {
        let conn = store();
        set_follow_up(&conn, 1, "queued@work.example", "Later", Some(500)).unwrap();
        assert!(fire_due_follow_ups(&conn, 600).unwrap().is_empty());
        set_follow_up(&conn, 1, "queued@work.example", "Later", None).unwrap();
        assert_eq!(conn.query_row("SELECT count(*) FROM follow_ups", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        assert_eq!(message_key(&conn, 1).unwrap(), Some((1, "sent-1@work.example".into(), "Sign-off".into())));
    }

    #[test]
    fn a_reminder_on_sent_mail_moved_to_trash_neither_fires_nor_counts() {
        let conn = store();
        conn.execute_batch(
            "INSERT INTO folders (id, account_id, path, name, role) VALUES (1, 1, 'Sent', 'Sent', 'sent'), (2, 1, 'Trash', 'Trash', 'trash');
             INSERT INTO message_folders (message_id, folder_id) VALUES (1, 2);",
        )
        .unwrap();
        set_follow_up(&conn, 1, "sent-1@work.example", "Sign-off", Some(500)).unwrap();
        assert!(fire_due_follow_ups(&conn, 500).unwrap().is_empty());
        conn.execute("UPDATE follow_ups SET fired = 1", []).unwrap();
        assert_eq!(fired_follow_ups(&conn).unwrap(), 0);
        conn.execute("UPDATE message_folders SET folder_id = 1", []).unwrap();
        assert_eq!(fired_follow_ups(&conn).unwrap(), 1, "back in Sent, it counts");
    }

    /// A reminder whose message was taken back, or whose sent copy is gone, can never fire: once
    /// a week past its time (the copy in Sent may sync late) it is dropped, not checked forever.
    /// One whose message still waits in the outbox stays.
    #[test]
    fn a_reminder_without_its_message_is_dropped_a_week_after_its_time() {
        let conn = store();
        let week = 7 * 86_400;
        set_follow_up(&conn, 1, "gone@work.example", "Gone", Some(500)).unwrap();
        set_follow_up(&conn, 1, "waiting@work.example", "Waiting", Some(500)).unwrap();
        crate::db::queue_outgoing(&conn, 1, b"Message-ID: <waiting@work.example>\r\n\r\nHi", "ann@work.example", &[], "", "Waiting", 9_999_999).unwrap();
        let left = |conn: &Connection| -> Vec<String> { conn.prepare("SELECT message_id FROM follow_ups ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect() };
        assert!(fire_due_follow_ups(&conn, 500 + week - 1).unwrap().is_empty());
        assert_eq!(left(&conn), ["gone@work.example", "waiting@work.example"], "the copy in Sent may come late");
        assert!(fire_due_follow_ups(&conn, 500 + week).unwrap().is_empty());
        assert_eq!(left(&conn), ["waiting@work.example"]);
    }

    /// Mail is searched for a reply only to messages in Sent: one moved to Trash is left alone.
    #[test]
    fn a_reply_is_looked_for_only_while_the_sent_copy_is_in_sent() {
        let conn = store();
        conn.execute_batch(
            "INSERT INTO folders (id, account_id, path, name, role) VALUES (1, 1, 'Sent', 'Sent', 'sent'), (2, 1, 'Trash', 'Trash', 'trash');
             INSERT INTO message_folders (message_id, folder_id) VALUES (1, 2);",
        )
        .unwrap();
        set_follow_up(&conn, 1, "sent-1@work.example", "Sign-off", Some(500)).unwrap();
        arrive(&conn, 2, "lena@work.example", "sent-1@work.example", "");
        let count = |conn: &Connection| conn.query_row("SELECT count(*) FROM follow_ups", [], |r| r.get::<_, i64>(0)).unwrap();
        assert!(fire_due_follow_ups(&conn, 500).unwrap().is_empty());
        assert_eq!(count(&conn), 1);
        conn.execute("UPDATE message_folders SET folder_id = 1", []).unwrap();
        assert!(fire_due_follow_ups(&conn, 600).unwrap().is_empty());
        assert_eq!(count(&conn), 0, "back in Sent, the reply clears it");
    }
}
