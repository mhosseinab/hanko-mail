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
    durable(conn, |conn| insert_outgoing(conn,account_id,raw,mail_from,recipients,to_list,subject,send_at))
}

#[allow(clippy::too_many_arguments)]
fn insert_outgoing(
    conn: &Connection, account_id: i64, raw: &[u8], mail_from: &str,
    recipients: &[String], to_list: &str, subject: &str, send_at: i64,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO outbox (id, account_id, raw, send_after, mail_from, recipients, to_list, subject) VALUES ((SELECT last_id+1 FROM mail_sequences WHERE name = 'outbox'), ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![account_id, raw, send_at, mail_from, serde_json::to_string(recipients)?, to_list, subject],
    )?;
    Ok(conn.last_insert_rowid())
}

pub(crate) fn queue(conn: &Connection, account: i64, built: &crate::smtp::Built, to: &str,
    subject: &str, send_at: i64, follow_up: Option<i64>) -> Result<i64> {
    let id = insert_outgoing(conn, account, &built.raw, &built.mail_from, &built.recipients, to, subject, send_at)?;
    if let Some((at, mid)) = follow_up.and_then(|at| crate::parse::parse_header(&built.raw).message_id.map(|mid| (at, mid))) {
        super::set_follow_up(conn, account, &mid, subject, Some(at))?;
    }
    Ok(id)
}

pub(crate) fn queue_for_owner(
    conn: &Connection, owner: &crate::sessions::AccountOwner, built: &crate::smtp::Built,
    to: &str, subject: &str, send_at: i64, follow_up: Option<i64>, editable: &str,
) -> Result<(i64,i64)> {
    // The writer lock also serializes removal and reuse of the numeric account ID.
    owner.check()?;
    queue_editable(conn,owner.id,built,to,subject,send_at,follow_up,editable)
}

/// Queue the envelope, editable source and reminder in one durable transaction.
/// Hidden copies never sync to the server's Drafts folder.
pub(crate) fn queue_editable(
    conn: &Connection, account: i64, built: &crate::smtp::Built, to: &str, subject: &str,
    send_at: i64, follow_up: Option<i64>, editable: &str,
) -> Result<(i64,i64)> {
    durable(conn, |conn| {
        if !serde_json::from_str::<serde_json::Value>(editable)?.is_object() {
            return Err("Cannot queue mail without an editable draft.".into());
        }
        let tx = conn.unchecked_transaction()?;
        let id = queue(&tx, account, built, to, subject, send_at, follow_up)?;
        tx.execute("INSERT INTO drafts(id,account_id,content,updated_at)
            VALUES((SELECT last_id+1 FROM mail_sequences WHERE name='drafts'),?1,json_set(?2,'$.outboxId',?3),?4)",
            params![account,editable,id,crate::now()])?;
        let copy = tx.last_insert_rowid();
        tx.commit()?;
        Ok((id,copy))
    })
}

pub fn due_outgoing(conn: &Connection, now: i64) -> Result<Vec<Queued>> {
    let mut stmt = conn.prepare(
        "SELECT id, account_id, raw, mail_from, recipients, to_list, subject, attempts FROM outbox WHERE delivery!='sending' AND send_after <= ?1 ORDER BY send_after, id",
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

/// Claim after any earlier slow send. Only the single worker retries filing.
pub(crate) fn claim_outgoing(conn: &Connection, id: i64) -> Result<Option<bool>> {
    durable(conn, |conn| {
        if conn.execute("UPDATE outbox SET delivery='sending' WHERE id=?1 AND delivery='queued'", [id])? == 1 {
            return Ok(Some(false));
        }
        Ok(conn.query_row("SELECT 1 FROM outbox WHERE id=?1 AND delivery='filing'", [id], |_| Ok(true)).optional()?)
    })
}

pub(crate) fn awaiting_filing(conn: &Connection, id: i64, retry: i64) -> Result<()> {
    durable(conn, |conn| {
        conn.execute("UPDATE outbox SET delivery='filing',last_error=NULL,send_after=?2 WHERE id=?1", params![id,retry])?;
        Ok(())
    })
}

/// Restore the editable text and cancel together. An absent copy leaves the MIME intact.
pub(crate) fn restore_outgoing(conn: &Connection, id: i64, draft: i64) -> Result<bool> {
    durable(conn, |conn| {
        let tx = conn.unchecked_transaction()?;
        let restored = tx.execute("UPDATE drafts SET content=json_remove(content,'$.outboxId')
            WHERE id=?1 AND json_extract(content,'$.outboxId')=?2 AND account_id=(
                SELECT account_id FROM outbox WHERE id=?2 AND delivery='queued')", params![draft,id])?;
        if restored != 1 { return Ok(false); }
        super::drafts::restore_files(&tx,id,draft)?;
        if !take_back(&tx,id)? { return Ok(false); }
        tx.commit()?;
        Ok(true)
    })
}

/// Remove a queued message. Returns false when it was already sent or removed.
pub fn remove_outgoing(conn: &Connection, id: i64) -> Result<bool> {
    durable(conn, |conn| Ok(conn.execute("DELETE FROM outbox WHERE id = ?1", [id])? > 0))
}

/// Take a queued message back (undo send), and the reminder set on it. False when it was
/// already sent or removed: a sent message keeps its reminder.
pub fn take_back_outgoing(conn: &Connection, id: i64) -> Result<bool> {
    durable(conn, |conn| take_back(conn,id))
}

fn take_back(conn: &Connection, id: i64) -> Result<bool> {
    let queued: Option<(i64, Vec<u8>)> = conn.query_row("SELECT account_id, raw FROM outbox WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    let Some((account_id, raw)) = queued else { return Ok(false) };
    if conn.execute("DELETE FROM outbox WHERE id=?1 AND delivery='queued'", [id])? == 0 {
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
        "UPDATE outbox SET send_after = MIN(send_after, ?2) WHERE id = ?1 AND delivery='queued'",
        params![id, now],
    )? > 0)
}

pub fn fail_outgoing(conn: &Connection, id: i64, error: &str, retry_at: i64) -> Result<()> {
    conn.execute(
        "UPDATE outbox SET delivery = 'queued', attempts = attempts + 1, last_error = ?2, send_after = ?3 WHERE id = ?1",
        params![id, error, retry_at],
    )?;
    Ok(())
}

pub fn list_outbox(conn: &Connection) -> Result<Vec<OutboxItem>> {
    Ok(outbox_with_filing(conn)?.into_iter().filter(|o| o.filing.is_none()).collect())
}

pub(crate) fn retry_filing(conn: &Connection, id: i64, now: i64) -> Result<bool> {
    Ok(conn.execute("UPDATE outbox SET send_after=?2 WHERE id=?1 AND delivery='filing'",params![id,now])? == 1)
}

pub(crate) fn outbox_with_filing(conn: &Connection) -> Result<Vec<OutboxItem>> {
    let mut stmt = conn.prepare("SELECT id, account_id, to_list, subject, send_after, attempts, last_error, delivery='filing' FROM outbox ORDER BY send_after, id")?;
    let rows = stmt.query_map([], |r| {
        Ok(OutboxItem {
            id: r.get(0)?,
            account_id: r.get(1)?,
            to: r.get(2)?,
            subject: r.get(3)?,
            send_at: r.get(4)?,
            attempts: r.get(5)?,
            last_error: r.get(6)?,
            filing: r.get::<_,bool>(7)?.then_some(true),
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
