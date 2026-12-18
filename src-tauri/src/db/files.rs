//! Attached files: their text, what is still to be read, and what a day's downloads have cost.

use rusqlite::{params, Connection, OptionalExtension};

use super::Turns;
use crate::error::Result;
use crate::extract::{first_status, FileText, Status};
use crate::parse::AttachmentMeta;

/// Larger messages are not downloaded again for their files.
pub const LONGEST_MESSAGE: i64 = 35 * 1024 * 1024;

/// Why an account downloads no more that day.
pub const LIMIT_REACHED: i64 = 1;
pub const SERVER_REFUSED: i64 = 2;

/// After so many downloads without a result a file counts as one that cannot be read.
const MOST_TRIES: i64 = 5;

/// How many bits of a `file_text` id number the pages of one message's files.
pub const PAGE_BITS: i64 = 20;

/// How many bytes of text one turn stores, and the most that one row holds.
const STORED: usize = 16_000;
/// How many rows of old text one turn deletes.
const DELETED: i64 = 8;
/// How many messages one turn looks at for files that are still to be read.
const LOOKED_AT: i64 = if cfg!(test) { 40 } else { 2_000 };

/// With a message `m` and its file `a`: it may be downloaded again, as it is on an IMAP server, not
/// too large, and not kept here. `?1` and `?2` are a `FileRange`, `?3` is the largest size.
const REMOTE: &str = "JOIN message_folders mf ON mf.message_id = m.id AND mf.uid IS NOT NULL
     JOIN folders f ON f.id = mf.folder_id
    WHERE (a.text_status = 'waiting' OR a.text_tries > 0) AND m.date >= ?1 AND m.date < ?2 AND m.size <= ?3
      AND NOT EXISTS (SELECT 1 FROM pop3_messages p WHERE p.message_id = m.id AND p.raw IS NOT NULL)";

/// The messages of an account with their files, when only a few dates are looked at.
const BY_DATE: &str = "FROM messages m INDEXED BY messages_by_date
     CROSS JOIN attachments a INDEXED BY attachments_to_read ON a.message_id = m.id";

/// Dates in Unix seconds: the first one, and the first one after the range.
pub type FileRange = (i64, i64);

/// An attachment and its place in the original message.
#[derive(Clone, Debug, PartialEq)]
pub struct AttachedFile {
    pub id: i64,
    pub message_id: i64,
    /// Its place among the files of the message.
    pub position: usize,
    pub name: String,
    pub mime_type: String,
    pub size: i64,
}

impl AttachedFile {
    /// True when this is what the message holds at that place.
    pub fn matches(&self, position: usize, meta: &AttachmentMeta) -> bool {
        self.position == position && self.name == meta.name && self.size == meta.size
    }
}

/// A message to download again, and where the server has it.
#[derive(Debug, PartialEq)]
pub struct Remote {
    pub message_id: i64,
    pub folder_path: String,
    pub uid: u32,
    pub size: i64,
}

/// Says what is known of the files stored before their text was read, a few at a time. Gives how
/// many were looked at.
pub fn classify_files(conn: &mut Connection, limit: u32) -> Result<usize> {
    let tx = conn.transaction()?;
    let files: Vec<(i64, String, String, i64)> = tx
        .prepare_cached("SELECT id, name, mime_type, size FROM attachments WHERE text_status IS NULL ORDER BY id LIMIT ?1")?
        .query_map([limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, name, mime, size) in &files {
        tx.prepare_cached("UPDATE attachments SET text_status = ?2 WHERE id = ?1")?
            .execute(params![id, first_status(name, mime, *size)])?;
    }
    tx.commit()?;
    Ok(files.len())
}

/// Files can also belong to local mail with no IMAP location.
pub(crate) fn message_account(conn: &Connection, message_id: i64) -> Result<Option<i64>> {
    Ok(conn.query_row("SELECT account_id FROM messages WHERE id = ?1", [message_id], |r| r.get(0)).optional()?)
}

/// The files of a message that are still to be read.
pub fn waiting_files(conn: &Connection, message_id: i64) -> Result<Vec<AttachedFile>> {
    files_with_status(conn, message_id, "waiting")
}

pub fn scanned_files(conn: &Connection, message_id: i64) -> Result<Vec<AttachedFile>> {
    files_with_status(conn, message_id, "scan")
}

fn files_with_status(conn: &Connection, message_id: i64, wanted: &str) -> Result<Vec<AttachedFile>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, name, mime_type, size, coalesce(text_status, '') FROM attachments WHERE message_id = ?1 ORDER BY id",
    )?;
    let rows = stmt.query_map([message_id], |r| {
        let file = AttachedFile { id: r.get(0)?, message_id, position: 0, name: r.get(1)?, mime_type: r.get(2)?, size: r.get(3)? };
        Ok((file, r.get::<_, String>(4)?))
    })?;
    let mut files = Vec::new();
    for (position, row) in rows.enumerate() {
        let (file, status) = row?;
        if status == wanted {
            files.push(AttachedFile { position, ..file });
        }
    }
    Ok(files)
}

