//! Mailbox: the local copy of server mail that sync writes, and the bookkeeping it reads back.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::{auth_server, remember_contact};
use crate::error::Result;
use crate::model::*;
use crate::parse::{Body, Header};

// ---------- messages: writing ----------

pub fn local_uids(conn: &Connection, folder_id: i64) -> Result<HashSet<u32>> {
    let mut stmt =
        conn.prepare("SELECT uid FROM message_folders WHERE folder_id = ?1 AND uid IS NOT NULL")?;
    let rows = stmt.query_map([folder_id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub struct NewMessage<'a> {
    pub account_id: i64,
    pub folder_id: i64,
    /// The server UID; None while a moved message waits for the server to confirm.
    pub uid: Option<u32>,
    pub header: &'a Header,
    /// Used when the Date header is missing or unreadable.
    pub fallback_date: i64,
    pub size: u32,
    pub unread: bool,
    pub flagged: bool,
}

/// Store one message's header and index it for search. Call inside a transaction.
pub fn insert_message(conn: &Connection, m: &NewMessage) -> Result<i64> {
    let h = m.header;
    conn.execute(
        "INSERT INTO messages (account_id, message_id, in_reply_to, refs, from_name, from_address, to_list, cc_list,
                               subject, date, size, unread, flagged, focused, has_attachment, thread_key, to_addresses, cc_addresses, auth, unsubscribe)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        params![
            m.account_id, h.message_id, h.in_reply_to, h.refs, h.from_name, h.from_address, h.to_list, h.cc_list,
            h.subject, h.date.unwrap_or(m.fallback_date), m.size, m.unread, m.flagged, h.focused, h.maybe_attachment, h.thread_key(), h.to_addresses, h.cc_addresses, h.auth, h.unsubscribe
        ],
    )?;
    let id = conn.last_insert_rowid();
    if h.focused {
        // People who write to you personally become autocomplete suggestions.
        remember_contact(
            conn,
            &h.from_name,
            &h.from_address,
            1,
            h.date.unwrap_or(m.fallback_date),
        )?;
    }
    // The date is repeated here so a folder can be listed in date order from an index.
    conn.execute(
        "INSERT INTO message_folders (message_id, folder_id, uid, date) VALUES (?1, ?2, ?3, ?4)",
        params![id, m.folder_id, m.uid, h.date.unwrap_or(m.fallback_date)],
    )?;
    conn.execute(
        "INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (?1, ?2, ?3, ?4, '')",
        params![id, h.subject, format!("{} {}", h.from_name, h.from_address), format!("{} {}", h.to_list, h.cc_list)],
    )?;
    Ok(id)
}

pub fn delete_uids(conn: &Connection, folder_id: i64, uids: &[u32]) -> Result<()> {
    let mut stmt = conn.prepare(
        "DELETE FROM messages WHERE id IN (SELECT message_id FROM message_folders WHERE folder_id = ?1 AND uid = ?2)",
    )?;
    for uid in uids {
        stmt.execute(params![folder_id, uid])?;
    }
    Ok(())
}

pub fn has_body(conn: &Connection, id: i64) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM bodies WHERE message_id = ?1)",
        [id],
        |r| r.get(0),
    )?)
}

/// Store a downloaded body, its attachments and its search text.
pub fn save_body(conn: &mut Connection, id: i64, body: &Body) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT OR REPLACE INTO bodies (message_id, html, plain) VALUES (?1, ?2, ?3)",
        params![id, body.html, body.plain],
    )?;
    tx.execute("DELETE FROM attachments WHERE message_id = ?1", [id])?;
    for a in &body.attachments {
        tx.execute(
            "INSERT INTO attachments (message_id, name, mime_type, size) VALUES (?1, ?2, ?3, ?4)",
            params![id, a.name, a.mime_type, a.size],
        )?;
    }
    tx.execute(
        "UPDATE messages SET preview = ?2, has_attachment = ?3 WHERE id = ?1",
        params![id, body.preview, !body.attachments.is_empty()],
    )?;
    tx.execute(
        "UPDATE search_index SET body = ?2 WHERE rowid = ?1",
        params![id, body.plain],
    )?;
    tx.commit()?;
    Ok(())
}

/// Where a message lives on the server.
pub struct Location {
    pub account_id: i64,
    pub folder_path: String,
    pub uid: u32,
}

pub fn location(conn: &Connection, id: i64) -> Result<Option<Location>> {
    Ok(conn
        .query_row(
            "SELECT m.account_id, f.path, mf.uid FROM messages m
               JOIN message_folders mf ON mf.message_id = m.id JOIN folders f ON f.id = mf.folder_id
              WHERE m.id = ?1 AND mf.uid IS NOT NULL LIMIT 1",
            [id],
            |r| {
                Ok(Location {
                    account_id: r.get(0)?,
                    folder_path: r.get(1)?,
                    uid: r.get(2)?,
                })
            },
        )
        .optional()?)
}

