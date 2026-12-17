//! The outbox: mail queued to send, and when it is due.

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;
use crate::model::*;
use crate::store::durable;

pub struct Queued {
    pub id: i64,
    pub account_id: i64,
    pub raw: Vec<u8>,
    pub mail_from: String,
    pub recipients: Vec<String>,
    pub to_list: String,
    pub subject: String,
    pub attempts: i64,
}

#[allow(clippy::too_many_arguments)]
pub fn queue_outgoing(
    conn: &Connection,
    account_id: i64,
    raw: &[u8],
    mail_from: &str,
    recipients: &[String],
    to_list: &str,
    subject: &str,
    send_at: i64,
) -> Result<i64> {
    durable(conn, |conn| {
        conn.execute(
            "INSERT INTO outbox (account_id, raw, send_after, mail_from, recipients, to_list, subject) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![account_id, raw, send_at, mail_from, serde_json::to_string(recipients)?, to_list, subject],
        )?;
        Ok(conn.last_insert_rowid())
    })
}

pub fn due_outgoing(conn: &Connection, now: i64) -> Result<Vec<Queued>> {
    let mut stmt = conn.prepare(
        "SELECT id, account_id, raw, mail_from, recipients, to_list, subject, attempts FROM outbox WHERE send_after <= ?1 ORDER BY send_after, id",
    )?;
    let rows = stmt.query_map([now], |r| {
        let recipients: String = r.get(4)?;
        Ok(Queued {
            id: r.get(0)?,
            account_id: r.get(1)?,
            raw: r.get(2)?,
            mail_from: r.get(3)?,
            recipients: serde_json::from_str(&recipients).unwrap_or_default(),
            to_list: r.get(5)?,
            subject: r.get(6)?,
            attempts: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Remove a queued message. Returns false when it was already sent or removed.
pub fn remove_outgoing(conn: &Connection, id: i64) -> Result<bool> {
    durable(conn, |conn| Ok(conn.execute("DELETE FROM outbox WHERE id = ?1", [id])? > 0))
}

/// Take a queued message back (undo send), and the reminder set on it. False when it was
/// already sent or removed: a sent message keeps its reminder.
pub fn take_back_outgoing(conn: &Connection, id: i64) -> Result<bool> {
    let queued: Option<(i64, Vec<u8>)> = conn.query_row("SELECT account_id, raw FROM outbox WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    let Some((account_id, raw)) = queued else { return Ok(false) };
    if !remove_outgoing(conn, id)? {
        return Ok(false);
    }
    if let Some(message_id) = crate::parse::parse_header(&raw).message_id {
        super::set_follow_up(conn, account_id, &message_id, "", None)?;
    }
    Ok(true)
}

/// Make a queued or failed message due now (E9): the worker sends it on its next turn.
/// False when it is no longer in the outbox (already sent or taken back).
pub fn send_outgoing_now(conn: &Connection, id: i64, now: i64) -> Result<bool> {
    Ok(conn.execute(
        "UPDATE outbox SET send_after = MIN(send_after, ?2) WHERE id = ?1",
        params![id, now],
    )? > 0)
}

pub fn fail_outgoing(conn: &Connection, id: i64, error: &str, retry_at: i64) -> Result<()> {
    conn.execute(
        "UPDATE outbox SET attempts = attempts + 1, last_error = ?2, send_after = ?3 WHERE id = ?1",
        params![id, error, retry_at],
    )?;
    Ok(())
}

pub fn list_outbox(conn: &Connection) -> Result<Vec<OutboxItem>> {
    let mut stmt = conn.prepare("SELECT id, account_id, to_list, subject, send_after, attempts, last_error FROM outbox ORDER BY send_after, id")?;
    let rows = stmt.query_map([], |r| {
        Ok(OutboxItem {
            id: r.get(0)?,
            account_id: r.get(1)?,
            to: r.get(2)?,
            subject: r.get(3)?,
            send_at: r.get(4)?,
            attempts: r.get(5)?,
            last_error: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queued_or_failed_message_can_be_sent_now() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'a@b.example', 'imap')",
            [],
        )
        .unwrap();
        let later = queue_outgoing(
            &conn,
            1,
            b"raw",
            "a@b.example",
            &["c@d.example".into()],
            "c@d.example",
            "Later",
            1_000,
        )
        .unwrap();
        let failed = queue_outgoing(
            &conn,
            1,
            b"raw",
            "a@b.example",
            &["c@d.example".into()],
            "c@d.example",
            "Failed",
            100,
        )
        .unwrap();
        fail_outgoing(&conn, failed, "Sign in again.", 900).unwrap();
        assert!(due_outgoing(&conn, 200).unwrap().is_empty());
        assert!(send_outgoing_now(&conn, later, 200).unwrap());
        assert!(send_outgoing_now(&conn, failed, 200).unwrap());
        let due: Vec<String> = due_outgoing(&conn, 200)
            .unwrap()
            .into_iter()
            .map(|q| q.subject)
            .collect();
        assert_eq!(due, ["Later", "Failed"]);
        // The failure is kept until it is sent: the worker counts attempts from it.
        assert_eq!(
            list_outbox(&conn)
                .unwrap()
                .iter()
                .find(|o| o.id == failed)
                .unwrap()
                .last_error
                .as_deref(),
            Some("Sign in again.")
        );
        // Never later than it already was, and nothing for a message that has gone.
        assert!(send_outgoing_now(&conn, later, 500).unwrap());
        assert_eq!(
            list_outbox(&conn)
                .unwrap()
                .iter()
                .find(|o| o.id == later)
                .unwrap()
                .send_at,
            200
        );
        remove_outgoing(&conn, later).unwrap();
        assert!(!send_outgoing_now(&conn, later, 200).unwrap());
    }

    /// Mail that waits to be sent, and the note that it was, must outlive a power cut: one lost
    /// is never sent, the other sends twice.
    #[test]
    fn queueing_and_removing_wait_for_the_disk() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "PRAGMA synchronous = NORMAL;
             INSERT INTO accounts (id, address, kind) VALUES (1, 'a@b.example', 'imap');
             CREATE TEMP TABLE seen (level INTEGER);
             CREATE TEMP TRIGGER queued AFTER INSERT ON main.outbox BEGIN INSERT INTO seen SELECT synchronous FROM pragma_synchronous; END;
             CREATE TEMP TRIGGER removed AFTER DELETE ON main.outbox BEGIN INSERT INTO seen SELECT synchronous FROM pragma_synchronous; END;",
        )
        .unwrap();
        let id = queue_outgoing(&conn, 1, b"raw", "a@b.example", &[], "", "Hi", 0).unwrap();
        assert!(remove_outgoing(&conn, id).unwrap());
        let seen: String = conn.query_row("SELECT group_concat(level) FROM seen", [], |r| r.get(0)).unwrap();
        assert_eq!(seen, "2,2");
    }

    /// Undo send takes the "remind me if no reply" with it; a message already sent keeps its own.
    #[test]
    fn taking_a_message_back_removes_its_reminder() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'a@b.example', 'imap')", []).unwrap();
        let raw = b"Message-ID: <undo-1@b.example>\r\nSubject: Hi\r\n\r\nHello";
        let id = queue_outgoing(&conn, 1, raw, "a@b.example", &[], "", "Hi", 0).unwrap();
        crate::db::set_follow_up(&conn, 1, "undo-1@b.example", "Hi", Some(500)).unwrap();
        crate::db::set_follow_up(&conn, 1, "sent-2@b.example", "Sent", Some(500)).unwrap();
        assert!(take_back_outgoing(&conn, id).unwrap());
        assert!(!take_back_outgoing(&conn, id).unwrap(), "already gone");
        let left: Vec<String> = conn.prepare("SELECT message_id FROM follow_ups").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(left, ["sent-2@b.example"]);
    }
}