/// Stores what reading a file gave, a part at a time; the file counts as read with the last one.
/// False when the file is no longer there as it was read: its id may have been given to another
/// one meanwhile.
pub fn save_file_text<'a>(db: impl Into<Turns<'a>>, file: &AttachedFile, read: &FileText) -> Result<bool> {
    save_file_text_if_current(db.into(), file, read, |_| Ok(true))
}

/// Each turn releases the writer, so check again before every deletion and insertion.
pub(crate) fn save_file_text_if_current(
    db: Turns<'_>, file: &AttachedFile, read: &FileText, current: impl Fn(&Connection) -> Result<bool>,
) -> Result<bool> {
    loop {
        let removed = db.turn(|conn| {
            if !current(conn)? { return Ok(None) }
            forget_text(conn, file).map(Some)
        })?;
        match removed {
            None => return Ok(false),
            Some(0) => break,
            Some(_) => continue,
        }
    }
    let pieces = pieces(read);
    let (mut rest, mut before) = (&pieces[..], None);
    while !rest.is_empty() {
        let mut size = 0;
        let fit = rest.iter().take_while(|(_, text)| {
            size += text.len();
            size <= STORED
        });
        let (now, later) = rest.split_at(fit.count().max(1));
        let Some(last) = db.turn(|conn| {
            if !current(conn)? { return Ok(None) }
            add_text(conn, file, before, now, later.is_empty().then_some(read.status))
        })? else {
            return Ok(false);
        };
        before = Some(last);
        rest = later;
    }
    Ok(true)
}

/// Deletes some of the text an earlier reading stored, and says how many rows.
fn forget_text(conn: &Connection, file: &AttachedFile) -> Result<usize> {
    let sql = "DELETE FROM file_text WHERE id IN (SELECT id FROM file_text WHERE attachment_id = ?1 LIMIT ?2)
                  AND EXISTS (SELECT 1 FROM attachments WHERE id = ?1 AND message_id = ?3 AND name = ?4 AND size = ?5)";
    Ok(conn.prepare_cached(sql)?.execute(params![file.id, DELETED, file.message_id, file.name, file.size])?)
}

/// What is stored of a file: its page and text, with a long one in several pieces.
fn pieces(read: &FileText) -> Vec<(Option<u32>, &str)> {
    let mut pieces = Vec::new();
    for part in read.parts.iter().filter(|part| !part.text.trim().is_empty()) {
        let mut text = part.text.as_str();
        while text.len() > STORED {
            let start = &text[..text.floor_char_boundary(STORED)];
            // Between two paragraphs if there are any, or else between lines or words.
            let cut = ["\n\n", "\n", " "].iter().find_map(|gap| start.rfind(gap).filter(|at| *at >= STORED / 2).map(|at| at + gap.len()));
            let (piece, rest) = text.split_at(cut.unwrap_or(start.len()));
            pieces.push((part.page, piece));
            text = rest;
        }
        pieces.push((part.page, text));
    }
    if pieces.is_empty() {
        // A file without any text is still found by its name.
        pieces.push((None, ""));
    }
    pieces
}

