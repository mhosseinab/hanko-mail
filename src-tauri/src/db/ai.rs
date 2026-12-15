//! What the AI features keep: requests sent or held back, summaries, notes on contacts.

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;
use crate::model::*;

/// How long a request stays in the list of what was sent.
const AI_REQUESTS_KEPT: i64 = 30 * 86_400;

/// Record one request to a model, sent or held back, and drop those older than 30 days.
pub fn log_ai_request(
    conn: &Connection,
    now: i64,
    request: &AiRequest,
    sent_text: &str,
) -> Result<i64> {
    conn.execute(
        "DELETE FROM ai_requests WHERE at < ?1",
        [now - AI_REQUESTS_KEPT],
    )?;
    conn.execute(
        "INSERT INTO ai_requests (at, kind, subject, host, result, reason, sent_text, took_ms, model) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![now, request.kind, request.subject, request.host, request.result, request.reason, sent_text, request.took_ms, request.model],
    )?;
    Ok(conn.last_insert_rowid())
}

/// The answer to a listed request arrived, after this many milliseconds.
pub fn ai_request_answered(conn: &Connection, id: i64, took_ms: i64) -> Result<()> {
    conn.execute("UPDATE ai_requests SET took_ms = ?2 WHERE id = ?1", [id, took_ms])?;
    Ok(())
}

/// Take a request off the list whose text never left.
pub fn unlist_ai_request(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM ai_requests WHERE id = ?1", [id])?;
    Ok(())
}