/// Newest messages whose body is not downloaded yet: (message id, folder path, uid).
pub fn missing_bodies(
    conn: &Connection,
    account_id: i64,
    limit: u32,
    not_older_than: i64,
) -> Result<Vec<(i64, String, u32)>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, f.path, mf.uid FROM messages m
           JOIN message_folders mf ON mf.message_id = m.id JOIN folders f ON f.id = mf.folder_id
          WHERE m.account_id = ?1 AND mf.uid IS NOT NULL
            AND m.date >= ?3
            AND NOT EXISTS (SELECT 1 FROM bodies b WHERE b.message_id = m.id)
          ORDER BY m.date DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![account_id, limit, not_older_than], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// (messages with a body, all messages) for one account.
pub fn body_counts(conn: &Connection, account_id: i64) -> Result<(u32, u32)> {
    Ok(conn.query_row(
        "SELECT (SELECT count(*) FROM bodies b JOIN messages m ON m.id = b.message_id WHERE m.account_id = ?1),
                (SELECT count(*) FROM messages WHERE account_id = ?1)",
        [account_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

/// Newest messages whose sender checks and unsubscribe options have not been read yet
/// (mail synced by an earlier version): (message id, folder path, uid).
pub fn missing_header_info(
    conn: &Connection,
    account_id: i64,
    limit: u32,
) -> Result<Vec<(i64, String, u32)>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, f.path, mf.uid FROM messages m
           JOIN message_folders mf ON mf.message_id = m.id JOIN folders f ON f.id = mf.folder_id
          WHERE m.account_id = ?1 AND m.auth IS NULL AND mf.uid IS NOT NULL
          ORDER BY m.date DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![account_id, limit], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn set_header_info(conn: &Connection, id: i64, auth: &str, unsubscribe: &str) -> Result<()> {
    conn.execute(
        "UPDATE messages SET auth = ?2, unsubscribe = ?3 WHERE id = ?1",
        params![id, auth, unsubscribe],
    )?;
    Ok(())
}

/// The account and unsubscribe options of a message, and whether its sender is confirmed.
pub fn unsubscribe_info(conn: &Connection, id: i64) -> Result<(i64, bool, Unsubscribe)> {
    let (account, auth, json): (i64, Option<String>, String) = conn.query_row(
        "SELECT account_id, auth, unsubscribe FROM messages WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let confirmed = crate::parse::sender_confirmed(
        auth.as_deref().unwrap_or(""),
        auth_server(conn, account)?.as_deref(),
    );
    Ok((
        account,
        confirmed,
        serde_json::from_str(&json).unwrap_or_default(),
    ))
}

/// A moved message waits in its new folder without a UID. When sync meets the
/// real copy there, give the waiting row its UID instead of adding a duplicate.
pub fn adopt_placeholder(
    conn: &Connection,
    folder_id: i64,
    message_id_header: &str,
    uid: u32,
) -> Result<bool> {
    let changed = conn.execute(
        "UPDATE message_folders SET uid = ?3
          WHERE rowid = (SELECT mf.rowid FROM message_folders mf JOIN messages m ON m.id = mf.message_id
                          WHERE mf.folder_id = ?1 AND mf.uid IS NULL AND m.message_id = ?2 LIMIT 1)",
        params![folder_id, message_id_header, uid],
    )?;
    Ok(changed > 0)
}

/// After a folder is synced, rows still without a UID and without a queued
/// operation have a real twin (or are gone on the server): remove them.
pub fn drop_stale_placeholders(conn: &Connection, account_id: i64, folder_id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM messages WHERE id IN (SELECT message_id FROM message_folders WHERE folder_id = ?2 AND uid IS NULL)
            AND id NOT IN (SELECT json_extract(payload, '$.messageId') FROM pending_ops WHERE account_id = ?1 AND kind = 'move')",
        params![account_id, folder_id],
    )?;
    Ok(())
}

/// Local ids of the given UIDs in a folder whose body is not downloaded yet.
pub fn without_body(conn: &Connection, folder_id: i64, uids: &[u32]) -> Result<Vec<(i64, u32)>> {
    let mut stmt = conn.prepare(
        "SELECT mf.message_id FROM message_folders mf
          WHERE mf.folder_id = ?1 AND mf.uid = ?2 AND NOT EXISTS (SELECT 1 FROM bodies b WHERE b.message_id = mf.message_id)",
    )?;
    let mut out = Vec::new();
    for uid in uids {
        if let Some(id) = stmt
            .query_row(params![folder_id, uid], |r| r.get(0))
            .optional()?
        {
            out.push((id, *uid));
        }
    }
    Ok(out)
}