/// Adds pieces to the text of a file, whose last one so far is `before`, and gives the id of the new
/// last one. `status` comes with the end of the file. None when the file or its text has gone.
fn add_text(conn: &Connection, file: &AttachedFile, before: Option<i64>, pieces: &[(Option<u32>, &str)], mut status: Option<Status>) -> Result<Option<i64>> {
    let tx = conn.unchecked_transaction()?;
    let there: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM attachments WHERE id = ?1 AND message_id = ?2 AND name = ?3 AND size = ?4)
            AND (?5 IS NULL OR EXISTS (SELECT 1 FROM file_text WHERE id = ?5 AND attachment_id = ?1))",
        params![file.id, file.message_id, file.name, file.size, before],
        |r| r.get(0),
    )?;
    if !there {
        return Ok(None);
    }
    let (first, last) = (file.message_id << PAGE_BITS, ((file.message_id + 1) << PAGE_BITS) - 1);
    let mut next: i64 = tx.query_row(
        "SELECT coalesce(max(id) + 1, ?1) FROM file_text WHERE id BETWEEN ?1 AND ?2",
        [first, last],
        |r| r.get(0),
    )?;
    for (nth, (page, text)) in pieces.iter().enumerate() {
        if next > last {
            status = Some(Status::Partial);
            break;
        }
        let name = if before.is_none() && nth == 0 { file.name.as_str() } else { "" };
        tx.prepare_cached("INSERT INTO file_text (id, attachment_id, page, text) VALUES (?1, ?2, ?3, ?4)")?
            .execute(params![next, file.id, page, text])?;
        tx.prepare_cached("INSERT INTO file_index (rowid, name, text) VALUES (?1, ?2, ?3)")?.execute(params![next, name, text])?;
        next += 1;
    }
    if let Some(status) = status {
        tx.execute("UPDATE attachments SET text_status = ?2 WHERE id = ?1", params![file.id, status.name()])?;
    }
    tx.commit()?;
    Ok(Some(next - 1))
}

/// Looks through the dates of a range, newest first, until `find` has given `limit` messages. It is
/// asked for a few dates at a time, each in a turn of its own.
fn newest<T>(db: Turns, account_id: i64, range: FileRange, limit: usize, find: impl Fn(&Connection, FileRange) -> Result<Vec<T>>) -> Result<Vec<T>> {
    let (mut found, mut until) = (Vec::new(), range.1);
    while found.len() < limit {
        let (some, from) = db.turn(|conn| {
            let from: Option<i64> = conn
                .prepare_cached(
                    "SELECT min(date) FROM (SELECT date FROM messages WHERE account_id = ?1 AND date >= ?2 AND date < ?3
                      ORDER BY date DESC LIMIT ?4)",
                )?
                .query_row([account_id, range.0, until, LOOKED_AT], |r| r.get(0))?;
            Ok((from.map(|from| find(conn, (from, until))).transpose()?, from))
        })?;
        found.extend(some.into_iter().flatten());
        let Some(from) = from else { break };
        until = from;
    }
    found.truncate(limit);
    Ok(found)
}

/// A pending PDF in the user's download range. The caller has already
/// restricted the message to the permitted results of a report.
pub fn pending_pdf(conn: &Connection, id: i64, (from, until): FileRange) -> Result<Option<(i64, Remote)>> {
    let sql = format!("SELECT m.account_id, f.path, mf.uid, m.size FROM messages m
        JOIN attachments a ON a.message_id = m.id {REMOTE} AND m.id = ?4 AND a.text_status = 'waiting'
        AND (a.name LIKE '%.pdf' OR a.mime_type = 'application/pdf') LIMIT 1");
    Ok(conn.query_row(&sql, params![from, until, LONGEST_MESSAGE, id], |r| {
        Ok((r.get(0)?, Remote { message_id: id, folder_path: r.get(1)?, uid: r.get(2)?, size: r.get(3)? }))
    }).optional()?)
}

/// The next messages of an account to download again for their files, newest first. `without` are
/// those whose files are being read already.
pub fn files_to_fetch<'a>(db: impl Into<Turns<'a>>, account_id: i64, range: FileRange, without: &[i64], limit: usize) -> Result<Vec<Remote>> {
    let without = serde_json::json!(without).to_string();
    newest(db.into(), account_id, range, limit, |conn, (from, until)| {
        // With min() the other columns come from the row that holds it: one folder for each message.
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT m.id, f.path, mf.uid, m.size, min(f.id) {BY_DATE} {REMOTE} AND a.text_status = 'waiting'
                AND m.account_id = ?4 AND m.id NOT IN (SELECT value FROM json_each(?5))
              GROUP BY m.id ORDER BY m.date DESC, m.id DESC"
        ))?;
        let rows = stmt.query_map(params![from, until, LONGEST_MESSAGE, account_id, without], |r| {
            Ok(Remote { message_id: r.get(0)?, folder_path: r.get(1)?, uid: r.get(2)?, size: r.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    })
}

/// The messages whose original is kept here and that have files still to be read, newest first.
pub fn kept_files_to_read<'a>(db: impl Into<Turns<'a>>, account_id: i64, without: &[i64], limit: usize) -> Result<Vec<i64>> {
    let without = serde_json::json!(without).to_string();
    newest(db.into(), account_id, (i64::MIN, i64::MAX), limit, |conn, (from, until)| {
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT DISTINCT m.id {BY_DATE}
               JOIN pop3_messages p ON p.message_id = m.id AND p.raw IS NOT NULL
              WHERE (a.text_status = 'waiting' OR a.text_tries > 0) AND a.text_status = 'waiting' AND m.account_id = ?1
                AND m.date >= ?2 AND m.date < ?3 AND m.id NOT IN (SELECT value FROM json_each(?4))
              ORDER BY m.date DESC, m.id DESC"
        ))?;
        let rows = stmt.query_map(params![account_id, from, until, without], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    })
}

