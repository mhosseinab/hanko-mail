//! Mailbox: the local copy of server mail that sync writes, and the bookkeeping it reads back.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::turns::PART;
use super::{auth_server, remember_contact, server_categories, update_flags, Turns};
use crate::error::Result;
use crate::extract::first_status;
use crate::model::*;
use crate::parse::{Body, Header};

/// How many messages one turn looks at for a missing body.
const LOOKED_AT: i64 = if cfg!(test) { 10 } else { 1_000 };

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
        "INSERT INTO messages (id, account_id, message_id, in_reply_to, refs, from_name, from_address, to_list, cc_list,
                               subject, date, size, unread, flagged, focused, has_attachment, thread_key, to_addresses, cc_addresses, auth, unsubscribe, kind)
         VALUES ((SELECT last_id+1 FROM mail_sequences WHERE name = 'messages'), ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
        params![
            m.account_id, h.message_id, h.in_reply_to, h.refs, h.from_name, h.from_address, h.to_list, h.cc_list,
            h.subject, h.date.unwrap_or(m.fallback_date), m.size, m.unread, m.flagged, h.focused, h.maybe_attachment, h.thread_key(), h.to_addresses, h.cc_addresses, h.auth, h.unsubscribe,
            super::kinds::kind_of(&h.from_address, !h.unsubscribe.is_empty(), h.focused)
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

pub fn delete_uids<'a>(db: impl Into<Turns<'a>>, folder_id: i64, uids: &[u32]) -> Result<()> {
    let db = db.into();
    for part in uids.chunks(PART) {
        db.turn(|conn| {
            let tx = conn.unchecked_transaction()?;
            for uid in part {
                tx.prepare_cached(
                    "DELETE FROM messages WHERE id IN (SELECT message_id FROM message_folders WHERE folder_id = ?1 AND uid = ?2)",
                )?
                .execute(params![folder_id, uid])?;
            }
            Ok(tx.commit()?)
        })?;
    }
    Ok(())
}

/// What the server says of a message stored here.
pub struct ServerFlags {
    pub uid: u32,
    pub unread: bool,
    pub flagged: bool,
    /// Gmail's labels; None for other servers.
    pub categories: Option<Vec<String>>,
}

/// Apply the flags of a folder's messages, a part at a time. True when something changed.
pub fn store_server_flags<'a>(db: impl Into<Turns<'a>>, folder_id: i64, flags: &[ServerFlags]) -> Result<bool> {
    let db = db.into();
    let mut changed = false;
    for part in flags.chunks(PART) {
        db.turn(|conn| {
            let tx = conn.unchecked_transaction()?;
            for f in part {
                changed |= update_flags(&tx, folder_id, f.uid, f.unread, f.flagged)?;
                if let Some(names) = &f.categories {
                    changed |= server_categories(&tx, folder_id, f.uid, names)?;
                }
            }
            Ok(tx.commit()?)
        })?;
    }
    Ok(changed)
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
    write_body(&tx, id, body)?;
    tx.commit()?;
    Ok(())
}