/// The latest requests, newest first, without their text.
pub fn ai_requests(conn: &Connection, limit: u32) -> Result<Vec<AiRequest>> {
    let mut stmt = conn.prepare("SELECT id, at, kind, subject, host, result, reason, took_ms, model FROM ai_requests ORDER BY at DESC, id DESC LIMIT ?1")?;
    let rows = stmt.query_map([limit], |r| {
        Ok(AiRequest {
            id: r.get(0)?,
            at: r.get(1)?,
            kind: r.get(2)?,
            subject: r.get(3)?,
            host: r.get(4)?,
            result: r.get(5)?,
            reason: r.get(6)?,
            took_ms: r.get(7)?,
            model: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How many requests are listed: (sent, held back).
pub fn ai_request_counts(conn: &Connection) -> Result<(i64, i64)> {
    Ok(conn.query_row("SELECT coalesce(sum(result = 'sent'), 0), coalesce(sum(result = 'held'), 0) FROM ai_requests", [], |r| Ok((r.get(0)?, r.get(1)?)))?)
}

/// One request with the exact text that left this computer. None once it is older than 30 days.
pub fn ai_request_text(conn: &Connection, id: i64) -> Result<Option<(AiRequest, String)>> {
    Ok(conn
        .query_row("SELECT id, at, kind, subject, host, result, reason, took_ms, model, sent_text FROM ai_requests WHERE id = ?1", [id], |r| {
            Ok((AiRequest { id: r.get(0)?, at: r.get(1)?, kind: r.get(2)?, subject: r.get(3)?, host: r.get(4)?, result: r.get(5)?, reason: r.get(6)?, took_ms: r.get(7)?, model: r.get(8)? }, r.get(9)?))
        })
        .optional()?)
}

/// The summary kept for a message: its text and the request that produced it.
pub fn ai_summary(conn: &Connection, message_id: i64) -> Result<Option<(String, i64)>> {
    Ok(conn
        .query_row(
            "SELECT text, request_id FROM ai_summaries WHERE message_id = ?1",
            [message_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub fn save_ai_summary(
    conn: &Connection,
    message_id: i64,
    text: &str,
    request_id: i64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO ai_summaries (message_id, text, request_id) VALUES (?1, ?2, ?3) ON CONFLICT (message_id) DO UPDATE SET text = excluded.text, request_id = excluded.request_id",
        params![message_id, text, request_id],
    )?;
    Ok(())
}

/// The subjects of the newest messages from one address since a time, newest first.
pub fn recent_subjects_from(conn: &Connection, address: &str, since: i64) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT subject FROM messages WHERE from_address = ?1 COLLATE NOCASE AND date >= ?2 ORDER BY date DESC LIMIT 5")?;
    let rows = stmt.query_map(rusqlite::params![address, since], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every name the mailbox knows: of the people mail was exchanged with, and of the accounts' owner.
/// They are what is hidden as names before text goes to a model.
pub fn known_names(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM contacts WHERE name != '' UNION SELECT display_name FROM accounts WHERE display_name != ''")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The user's notes on an address, in their order. Empty when there are none.
pub fn contact_notes(conn: &Connection, address: &str) -> Result<Vec<String>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT notes FROM contact_notes WHERE address = ?1",
            [address.trim().to_lowercase()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(json
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default())
}

/// Replace the notes on an address. Empty notes are dropped; with none left, the address is forgotten.
pub fn set_contact_notes(conn: &Connection, address: &str, notes: &[String]) -> Result<()> {
    let address = address.trim().to_lowercase();
    let kept: Vec<&str> = notes
        .iter()
        .map(|note| note.trim())
        .filter(|note| !note.is_empty())
        .collect();
    if kept.is_empty() {
        conn.execute("DELETE FROM contact_notes WHERE address = ?1", [address])?;
    } else {
        conn.execute("INSERT INTO contact_notes (address, notes) VALUES (?1, ?2) ON CONFLICT (address) DO UPDATE SET notes = excluded.notes", params![address, serde_json::to_string(&kept)?])?;
    }
    Ok(())
}

/// Every address with notes, by name.
pub fn contacts_with_notes(conn: &Connection) -> Result<Vec<ContactNotes>> {
    let mut stmt = conn.prepare("SELECT n.address, coalesce(c.name, ''), n.notes FROM contact_notes n LEFT JOIN contacts c ON c.address = n.address ORDER BY coalesce(nullif(c.name, ''), n.address) COLLATE NOCASE")?;
    let rows = stmt.query_map([], |r| {
        Ok(ContactNotes {
            address: r.get(0)?,
            name: r.get(1)?,
            notes: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::super::remember_contact;
    use super::*;

    #[test]
    fn ai_requests_are_listed_for_thirty_days_and_a_summary_goes_with_its_message() {
        let conn = crate::store::open_in_memory().unwrap();
        let day = 86_400;
        let sent = AiRequest {
            kind: "summary".into(),
            subject: "Planning".into(),
            host: "api.example.com".into(),
            result: "sent".into(),
            ..Default::default()
        };
        let held = AiRequest {
            kind: "reply".into(),
            subject: "Statement".into(),
            result: "held".into(),
            reason: "On your never-send list.".into(),
            ..Default::default()
        };
        let first = log_ai_request(&conn, 0, &sent, "the text that left").unwrap();
        log_ai_request(&conn, 29 * day, &held, "").unwrap();
        assert_eq!(ai_request_counts(&conn).unwrap(), (1, 1));
        assert_eq!(
            ai_requests(&conn, 10)
                .unwrap()
                .iter()
                .map(|r| r.subject.as_str())
                .collect::<Vec<_>>(),
            ["Statement", "Planning"]
        );
        assert_eq!(
            ai_request_text(&conn, first).unwrap().unwrap().1,
            "the text that left"
        );
        // A later request drops what is older than 30 days.
        log_ai_request(&conn, 31 * day, &sent, "newer").unwrap();
        assert!(ai_request_text(&conn, first).unwrap().is_none());
        assert_eq!(ai_request_counts(&conn).unwrap(), (1, 1));

        conn.execute(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'a@b.example', 'imap')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO messages (id, account_id, date) VALUES (7, 1, 0)",
            [],
        )
        .unwrap();
        save_ai_summary(&conn, 7, "First.", 1).unwrap();
        save_ai_summary(&conn, 7, "Second.", 2).unwrap();
        assert_eq!(
            ai_summary(&conn, 7).unwrap(),
            Some(("Second.".to_string(), 2))
        );
        conn.execute("DELETE FROM accounts WHERE id = 1", [])
            .unwrap();
        assert_eq!(ai_summary(&conn, 7).unwrap(), None);
    }

    #[test]
    fn notes_on_a_contact_are_kept_by_address_and_go_when_the_last_is_removed() {
        let conn = crate::store::open_in_memory().unwrap();
        remember_contact(
            &conn,
            "Laurence Gilbertson",
            "laurence@contoso.example",
            1,
            0,
        )
        .unwrap();
        set_contact_notes(
            &conn,
            " Laurence@Contoso.example ",
            &[
                "Handles expenses".into(),
                "  ".into(),
                "Likes short mails".into(),
            ],
        )
        .unwrap();
        set_contact_notes(&conn, "mona@example.org", &["Organises the events".into()]).unwrap();
        assert_eq!(
            contact_notes(&conn, "laurence@contoso.example").unwrap(),
            ["Handles expenses", "Likes short mails"]
        );
        let all = contacts_with_notes(&conn).unwrap();
        assert_eq!(
            all.iter()
                .map(|c| (c.name.as_str(), c.address.as_str()))
                .collect::<Vec<_>>(),
            [
                ("Laurence Gilbertson", "laurence@contoso.example"),
                ("", "mona@example.org")
            ]
        );
        set_contact_notes(&conn, "mona@example.org", &[]).unwrap();
        assert_eq!(contacts_with_notes(&conn).unwrap().len(), 1);
        assert!(contact_notes(&conn, "mona@example.org").unwrap().is_empty());
    }
}