/// Notes that a message is downloaded for its files. False when that was done too often without
/// any result: its files then count as broken.
pub fn count_try(conn: &Connection, message_id: i64) -> Result<bool> {
    let tries: i64 = conn.query_row(
        "SELECT coalesce(max(text_tries), 0) FROM attachments WHERE message_id = ?1 AND text_status = 'waiting'",
        [message_id],
        |r| r.get(0),
    )?;
    if tries >= MOST_TRIES {
        give_up_files(conn, message_id)?;
        return Ok(false);
    }
    conn.execute(
        "UPDATE attachments SET text_tries = text_tries + 1 WHERE message_id = ?1 AND text_status = 'waiting'",
        [message_id],
    )?;
    Ok(true)
}

/// Takes a download back that says nothing about the message: the server refused all of them, or
/// the files could not be read here.
pub fn forget_try(conn: &Connection, message_id: i64) -> Result<()> {
    conn.execute(
        "UPDATE attachments SET text_tries = text_tries - 1
          WHERE message_id = ?1 AND text_status = 'waiting' AND text_tries > 0",
        [message_id],
    )?;
    Ok(())
}

/// The files of a message that are still to be read cannot be had.
pub fn give_up_files(conn: &Connection, message_id: i64) -> Result<()> {
    conn.execute(
        "UPDATE attachments SET text_status = 'broken' WHERE message_id = ?1 AND text_status = 'waiting'",
        [message_id],
    )?;
    Ok(())
}

/// What an account has downloaded on a day, and why it stopped if it did.
pub fn file_budget(conn: &Connection, account_id: i64, day: &str) -> Result<(i64, i64)> {
    let row = conn
        .query_row("SELECT bytes, stopped FROM file_budget WHERE account_id = ?1 AND day = ?2", params![account_id, day], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    Ok(row.unwrap_or_default())
}

/// Takes `bytes` out of what an account may download on a day. False when they do not fit any
/// more, or the account has stopped for the day: then nothing may be downloaded.
pub fn spend(conn: &Connection, account_id: i64, day: &str, bytes: i64, most: i64) -> Result<bool> {
    let (spent, stopped) = file_budget(conn, account_id, day)?;
    if stopped != 0 {
        return Ok(false);
    }
    if spent + bytes > most {
        stop_for_day(conn, account_id, day, LIMIT_REACHED)?;
        return Ok(false);
    }
    set_budget(conn, account_id, day, spent + bytes, 0)?;
    Ok(true)
}

pub fn stop_for_day(conn: &Connection, account_id: i64, day: &str, why: i64) -> Result<()> {
    let (spent, _) = file_budget(conn, account_id, day)?;
    set_budget(conn, account_id, day, spent, why)
}

/// Why downloads stopped on a day, if they did for any account.
pub fn stopped_on(conn: &Connection, day: &str) -> Result<Option<i64>> {
    let sql = "SELECT min(stopped) FROM file_budget WHERE day = ?1 AND stopped != 0";
    Ok(conn.query_row(sql, [day], |r| r.get(0))?)
}

fn set_budget(conn: &Connection, account_id: i64, day: &str, bytes: i64, stopped: i64) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO file_budget (account_id, day, bytes, stopped) VALUES (?1, ?2, ?3, ?4)",
        params![account_id, day, bytes, stopped],
    )?;
    Ok(())
}

