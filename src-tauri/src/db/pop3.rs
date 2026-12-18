//! POP3 bookkeeping: which server messages were downloaded, their originals (compressed),
//! and which server copies should go.

use std::collections::HashSet;
use std::io::{Read, Write};

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use rusqlite::{params, Connection, OptionalExtension};

use super::{insert_message, upsert_folder, write_body, NewMessage, Turns};
use crate::error::Result;
use crate::parse::{parse_body, parse_header, Body, Header};

/// A POP3 server has one mailbox and no folders: the account's folders live here only.
pub fn add_pop3_folders(conn: &Connection, account_id: i64) -> Result<()> {
    for (path, role) in [
        ("INBOX", "inbox"),
        ("Drafts", "drafts"),
        ("Sent", "sent"),
        ("Archive", "archive"),
        ("Junk", "junk"),
        ("Trash", "trash"),
    ] {
        let name = if role == "inbox" { "Inbox" } else { path };
        upsert_folder(conn, account_id, path, name, role)?;
    }
    Ok(())
}

/// The server ids of every message this account ever downloaded and the server still has.
pub fn known_pop3_uids(conn: &Connection, account_id: i64) -> Result<HashSet<String>> {
    let mut stmt = conn.prepare("SELECT uid FROM pop3_messages WHERE account_id = ?1")?;
    let rows = stmt.query_map([account_id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn active_uids(conn: &Connection, account_id: i64) -> Result<HashSet<String>> {
    let mut stmt = conn.prepare("SELECT uid FROM pop3_messages WHERE account_id=?1 AND on_server=1")?;
    let rows = stmt.query_map([account_id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

// A lost QUIT reply leaves the UIDL ambiguous until we fetch it again.
// Keep this state on disk before sending QUIT, including across crashes.
const UNCERTAIN: i64 = 2;

pub(crate) fn set_quitting(conn: &Connection, account: i64, uids: &[String], pending: bool) -> Result<()> {
    crate::store::durable(conn, |conn| {
        let tx = conn.unchecked_transaction()?;
        for uid in uids {
            tx.execute("UPDATE pop3_messages SET on_server=?3 WHERE account_id=?1 AND uid=?2",
                params![account,uid,if pending { UNCERTAIN } else { 1 }])?;
        }
        Ok(tx.commit()?)
    })
}

pub(crate) fn uncertain_deletions(conn: &Connection, account: i64) -> Result<Vec<(String,Option<i64>)>> {
    let mut stmt = conn.prepare("SELECT uid,message_id FROM pop3_messages WHERE account_id=?1 AND on_server=?2")?;
    let rows = stmt.query_map(params![account,UNCERTAIN], |r| Ok((r.get(0)?,r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

// Spaces cannot occur in a server UIDL. Keep the original under a local key.
fn retire_collision(conn: &Connection, account: i64, uid: &str) -> Result<()> {
    conn.execute("UPDATE pop3_messages SET uid='local retired ' || message_id
        WHERE account_id=?1 AND uid=?2 AND on_server=0 AND message_id IS NOT NULL", params![account,uid])?;
    Ok(())
}

/// Store one downloaded message in a folder: header, text and original, all or nothing.
/// `header` is the one parsed from `raw`, with the Focused choice already applied.
pub fn store_pop3_download<'a>(
    db: impl Into<Turns<'a>>,
    account_id: i64,
    folder_id: i64,
    uid: &str,
    raw: &[u8],
    header: &Header,
    received: i64,
) -> Result<i64> {
    let kept = Kept { account_id, folder_id, uid: Some(uid), unread: true, on_server: true };
    store_original(db.into(), &kept, raw, header, received, || Ok(()))
}

/// File a sent message in this account's own Sent folder: POP3 has no server folders.
pub fn store_sent_copy<'a>(
    db: impl Into<Turns<'a>>,
    account_id: i64,
    folder_id: i64,
    raw: &[u8],
    sent: i64,
) -> Result<i64> {
    store_sent_copy_if_current(db, account_id, folder_id, raw, sent, || Ok(()))
}

/// A queued copy may outlive its account. Check after parsing, with the writer held.
pub(crate) fn store_sent_copy_if_current<'a>(
    db: impl Into<Turns<'a>>,
    account_id: i64,
    folder_id: i64,
    raw: &[u8],
    sent: i64,
    check_account: impl FnOnce() -> Result<()>,
) -> Result<i64> {
    // Kept under an id the server never lists, so never downloaded or deleted there.
    let kept = Kept { account_id, folder_id, uid: None, unread: false, on_server: false };
    store_original(db.into(), &kept, raw, &parse_header(raw), sent, check_account)
}

struct Kept<'a> {
    account_id: i64,
    folder_id: i64,
    /// The server's id; None for a copy made here.
    uid: Option<&'a str>,
    unread: bool,
    on_server: bool,
}

/// The message is parsed and packed before the database is taken: a large one takes a while.
fn store_original(
    db: Turns, k: &Kept, raw: &[u8], header: &Header, date: i64, check_account: impl FnOnce() -> Result<()>,
) -> Result<i64> {
    let body = parse_body(raw);
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::default());
    packed.write_all(raw)?;
    let packed = packed.finish()?;
    db.turn(|conn| {
        check_account()?;
        write_original(conn, k, (&packed, raw.len()), &body, header, date)
    })
}

fn write_original(conn: &Connection, k: &Kept, (packed, size): (&[u8], usize), body: &Body, header: &Header, date: i64) -> Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let id = insert_message(
        &tx,
        &NewMessage {
            account_id: k.account_id,
            folder_id: k.folder_id,
            uid: None,
            header,
            fallback_date: date,
            size: size as u32,
            unread: k.unread,
            flagged: false,
        },
    )?;
    write_body(&tx, id, body)?;
    if let Some(uid) = k.uid { retire_collision(&tx, k.account_id, uid)?; }
    tx.execute(
        "INSERT INTO pop3_messages (account_id, uid, message_id, raw, on_server) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![k.account_id, k.uid.map_or(format!("local sent {id}"), str::to_string), id, packed, k.on_server],
    )?;
    tx.commit()?;
    Ok(id)
}

/// The original of a downloaded message, as the server sent it.
pub fn pop3_original<'a>(db: impl Into<Turns<'a>>, message_id: i64) -> Result<Option<Vec<u8>>> {
    let packed: Option<Vec<u8>> = db.into().turn(|conn| {
        let sql = "SELECT raw FROM pop3_messages WHERE message_id = ?1 AND raw IS NOT NULL";
        Ok(conn.query_row(sql, [message_id], |r| r.get(0)).optional()?)
    })?;
    let Some(packed) = packed else { return Ok(None) };
    let mut raw = Vec::new();
    ZlibDecoder::new(&packed[..]).read_to_end(&mut raw)?;
    Ok(Some(raw))
}

/// Server ids whose copy should be deleted: the message is in Trash or gone from here.
pub fn server_deletions(conn: &Connection, account_id: i64) -> Result<Vec<String>> {
    // A round started with deletion enabled may have been superseded.
    let enabled: Option<bool> = conn.query_row(
        "SELECT json_extract(settings,'$.deleteFromServer') FROM accounts WHERE id=?1",
        [account_id], |r| r.get(0))?;
    if enabled == Some(false) { return Ok(Vec::new()); }
    let mut stmt = conn.prepare(
        "SELECT p.uid FROM pop3_messages p WHERE p.account_id = ?1 AND p.on_server = 1 AND (
           (p.message_id IS NULL AND p.keep_on_server = 0) OR EXISTS (
             SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id
             WHERE mf.message_id = p.message_id AND f.role = 'trash'))
         ORDER BY p.uid",
    )?;
    let rows = stmt.query_map([account_id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A message that will not be downloaded (too large): known, so never asked for again,
/// and never deleted on the server from here.
pub fn leave_on_server(conn: &Connection, account_id: i64, uid: &str) -> Result<()> {
    retire_collision(conn,account_id,uid)?;
    conn.execute(
        "INSERT OR IGNORE INTO pop3_messages (account_id, uid, keep_on_server) VALUES (?1, ?2, 1)",
        params![account_id, uid],
    )?;
    Ok(())
}

/// An interrupted deletion of mail whose original is gone here: never asked for again,
/// and never deleted on the server unchecked.
pub(crate) fn keep_unverified(conn: &Connection, account: i64, uid: &str) -> Result<()> {
    conn.execute("UPDATE pop3_messages SET on_server=1, keep_on_server=1 WHERE account_id=?1 AND uid=?2",
        params![account,uid])?;
    Ok(())
}

/// Whether a round has brought in the whole mailbox as it was at the start.
pub fn first_round_done(conn: &Connection, account_id: i64) -> Result<bool> {
    let done: i64 = conn.query_row(
        "SELECT count(*) FROM pop3_first_rounds WHERE account_id = ?1",
        [account_id],
        |r| r.get(0),
    )?;
    Ok(done > 0)
}

pub fn mark_first_round_done(conn: &Connection, account_id: i64) -> Result<()> {
    conn.execute("INSERT OR IGNORE INTO pop3_first_rounds (account_id) VALUES (?1)", [account_id])?;
    Ok(())
}

/// Record that the server no longer has these messages (deleted, or no longer listed).
/// Rows for messages gone from here too are dropped; they will not come back.
pub fn mark_off_server(conn: &Connection, account_id: i64, uids: &[String]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    for uid in uids {
        tx.execute(
            "UPDATE pop3_messages SET on_server = 0 WHERE account_id = ?1 AND uid = ?2",
            params![account_id, uid],
        )?;
    }
    tx.execute(
        "DELETE FROM pop3_messages WHERE account_id = ?1 AND on_server = 0 AND message_id IS NULL",
        [account_id],
    )?;
    Ok(tx.commit()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &[u8] = b"From: Ann <ann@example.com>\r\nTo: me@example.com\r\nSubject: Hi\r\n\r\nHello there\r\n";

    fn setup() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'me@example.com', 'Me', 'pop3');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (1, 1, 'INBOX', 'Inbox', 'inbox'), (2, 1, 'Trash', 'Trash', 'trash');",
        )
        .unwrap();
        conn
    }

    #[test]
    fn a_download_is_stored_with_its_text_and_its_original() {
        let mut conn = setup();
        let id = store_pop3_download(&mut conn, 1, 1, "u1", RAW, &parse_header(RAW), 5).unwrap();
        let (subject, plain): (String, String) = conn
            .query_row("SELECT m.subject, b.plain FROM messages m JOIN bodies b ON b.message_id = m.id WHERE m.id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(subject, "Hi");
        assert!(plain.contains("Hello there"));
        assert_eq!(pop3_original(&conn, id).unwrap().unwrap(), RAW);
        assert_eq!(known_pop3_uids(&conn, 1).unwrap(), HashSet::from(["u1".to_string()]));
    }

    #[test]
    fn the_original_is_stored_compressed() {
        let mut conn = setup();
        let big = [RAW, &b"same line again\r\n".repeat(2000)[..]].concat();
        store_pop3_download(&mut conn, 1, 1, "u1", &big, &parse_header(&big), 5).unwrap();
        let stored: usize = conn.query_row("SELECT length(raw) FROM pop3_messages", [], |r| r.get(0)).unwrap();
        assert!(stored < big.len() / 10, "{stored} bytes stored");
    }

    #[test]
    fn with_the_option_on_server_copies_go_for_messages_in_trash_or_deleted_here() {
        let mut conn = setup();
        conn.execute("UPDATE accounts SET settings = '{\"deleteFromServer\":true}'", []).unwrap();
        let kept = store_pop3_download(&mut conn, 1, 1, "kept", RAW, &parse_header(RAW), 5).unwrap();
        let trashed = store_pop3_download(&mut conn, 1, 1, "trashed", RAW, &parse_header(RAW), 5).unwrap();
        let gone = store_pop3_download(&mut conn, 1, 1, "gone", RAW, &parse_header(RAW), 5).unwrap();
        conn.execute("UPDATE message_folders SET folder_id = 2 WHERE message_id = ?1", [trashed]).unwrap();
        conn.execute("DELETE FROM messages WHERE id = ?1", [gone]).unwrap();
        assert_eq!(server_deletions(&conn, 1).unwrap(), vec!["gone", "trashed"]);
        let _ = kept;
    }

    #[test]
    fn off_server_messages_are_not_asked_again_and_gone_ones_are_forgotten() {
        let mut conn = setup();
        let trashed = store_pop3_download(&mut conn, 1, 1, "trashed", RAW, &parse_header(RAW), 5).unwrap();
        let gone = store_pop3_download(&mut conn, 1, 1, "gone", RAW, &parse_header(RAW), 5).unwrap();
        conn.execute("UPDATE message_folders SET folder_id = 2 WHERE message_id = ?1", [trashed]).unwrap();
        conn.execute("DELETE FROM messages WHERE id = ?1", [gone]).unwrap();
        mark_off_server(&conn, 1, &["trashed".into(), "gone".into()]).unwrap();
        assert!(server_deletions(&conn, 1).unwrap().is_empty());
        // The trashed message still has its original; the gone one is forgotten.
        assert!(pop3_original(&conn, trashed).unwrap().is_some());
        assert_eq!(known_pop3_uids(&conn, 1).unwrap(), HashSet::from(["trashed".to_string()]));
    }

    #[test]
    fn a_sent_copy_is_kept_here_read_and_never_deleted_on_the_server() {
        let mut conn = setup();
        conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (4, 1, 'Sent', 'Sent', 'sent')", []).unwrap();
        let id = store_sent_copy(&mut conn, 1, 4, RAW, 9).unwrap();
        assert_eq!(pop3_original(&conn, id).unwrap().unwrap(), RAW);
        let unread: bool = conn.query_row("SELECT unread FROM messages WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        assert!(!unread);
        conn.execute("DELETE FROM messages WHERE id = ?1", [id]).unwrap();
        assert!(server_deletions(&conn, 1).unwrap().is_empty());
        mark_off_server(&conn, 1, &[]).unwrap();
        assert!(known_pop3_uids(&conn, 1).unwrap().is_empty());
    }

    #[test]
    fn a_new_pop3_account_gets_its_own_folders() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'a@x.test', 'A', 'pop3')", []).unwrap();
        add_pop3_folders(&conn, 1).unwrap();
        add_pop3_folders(&conn, 1).unwrap();
        let mut stmt = conn.prepare("SELECT role FROM folders WHERE account_id = 1 ORDER BY id").unwrap();
        let roles: Vec<String> = stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(roles, ["inbox", "drafts", "sent", "archive", "junk", "trash"]);
    }

    fn delete_for_good(conn: &Connection, id: i64) {
        conn.execute("DELETE FROM messages WHERE id = ?1", [id]).unwrap();
    }

    #[test]
    fn deleted_for_good_with_the_option_off_the_server_copy_stays_and_the_original_goes() {
        let mut conn = setup();
        let id = store_pop3_download(&mut conn, 1, 1, "u1", RAW, &parse_header(RAW), 5).unwrap();
        delete_for_good(&conn, id);
        // Turning the option on later does not reach back to it.
        conn.execute("UPDATE accounts SET settings = '{\"deleteFromServer\":true}'", []).unwrap();
        assert!(server_deletions(&conn, 1).unwrap().is_empty());
        let raw: Option<Vec<u8>> = conn.query_row("SELECT raw FROM pop3_messages WHERE uid = 'u1'", [], |r| r.get(0)).unwrap();
        assert_eq!(raw, None, "the original is not kept once the message is deleted");
        assert!(known_pop3_uids(&conn, 1).unwrap().contains("u1"), "and it is not downloaded again");
    }

    #[test]
    fn deleted_for_good_with_the_option_on_the_server_copy_goes_too() {
        let mut conn = setup();
        conn.execute("UPDATE accounts SET settings = '{\"deleteFromServer\":true}'", []).unwrap();
        let id = store_pop3_download(&mut conn, 1, 1, "u1", RAW, &parse_header(RAW), 5).unwrap();
        delete_for_good(&conn, id);
        assert_eq!(server_deletions(&conn, 1).unwrap(), ["u1"]);
    }

    #[test]
    fn a_message_left_on_the_server_is_never_downloaded_or_deleted_there() {
        let conn = setup();
        conn.execute("UPDATE accounts SET settings = '{\"deleteFromServer\":true}'", []).unwrap();
        leave_on_server(&conn, 1, "big").unwrap();
        assert!(known_pop3_uids(&conn, 1).unwrap().contains("big"));
        assert!(server_deletions(&conn, 1).unwrap().is_empty());
    }

    #[test]
    fn the_first_round_is_remembered() {
        let conn = setup();
        assert!(!first_round_done(&conn, 1).unwrap());
        mark_first_round_done(&conn, 1).unwrap();
        mark_first_round_done(&conn, 1).unwrap();
        assert!(first_round_done(&conn, 1).unwrap());
    }

    /// Packing and unpacking a large message takes a while: the database is free meanwhile.
    #[test]
    fn a_large_original_is_packed_and_unpacked_without_holding_the_database() {
        let db: crate::db::Db = std::sync::Arc::new(std::sync::Mutex::new(setup()));
        let mut big = RAW.to_vec();
        let mut random = crate::sample_data::Rng::new(1);
        big.extend((0..2_000_000).map(|_| b"abcdefghijklmnop"[random.below(16)]));
        let packed = crate::db::turns_of_another(&db, || store_pop3_download(&db, 1, 1, "u1", &big, &parse_header(&big), 5));
        assert!(packed.1 >= 5, "{}", packed.1);
        assert_eq!(pop3_original(&db, packed.0.unwrap()).unwrap().unwrap(), big);
    }
}
