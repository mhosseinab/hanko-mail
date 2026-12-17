//! Auto-Drafts: the suggested replies kept for new mail, and the new mail waiting for one. A
//! waiting row has request_id 0 and no text; -1 while its message's text is not downloaded yet.

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;

/// What decides whether new mail may get a suggestion, read from the message.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SuggestionFacts {
    pub account_id: i64,
    pub from_address: String,
    pub date: i64,
    /// Focused and without a List-Unsubscribe header: not bulk mail.
    pub personal: bool,
    pub screened: bool,
    pub auth: String,
    /// In an inbox, and in no Junk or Trash folder.
    pub in_inbox: bool,
}

/// Queue new mail for a suggestion; mail already queued or suggested is left as it is.
pub fn queue_ai_suggestions(conn: &Connection, ids: &[i64], now: i64) -> Result<()> {
    let mut stmt = conn.prepare("INSERT OR IGNORE INTO ai_suggestions (message_id, html, request_id, created_at) VALUES (?1, '', 0, ?2)")?;
    for id in ids {
        stmt.execute(params![id, now])?;
    }
    Ok(())
}

/// Mail that can have its turn: queued, or waiting for its text and that text is here now.
const READY: &str = "(request_id = 0 OR (request_id = -1 AND EXISTS (SELECT 1 FROM bodies b WHERE b.message_id = ai_suggestions.message_id)))";

/// The oldest mail waiting for a suggestion, and how many wait.
pub fn next_ai_suggestion(conn: &Connection) -> Result<(Option<i64>, i64)> {
    let next = conn
        .query_row(&format!("SELECT message_id FROM ai_suggestions WHERE {READY} ORDER BY created_at, message_id LIMIT 1"), [], |r| r.get(0))
        .optional()?;
    let waiting = conn.query_row(&format!("SELECT count(*) FROM ai_suggestions WHERE {READY}"), [], |r| r.get(0))?;
    Ok((next, waiting))
}

/// Keep queued mail waiting until its text is downloaded; it has its turn again then.
pub fn wait_for_text(conn: &Connection, message_id: i64) -> Result<()> {
    conn.execute("UPDATE ai_suggestions SET request_id = -1 WHERE message_id = ?1 AND request_id = 0", [message_id])?;
    Ok(())
}

pub fn suggestion_facts(conn: &Connection, message_id: i64) -> Result<Option<SuggestionFacts>> {
    Ok(conn
        .query_row(
            "SELECT m.account_id, m.from_address, m.date, m.focused = 1 AND m.unsubscribe = '', m.screened, coalesce(m.auth, ''),
                    EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = m.id AND f.role = 'inbox')
                    AND NOT EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = m.id AND f.role IN ('junk', 'trash'))
             FROM messages m WHERE m.id = ?1",
            [message_id],
            |r| {
                Ok(SuggestionFacts {
                    account_id: r.get(0)?,
                    from_address: r.get(1)?,
                    date: r.get(2)?,
                    personal: r.get(3)?,
                    screened: r.get(4)?,
                    auth: r.get(5)?,
                    in_inbox: r.get(6)?,
                })
            },
        )
        .optional()?)
}

/// Keep the suggestion written for a message.
pub fn save_ai_suggestion(conn: &Connection, message_id: i64, html: &str, request_id: i64, now: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO ai_suggestions (message_id, html, request_id, created_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (message_id) DO UPDATE SET html = excluded.html, request_id = excluded.request_id, created_at = excluded.created_at",
        params![message_id, html, request_id, now],
    )?;
    Ok(())
}

/// The suggestion written for a message: its HTML and the request that wrote it.
pub fn ai_suggestion(conn: &Connection, message_id: i64) -> Result<Option<(String, i64)>> {
    Ok(conn
        .query_row("SELECT html, request_id FROM ai_suggestions WHERE message_id = ?1 AND request_id > 0", [message_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?)
}

/// Forget a message's suggestion, or its place in the queue.
pub fn discard_ai_suggestion(conn: &Connection, message_id: i64) -> Result<()> {
    conn.execute("DELETE FROM ai_suggestions WHERE message_id = ?1", [message_id])?;
    Ok(())
}

/// How many suggestions were sent to the model since `since`.
pub fn auto_replies_since(conn: &Connection, since: i64) -> Result<i64> {
    Ok(conn.query_row("SELECT count(*) FROM ai_requests WHERE kind = 'auto_reply' AND result = 'sent' AND at >= ?1", [since], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_is_queued_once_and_a_suggestion_replaces_its_place() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'a@example.com', 'A', 'imap')", []).unwrap();
        for id in [1, 2] {
            conn.execute("INSERT INTO messages (id, account_id, date) VALUES (?1, 1, 0)", [id]).unwrap();
        }
        queue_ai_suggestions(&conn, &[2, 1], 5).unwrap();
        queue_ai_suggestions(&conn, &[2], 9).unwrap();
        assert_eq!(next_ai_suggestion(&conn).unwrap(), (Some(1), 2));
        assert_eq!(ai_suggestion(&conn, 1).unwrap(), None);
        save_ai_suggestion(&conn, 1, "<p>Yes.</p>", 7, 6).unwrap();
        assert_eq!(ai_suggestion(&conn, 1).unwrap(), Some(("<p>Yes.</p>".into(), 7)));
        assert_eq!(next_ai_suggestion(&conn).unwrap(), (Some(2), 1));
        discard_ai_suggestion(&conn, 1).unwrap();
        assert_eq!(ai_suggestion(&conn, 1).unwrap(), None);
        conn.execute("DELETE FROM messages WHERE id = 2", []).unwrap();
        assert_eq!(next_ai_suggestion(&conn).unwrap(), (None, 0));
    }
}