/// Of the messages in range that need a download for their files: how many are done, and how many
/// there are. New mail whose files were read as it arrived is not among them.
pub fn files_progress<'a>(db: impl Into<Turns<'a>>, range: FileRange) -> Result<(i64, i64)> {
    let (mut done, mut all) = (0, 0);
    db.into().ranges(|conn, (first, last)| {
        let (more, of): (i64, i64) = conn
            .prepare_cached(&format!(
                "SELECT coalesce(sum(NOT waits), 0), count(*) FROM (SELECT max(a.text_status = 'waiting') AS waits
                   FROM attachments a INDEXED BY attachments_to_read JOIN messages m ON m.id = a.message_id {REMOTE}
                    AND a.message_id BETWEEN ?4 AND ?5 GROUP BY m.id)"
            ))?
            .query_row([range.0, range.1, LONGEST_MESSAGE, first, last], |r| Ok((r.get(0)?, r.get(1)?)))?;
        done += more;
        all += of;
        Ok(())
    })?;
    Ok((done, all))
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use crate::extract::Part;
    use crate::parse::Body;

    const ALL: FileRange = (i64::MIN, i64::MAX);

    fn mailbox() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        for account in [1, 2] {
            conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (?1, 'katy' || ?1 || '@example.com', 'Katy', 'imap')", [account]).unwrap();
            conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (?1 * 10, ?1, 'INBOX', 'Inbox', 'inbox'), (?1 * 10 + 1, ?1, 'Work', 'Work', 'custom')", [account]).unwrap();
        }
        conn
    }

    /// A message from the server with these files, named by kind.
    fn add(conn: &mut Connection, id: i64, account: i64, date: i64, files: &[&str]) {
        conn.execute("INSERT INTO messages (id, account_id, date, size) VALUES (?1, ?2, ?3, 5000)", [id, account, date]).unwrap();
        conn.execute("INSERT INTO message_folders (message_id, folder_id, uid) VALUES (?1, ?2, ?1)", [id, account * 10]).unwrap();
        conn.execute("INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (?1, '', '', '', '')", [id]).unwrap();
        save_body(conn, id, &body(files)).unwrap();
    }

    fn body(files: &[&str]) -> Body {
        let attachments = files
            .iter()
            .map(|name| AttachmentMeta { name: name.to_string(), mime_type: "application/octet-stream".into(), size: 100 })
            .collect();
        Body { plain: "See the file.".into(), attachments, ..Body::default() }
    }

    fn text(pages: &[&str]) -> FileText {
        let parts = pages.iter().zip(1..).map(|(text, page)| Part { page: Some(page), text: text.to_string() });
        FileText { status: Status::Read, parts: parts.collect() }
    }

    fn store(conn: &mut Connection, id: i64, pages: &[&str]) {
        for file in waiting_files(conn, id).unwrap() {
            assert!(save_file_text(&mut *conn, &file, &text(pages)).unwrap());
        }
    }

    fn hits(conn: &Connection, word: &str) -> Vec<i64> {
        let mut stmt = conn.prepare("SELECT rowid FROM file_index WHERE file_index MATCH ?1 ORDER BY rowid").unwrap();
        let rows = stmt.query_map([word], |r| r.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }

    fn rows(conn: &Connection) -> i64 {
        conn.query_row("SELECT count(*) FROM file_text", [], |r| r.get(0)).unwrap()
    }

    fn statuses(conn: &Connection, id: i64) -> Vec<String> {
        let mut stmt = conn.prepare("SELECT coalesce(text_status, '-') FROM attachments WHERE message_id = ?1 ORDER BY id").unwrap();
        let rows = stmt.query_map([id], |r| r.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }

    fn ids(conn: &Connection, range: FileRange) -> Vec<i64> {
        files_to_fetch(conn, 1, range, &[], 50).unwrap().iter().map(|m| m.message_id).collect()
    }

    #[test]
    fn the_text_of_a_file_goes_with_its_message_its_account_and_its_body() {
        let mut conn = mailbox();
        for id in [1, 2, 3, 4] {
            add(&mut conn, id, if id == 2 { 2 } else { 1 }, id, &["lease.pdf"]);
            store(&mut conn, id, &["rent of the flat", "deposit"]);
        }
        assert_eq!(hits(&conn, "rent").len(), 4);
        delete_message(&conn, 1).unwrap();
        assert_eq!(hits(&conn, "rent"), [2 << PAGE_BITS, 3 << PAGE_BITS, 4 << PAGE_BITS]);
        delete_account(&conn, 2).unwrap();
        assert_eq!(hits(&conn, "deposit"), [(3 << PAGE_BITS) + 1, (4 << PAGE_BITS) + 1]);
        conn.execute("DELETE FROM bodies WHERE message_id = 3", []).unwrap();
        assert_eq!((hits(&conn, "deposit").len(), hits(&conn, "lease").len()), (1, 1));
        assert_eq!(statuses(&conn, 3), ["waiting"], "it can be read again when the text comes back");
        save_body(&mut conn, 4, &body(&["other.pdf"])).unwrap();
        assert_eq!((hits(&conn, "deposit").len(), hits(&conn, "lease").len(), rows(&conn)), (0, 0, 0));
    }

    #[test]
    fn each_page_is_stored_and_the_name_is_found_once() {
        let mut conn = mailbox();
        add(&mut conn, 7, 1, 1, &["photo.jpg", "lease.pdf", "scan.pdf"]);
        let files = waiting_files(&conn, 7).unwrap();
        assert_eq!(files.iter().map(|f| (f.position, f.name.as_str())).collect::<Vec<_>>(), [(1, "lease.pdf"), (2, "scan.pdf")]);
        assert!(save_file_text(&mut conn, &files[0], &text(&["first", " ", "third"])).unwrap());
        assert!(save_file_text(&mut conn, &files[1], &FileText::empty(Status::Scan)).unwrap());
        let first = 7 << PAGE_BITS;
        assert_eq!((hits(&conn, "lease"), hits(&conn, "third"), hits(&conn, "scan")), (vec![first], vec![first + 1], vec![first + 2]));
        assert_eq!(statuses(&conn, 7), ["nothing", "read", "scan"]);
        // Reading it once more replaces the text.
        assert!(save_file_text(&mut conn, &files[0], &text(&["again"])).unwrap());
        assert_eq!((hits(&conn, "first"), hits(&conn, "again")), (vec![], vec![first + 3]));
    }

    #[test]
    fn text_is_not_stored_for_a_file_that_is_no_longer_the_same() {
        let mut conn = mailbox();
        add(&mut conn, 1, 1, 1, &["a.pdf"]);
        let file = waiting_files(&conn, 1).unwrap().remove(0);
        save_body(&mut conn, 1, &body(&["b.pdf"])).unwrap();
        assert!(!save_file_text(&mut conn, &file, &text(&["secret"])).unwrap());
        assert_eq!((rows(&conn), hits(&conn, "secret")), (0, vec![]));
    }

    #[test]
    fn the_pages_of_one_message_never_run_into_the_next() {
        let mut conn = mailbox();
        add(&mut conn, 1, 1, 1, &["a.pdf", "b.pdf"]);
        let files = waiting_files(&conn, 1).unwrap();
        conn.execute("INSERT INTO file_text (id, attachment_id, text) VALUES (?1, ?2, '')", [(2 << PAGE_BITS) - 2, files[0].id]).unwrap();
        assert!(save_file_text(&mut conn, &files[1], &text(&["one", "two", "three"])).unwrap());
        assert_eq!((hits(&conn, "one"), hits(&conn, "two")), (vec![(2 << PAGE_BITS) - 1], vec![]));
        assert_eq!(statuses(&conn, 1), ["waiting", "partial"]);
    }

    #[test]
    fn files_stored_by_an_older_version_are_looked_at_once() {
        let mut conn = mailbox();
        add(&mut conn, 1, 1, 1, &["a.pdf", "b.jpg", "c.zip"]);
        conn.execute("UPDATE attachments SET text_status = NULL", []).unwrap();
        assert!(ids(&conn, ALL).is_empty());
        assert_eq!([2, 2, 2].map(|limit| classify_files(&mut conn, limit).unwrap()), [2, 1, 0]);
        assert_eq!(statuses(&conn, 1), ["waiting", "nothing", "unsupported"]);
        assert_eq!(ids(&conn, ALL), [1]);
    }

    #[test]
    fn messages_to_fetch_are_the_ones_a_download_helps_newest_first_and_once_each() {
        let mut conn = mailbox();
        for (id, date, files) in [
            (1, 100, vec!["a.pdf", "b.pdf"]),
            (2, 300, vec!["a.docx"]),
            (3, 200, vec!["photo.jpg"]),
            (4, 400, vec!["big.pdf"]),
            (5, 500, vec!["kept.pdf"]),
            (6, 600, vec!["local.pdf"]),
        ] {
            add(&mut conn, id, 1, date, &files);
        }
        add(&mut conn, 7, 2, 700, &["other account.pdf"]);
        conn.execute("UPDATE messages SET size = ?1 WHERE id = 4", [LONGEST_MESSAGE + 1]).unwrap();
        conn.execute("INSERT INTO pop3_messages (account_id, uid, message_id, raw, on_server) VALUES (1, 'x', 5, x'00', 0)", []).unwrap();
        conn.execute("UPDATE message_folders SET uid = NULL WHERE message_id = 6", []).unwrap();
        // Filed in two folders, as a message with a Gmail label is.
        conn.execute("INSERT INTO message_folders (message_id, folder_id, uid) VALUES (2, 11, 77)", []).unwrap();
        assert_eq!(ids(&conn, ALL), [2, 1]);
        assert_eq!(files_to_fetch(&conn, 1, ALL, &[], 1).unwrap(), [Remote { message_id: 2, folder_path: "INBOX".into(), uid: 2, size: 5000 }]);
        assert_eq!(files_to_fetch(&conn, 1, ALL, &[2], 50).unwrap().len(), 1);
        assert_eq!((ids(&conn, (100, 300)), ids(&conn, (101, 301))), (vec![1], vec![2]));
        assert_eq!(kept_files_to_read(&conn, 1, &[], 50).unwrap(), [5]);
        assert!(kept_files_to_read(&conn, 1, &[5], 50).unwrap().is_empty());
    }

    #[test]
    fn progress_counts_messages_in_range_that_need_a_download() {
        let mut conn = mailbox();
        for id in [1, 2, 3] {
            add(&mut conn, id, 1, id * 100, &["a.pdf", "b.pdf"]);
        }
        // Read as it arrived: nothing had to be downloaded again.
        store(&mut conn, 3, &["text"]);
        assert_eq!(files_progress(&conn, ALL).unwrap(), (0, 2));
        assert!(count_try(&conn, 2).unwrap());
        let files = waiting_files(&conn, 2).unwrap();
        save_file_text(&mut conn, &files[0], &text(&["text"])).unwrap();
        assert_eq!(files_progress(&conn, ALL).unwrap(), (0, 2), "one file of it is still to be read");
        store(&mut conn, 2, &["text"]);
        assert_eq!(files_progress(&conn, ALL).unwrap(), (1, 2));
        assert_eq!(files_progress(&conn, (200, 300)).unwrap(), (1, 1));
        assert_eq!(files_progress(&conn, (300, 100)).unwrap(), (0, 0));
    }

    #[test]
    fn a_message_is_not_tried_for_ever() {
        let mut conn = mailbox();
        add(&mut conn, 1, 1, 1, &["a.pdf"]);
        let tries = (0..7).take_while(|_| count_try(&conn, 1).unwrap()).count() as i64;
        assert_eq!((tries, statuses(&conn, 1)), (MOST_TRIES, vec!["broken".to_string()]));
        assert!(ids(&conn, ALL).is_empty());
        assert_eq!(files_progress(&conn, ALL).unwrap(), (1, 1));
    }

    #[test]
    fn what_a_day_may_download_is_counted_for_each_account() {
        let conn = mailbox();
        assert!(spend(&conn, 1, "2026-10-01", 60, 100).unwrap());
        assert!(spend(&conn, 1, "2026-10-01", 40, 100).unwrap());
        assert!(spend(&conn, 2, "2026-10-01", 90, 100).unwrap());
        assert!(!spend(&conn, 1, "2026-10-01", 1, 100).unwrap());
        assert_eq!(file_budget(&conn, 1, "2026-10-01").unwrap(), (100, LIMIT_REACHED));
        assert!(!spend(&conn, 1, "2026-10-01", 0, 1000).unwrap(), "it stopped for the day");
        assert!(spend(&conn, 1, "2026-10-02", 60, 100).unwrap());
        stop_for_day(&conn, 1, "2026-10-02", SERVER_REFUSED).unwrap();
        assert!(!spend(&conn, 1, "2026-10-02", 1, 100).unwrap());
        assert_eq!(file_budget(&conn, 1, "2026-10-02").unwrap(), (60, SERVER_REFUSED));
        delete_account(&conn, 1).unwrap();
        assert_eq!(file_budget(&conn, 1, "2026-10-02").unwrap(), (0, 0));
    }

    fn shared(conn: Connection) -> Db {
        std::sync::Arc::new(std::sync::Mutex::new(conn))
    }

    #[test]
    fn storing_a_long_text_leaves_the_database_to_others_in_between() {
        let mut conn = mailbox();
        add(&mut conn, 1, 1, 1, &["book.pdf", "notes.txt"]);
        let files = waiting_files(&conn, 1).unwrap();
        let db = shared(conn);
        let page = "word ".repeat(1_300);
        let book = text(&vec![page.as_str(); 300]);
        let (saved, others) = turns_of_another(&db, || save_file_text(&db, &files[0], &book).unwrap());
        assert!(saved && others >= 30, "{others}");
        // One text without pages is as long, and is stored again over the first.
        let notes = FileText { status: Status::Partial, parts: vec![Part { page: None, text: "line of words\n".repeat(140_000) }] };
        let (saved, others) = turns_of_another(&db, || save_file_text(&db, &files[1], &notes).unwrap());
        assert!(saved && others >= 30, "{others}");
        let conn = lock(&db);
        assert_eq!(statuses(&conn, 1), ["read", "partial"]);
        assert_eq!((hits(&conn, "book").len(), hits(&conn, "notes").len()), (1, 1));
        let kept: String = conn.prepare("SELECT text FROM file_text WHERE attachment_id = ?1 ORDER BY id").unwrap()
            .query_map([files[1].id], |r| r.get::<_, String>(0)).unwrap().map(|text| text.unwrap()).collect();
        assert!(kept == notes.parts[0].text);
        assert!(conn.query_row("SELECT max(length(text)) <= 32000 FROM file_text", [], |r| r.get::<_, bool>(0)).unwrap());
    }

    #[test]
    fn a_file_that_goes_while_it_is_stored_leaves_nothing_behind() {
        let mut conn = mailbox();
        add(&mut conn, 1, 1, 1, &["a.pdf"]);
        let file = waiting_files(&conn, 1).unwrap().remove(0);
        let first = add_text(&conn, &file, None, &[(Some(1), "secret")], None).unwrap();
        assert_eq!((first, statuses(&conn, 1)), (Some(1 << PAGE_BITS), vec!["waiting".to_string()]), "it is not read yet");
        // The text of the message is dropped, as the user keeps it for some days only.
        conn.execute("DELETE FROM bodies", []).unwrap();
        assert_eq!(add_text(&conn, &file, first, &[(Some(2), "secret")], Some(Status::Read)).unwrap(), None);
        assert_eq!((rows(&conn), hits(&conn, "secret"), statuses(&conn, 1)), (0, vec![], vec!["waiting".to_string()]));
        // Half of a text is replaced when the file is read another time.
        add_text(&conn, &file, None, &[(Some(1), "half")], None).unwrap();
        assert!(save_file_text(&mut conn, &file, &text(&["whole"])).unwrap());
        assert_eq!((hits(&conn, "half").len(), hits(&conn, "whole").len()), (0, 1));
    }

    #[test]
    fn looking_for_files_to_read_leaves_the_database_to_others_in_between() {
        let mut conn = mailbox();
        for id in 1..=400 {
            // Many share a date, and only the oldest has a file that waits.
            add(&mut conn, id, 1, id / 3, if id == 1 { &["a.pdf"] } else { &[] });
        }
        let db = shared(conn);
        let (found, others) = turns_of_another(&db, || files_to_fetch(&db, 1, ALL, &[], 5).unwrap());
        assert!(found.len() == 1 && others >= 5, "{others}");
        let (progress, others) = turns_of_another(&db, || files_progress(&db, ALL).unwrap());
        assert!(progress == (0, 1) && others >= 5, "{others}");
        lock(&db).execute("INSERT INTO pop3_messages (account_id, uid, message_id, raw, on_server) VALUES (1, 'x', 1, x'00', 0)", []).unwrap();
        let (kept, others) = turns_of_another(&db, || kept_files_to_read(&db, 1, &[], 5).unwrap());
        assert!(kept == [1] && others >= 5, "{others}");
    }
}