/// Store a message's text and attachment list. Call inside a transaction.
pub fn write_body(tx: &Connection, id: i64, body: &Body) -> Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO bodies (message_id, html, plain) VALUES (?1, ?2, ?3)",
        params![id, body.html, body.plain],
    )?;
    tx.execute("DELETE FROM attachments WHERE message_id = ?1", [id])?;
    for a in &body.attachments {
        tx.execute(
            "INSERT INTO attachments (message_id, name, mime_type, size, text_status) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, a.name, a.mime_type, a.size, first_status(&a.name, &a.mime_type, a.size)],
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
    Ok(())
}

/// Where a message lives on the server.
pub struct Location {
    pub account_id: i64,
    pub folder_path: String,
    pub uid: u32,
    pub validity: Option<u32>,
}

pub fn location(conn: &Connection, id: i64) -> Result<Option<Location>> {
    Ok(conn
        .query_row(
            "SELECT m.account_id, f.path, mf.uid, f.uid_validity FROM messages m
               JOIN message_folders mf ON mf.message_id = m.id JOIN folders f ON f.id = mf.folder_id
              WHERE m.id = ?1 AND mf.uid IS NOT NULL LIMIT 1",
            [id],
            |r| {
                Ok(Location {
                    account_id: r.get(0)?,
                    folder_path: r.get(1)?,
                    uid: r.get(2)?,
                    validity: r.get(3)?,
                })
            },
        )
        .optional()?)
}

/// Background retries are per message. Opening a message bypasses this delay.
pub(crate) fn init_body_retries(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("CREATE TEMP TABLE body_retries(id INTEGER PRIMARY KEY, retry_at INTEGER NOT NULL)")
}

pub(crate) fn defer_bodies(conn: &Connection, ids: &[i64]) -> Result<()> {
    let now = crate::now();
    conn.execute("DELETE FROM body_retries WHERE retry_at<=?1",[now])?;
    conn.execute("INSERT OR REPLACE INTO body_retries SELECT value,?2 FROM json_each(?1)",
        params![serde_json::to_string(ids)?,now+120])?;
    Ok(())
}

/// Newest messages whose body is not downloaded yet: (message id, folder path, uid).
pub fn missing_bodies<'a>(
    db: impl Into<Turns<'a>>,
    account_id: i64,
    limit: u32,
    not_older_than: i64,
) -> Result<Vec<(i64, String, u32)>> {
    const PAGE: &str = "SELECT id, date FROM messages
         WHERE account_id = ?1 AND date >= ?2 AND date <= ?3 AND (date < ?3 OR id > ?4)
         ORDER BY date DESC, id LIMIT ?5";
    let (db, mut missing, mut after) = (db.into(), Vec::new(), Some((i64::MAX, 0)));
    while let (Some((date, id)), true) = (after, missing.len() < limit as usize) {
        after = db.turn(|conn| {
            let page = params![account_id, not_older_than, date, id, LOOKED_AT];
            let mut stmt = conn.prepare_cached(&format!(
                "WITH page AS ({PAGE}) SELECT p.id, f.path, mf.uid FROM page p
                   JOIN message_folders mf ON mf.message_id = p.id JOIN folders f ON f.id = mf.folder_id
                  WHERE f.missing_from_list=0 AND mf.uid IS NOT NULL
                    AND NOT EXISTS (SELECT 1 FROM body_retries r WHERE r.id=p.id AND r.retry_at>unixepoch())
                    AND NOT EXISTS (SELECT 1 FROM bodies b WHERE b.message_id = p.id)
                  ORDER BY p.date DESC, p.id"
            ))?;
            for row in stmt.query_map(page, |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
                // Multiple labels can point to one message. Its folder rows
                // are adjacent, and one UID suffices to fetch the body.
                let body = row?;
                if missing.last().is_none_or(|(id, _, _)| *id != body.0) {
                    missing.push(body);
                }
            }
            // Where the next part starts; nothing when this was the last.
            let mut stmt = conn.prepare_cached(&format!("SELECT date, id FROM ({PAGE}) LIMIT 1 OFFSET ?5 - 1"))?;
            Ok(stmt.query_row(page, |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
        })?;
    }
    missing.truncate(limit as usize);
    Ok(missing)
}

/// (messages with a body, all messages) for one account.
pub fn body_counts<'a>(db: impl Into<Turns<'a>>, account_id: i64) -> Result<(u32, u32)> {
    let (mut have, mut all) = (0, 0);
    db.into().ranges(|conn, (first, last)| {
        let (some, more): (u32, u32) = conn.query_row(
            "SELECT count(b.message_id), count(*) FROM messages m LEFT JOIN bodies b ON b.message_id = m.id
              WHERE m.id BETWEEN ?2 AND ?3 AND m.account_id = ?1",
            [account_id, first, last],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        (have, all) = (have + some, all + more);
        Ok(())
    })?;
    Ok((have, all))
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

/// Only bind a waiting move when the destination generation matches COPYUID.
pub fn bind_moved(conn: &Connection, id: i64, path: &str, generation: u32, uid: u32) -> Result<()> {
    conn.execute(
        "UPDATE message_folders SET uid=?4 WHERE message_id=?1 AND uid IS NULL
           AND folder_id IN (SELECT f.id FROM folders f JOIN messages m ON m.account_id=f.account_id
                WHERE m.id=?1 AND f.path=?2 AND f.uid_validity=?3
                  AND NOT EXISTS (SELECT 1 FROM message_folders mf WHERE mf.folder_id=f.id AND mf.uid=?4))",
        params![id, path, generation, uid],
    )?;
    Ok(())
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

/// The UIDs in a folder of the messages with these Message-IDs.
pub fn uids_with_message_ids(conn: &Connection, folder_id: i64, ids: &[String]) -> Result<Vec<u32>> {
    let mut stmt = conn.prepare(
        "SELECT mf.uid FROM message_folders mf JOIN messages m ON m.id = mf.message_id
          WHERE mf.folder_id = ?1 AND m.message_id = ?2",
    )?;
    let mut out = Vec::new();
    for id in ids {
        let mut rows = stmt.query(params![folder_id, id])?;
        while let Some(row) = rows.next()? {
            out.push(row.get(0)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::db::{insert_account, lock, turns_of_another, upsert_folder, Db};

    /// A folder of 100 messages whose UIDs are 1 to 100.
    fn shared() -> (Db, i64) {
        let mut conn = crate::store::open_in_memory().unwrap();
        let account = insert_account(&conn, "a@example.com", "A", "imap", &AccountSettings::default()).unwrap();
        let folder = upsert_folder(&conn, account, "INBOX", "Inbox", "inbox").unwrap();
        crate::sample_data::fill(&mut conn, account, folder, 100, 1_700_000_000).unwrap();
        conn.execute_batch("UPDATE message_folders SET uid = message_id; UPDATE messages SET unread = 1, flagged = 0;").unwrap();
        (Arc::new(Mutex::new(conn)), folder)
    }

    #[test]
    fn messages_gone_from_the_server_go_in_parts() {
        let (db, folder) = shared();
        let gone: Vec<u32> = (1..=90).collect();
        let (done, others) = turns_of_another(&db, || delete_uids(&db, folder, &gone));
        done.unwrap();
        assert!(others >= 5, "{others}");
        let left = local_uids(&lock(&db), folder).unwrap();
        assert_eq!(left, (91..=100).collect());
    }

    #[test]
    fn the_flags_of_a_large_folder_are_stored_in_parts() {
        let (db, folder) = shared();
        let flags: Vec<ServerFlags> = (1..=100)
            .map(|uid| ServerFlags { uid, unread: uid % 2 == 0, flagged: uid == 7, categories: (uid == 9).then(|| vec!["Work".to_string()]) })
            .collect();
        let (changed, others) = turns_of_another(&db, || store_server_flags(&db, folder, &flags));
        assert!(changed.unwrap());
        assert!(others >= 5, "{others}");
        assert!(!store_server_flags(&db, folder, &flags).unwrap(), "nothing is left to change");
        let conn = lock(&db);
        let count = |condition: &str| conn.query_row(&format!("SELECT count(*) FROM messages WHERE {condition}"), [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((count("unread"), count("flagged"), count("categories = '[\"Work\"]'")), (50, 1, 1));
    }

    #[test]
    fn bodies_are_counted_in_parts() {
        let (db, _) = shared();
        lock(&db).execute("DELETE FROM bodies WHERE message_id > 60", []).unwrap();
        let (counts, others) = turns_of_another(&db, || body_counts(&db, 1));
        assert_eq!(counts.unwrap(), (60, 100));
        assert!(others >= 2, "{others}");
        assert_eq!(body_counts(&db, 2).unwrap(), (0, 0));
    }

    #[test]
    fn missing_bodies_are_looked_for_in_parts_newest_first() {
        let (db, _) = shared();
        // Two in three have the same time, so that a part ends among equal times too.
        lock(&db).execute_batch("UPDATE messages SET date = 1000 + id / 3; DELETE FROM bodies WHERE message_id IN (3, 4, 50, 51, 98);").unwrap();
        let uids = |limit, not_older_than| missing_bodies(&db, 1, limit, not_older_than).unwrap().into_iter().map(|m| (m.0, m.2)).collect::<Vec<_>>();
        let (found, others) = turns_of_another(&db, || missing_bodies(&db, 1, 500, 0).unwrap());
        assert_eq!(found.iter().map(|m| m.0).collect::<Vec<_>>(), [98, 51, 50, 3, 4]);
        assert!(found.iter().all(|m| m.1 == "INBOX"));
        assert!(others >= 5, "{others}");
        assert_eq!(uids(2, 0), [(98, 98), (51, 51)]);
        assert_eq!(uids(500, 1016), [(98, 98), (51, 51), (50, 50)]);
        assert_eq!(missing_bodies(&db, 2, 500, 0).unwrap(), []);
    }
}
