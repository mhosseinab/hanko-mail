//! What search by meaning keeps: the models that were chosen, the vectors they made, and what went to a server.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::ai::log_ai_request;
use super::Turns;
use crate::error::Result;
use crate::model::AiRequest;

/// The vectors of one model, or of one model of a server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeaningIndex {
    pub id: i64,
    /// The id of a model on this computer, or "server".
    pub model: String,
    pub revision: String,
    pub address: String,
    pub server_model: String,
    /// The address the user agreed to, and whether to send it the text of attached files too.
    pub agreed: String,
    pub files_agreed: bool,
    /// The user agreed to the download of the model.
    pub may_download: bool,
    pub length: Option<i64>,
    pub complete: bool,
}

/// A passage and its vector. `file` is the row of `file_text`, None for the message's own text.
pub struct MeaningVector {
    pub message: i64,
    pub file: Option<i64>,
    pub start: i64,
    pub end: i64,
    pub vector: Vec<i8>,
}

/// The messages that are looked at: their text is here, and they are not deleted, junk or a draft.
const ELIGIBLE: &str = "EXISTS (SELECT 1 FROM bodies b INDEXED BY bodies_by_message WHERE b.message_id = m.id)
    AND EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = m.id AND f.role NOT IN ('trash', 'junk', 'drafts'))";

/// The index ?1 is not through with the message; ?2 says whether the text of attached files is wanted.
const WAITING: &str = "NOT EXISTS (SELECT 1 FROM meaning_done d WHERE d.index_id = ?1 AND d.message_id = m.id AND (d.files OR NOT ?2
    OR NOT EXISTS (SELECT 1 FROM attachments a JOIN file_text t ON t.attachment_id = a.id WHERE a.message_id = m.id)))";

pub fn meaning_on(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row("SELECT is_on FROM meaning", [], |r| r.get(0))?)
}

pub fn set_meaning_on(conn: &Connection, on: bool) -> Result<()> {
    conn.execute("UPDATE meaning SET is_on = ?1", [on])?;
    Ok(())
}

/// The index in use, then the one that is being built to take its place.
pub fn meaning_indexes(conn: &Connection) -> Result<Vec<MeaningIndex>> {
    let mut stmt = conn.prepare_cached("SELECT id, model, revision, address, server_model, agreed, files_agreed, may_download, length, complete FROM meaning_indexes ORDER BY id")?;
    let rows = stmt.query_map([], |r| {
        Ok(MeaningIndex {
            id: r.get(0)?,
            model: r.get(1)?,
            revision: r.get(2)?,
            address: r.get(3)?,
            server_model: r.get(4)?,
            agreed: r.get(5)?,
            files_agreed: r.get(6)?,
            may_download: r.get(7)?,
            length: r.get(8)?,
            complete: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A new index with nothing in it yet.
pub fn add_meaning_index(conn: &Connection, index: &MeaningIndex) -> Result<i64> {
    conn.execute(
        "INSERT INTO meaning_indexes (model, revision, address, server_model, agreed, files_agreed, may_download) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![index.model, index.revision, index.address, index.server_model, index.agreed, index.files_agreed, index.may_download],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Its vectors are no longer read, and `sweep_meaning` deletes them.
pub fn delete_meaning_index(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM meaning_indexes WHERE id = ?1", [id])?;
    Ok(())
}

/// Delete some of what deleted indexes left. False when there was nothing left.
pub fn sweep_meaning(conn: &Connection) -> Result<bool> {
    for (table, row, most) in [("meaning_vectors", "id", 500), ("meaning_done", "message_id", 2_000)] {
        if let Some(index) = deleted_index(conn, table)? {
            let sql = format!("DELETE FROM {table} WHERE index_id = ?1 AND {row} IN (SELECT {row} FROM {table} WHERE index_id = ?1 LIMIT {most})");
            conn.execute(&sql, [index])?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// An index that is gone and still has rows in this table. It goes from one index to the next, and
/// not over the rows of those that stay.
fn deleted_index(conn: &Connection, table: &str) -> Result<Option<i64>> {
    let mut stmt = conn.prepare_cached(&format!("SELECT min(index_id), min(index_id) IN (SELECT id FROM meaning_indexes) FROM {table} WHERE index_id > ?1"))?;
    let mut before = i64::MIN;
    loop {
        let (index, stays): (Option<i64>, Option<bool>) = stmt.query_row([before], |r| Ok((r.get(0)?, r.get(1)?)))?;
        match index {
            Some(index) if stays == Some(true) => before = index,
            other => return Ok(other),
        }
    }
}

pub fn complete_meaning_index(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("UPDATE meaning_indexes SET complete = 1 WHERE id = ?1", [id])?;
    Ok(())
}

pub fn set_meaning_files_agreed(conn: &Connection, id: i64, agreed: bool) -> Result<()> {
    conn.execute("UPDATE meaning_indexes SET files_agreed = ?2 WHERE id = ?1", params![id, agreed])?;
    Ok(())
}

pub fn set_meaning_download(conn: &Connection, id: i64, may: bool) -> Result<()> {
    conn.execute("UPDATE meaning_indexes SET may_download = ?2 WHERE id = ?1", params![id, may])?;
    Ok(())
}

/// The first `most` messages an index is not through with, newest first.
pub fn meaning_waiting<'a>(db: impl Into<Turns<'a>>, index: i64, files: bool, most: usize) -> Result<Vec<i64>> {
    let sql = format!("SELECT m.date, m.id FROM messages m WHERE m.id BETWEEN ?3 AND ?4 AND {ELIGIBLE} AND {WAITING}");
    let mut newest: Vec<(i64, i64)> = Vec::new();
    db.into().ranges(|conn, (first, last)| {
        let mut stmt = conn.prepare_cached(&sql)?;
        for one in stmt.query_map(params![index, files, first, last], |r| Ok((r.get(0)?, r.get(1)?)))? {
            newest.push(one?);
        }
        newest.sort_unstable_by(|a, b| b.cmp(a));
        newest.truncate(most);
        Ok(())
    })?;
    Ok(newest.into_iter().map(|(_, id)| id).collect())
}

/// Whether an index is still to look at this message.
pub fn meaning_waits(conn: &Connection, index: i64, files: bool, message: i64) -> Result<bool> {
    let sql = format!("SELECT 1 FROM messages m WHERE m.id = ?3 AND {ELIGIBLE} AND {WAITING}");
    Ok(conn.prepare_cached(&sql)?.exists(params![index, files, message])?)
}

/// How many messages an index is through with, and how many there are.
pub fn meaning_progress<'a>(db: impl Into<Turns<'a>>, index: i64, files: bool) -> Result<(i64, i64)> {
    let sql = format!("SELECT count(*) FILTER (WHERE NOT ({WAITING})), count(*) FROM messages m WHERE m.id BETWEEN ?3 AND ?4 AND {ELIGIBLE}");
    let (mut through, mut all) = (0, 0);
    db.into().ranges(|conn, (first, last)| {
        let part: (i64, i64) = conn.prepare_cached(&sql)?.query_row(params![index, files, first, last], |r| Ok((r.get(0)?, r.get(1)?)))?;
        (through, all) = (through + part.0, all + part.1);
        Ok(())
    })?;
    Ok((through, all))
}

/// The messages that are looked at, after this id, in the order of their ids.
pub fn meaning_messages(conn: &Connection, after: i64, most: usize) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare_cached(&format!("SELECT m.id FROM messages m WHERE m.id > ?1 AND {ELIGIBLE} ORDER BY m.id LIMIT ?2"))?;
    let ids = stmt.query_map(params![after, most as i64], |r| r.get(0))?;
    Ok(ids.collect::<rusqlite::Result<_>>()?)
}

/// The text of a message's attached files, in order: (row, text).
pub fn meaning_file_texts(conn: &Connection, message: i64) -> Result<Vec<(i64, String)>> {
    let mut stmt = conn.prepare_cached("SELECT t.id, t.text FROM attachments a JOIN file_text t ON t.attachment_id = a.id WHERE a.message_id = ?1 ORDER BY t.id")?;
    let rows = stmt.query_map([message], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The passages of a message that have their vector: (file, start).
pub fn meaning_stored(conn: &Connection, index: i64, message: i64) -> Result<HashSet<(Option<i64>, i64)>> {
    let mut stmt = conn.prepare_cached("SELECT file_text_id, starts FROM meaning_vectors WHERE message_id = ?2 AND +index_id = ?1")?;
    let rows = stmt.query_map([index, message], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Keep one vector. An error when the index has vectors of another length.
pub fn add_meaning_vector(conn: &Connection, index: i64, it: &MeaningVector) -> Result<()> {
    let length = it.vector.len() as i64;
    let fits = conn.execute("UPDATE meaning_indexes SET length = ?2 WHERE id = ?1 AND coalesce(length, ?2) = ?2", [index, length])?;
    if fits == 0 {
        return Err("The model now gives vectors of another length.".into());
    }
    let bytes: Vec<u8> = it.vector.iter().map(|n| *n as u8).collect();
    conn.prepare_cached("INSERT INTO meaning_vectors (index_id, message_id, file_text_id, starts, ends, vector) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?
        .execute(params![index, it.message, it.file, it.start, it.end, bytes])?;
    Ok(())
}

/// The index is through with a message: with the text of its files or not, and held back or not.
pub fn meaning_done(conn: &Connection, index: i64, message: i64, files: bool, held: bool) -> Result<()> {
    conn.prepare_cached("INSERT OR REPLACE INTO meaning_done (index_id, message_id, files, held) VALUES (?1, ?2, ?3, ?4)")?
        .execute(params![index, message, files, held])?;
    Ok(())
}

/// Look again at what the rules held back: they may have changed.
pub fn recheck_held_meaning<'a>(db: impl Into<Turns<'a>>) -> Result<()> {
    db.into().ranges(|conn, (first, last)| {
        conn.execute("DELETE FROM meaning_done WHERE held AND message_id BETWEEN ?1 AND ?2", [first, last])?;
        Ok(())
    })
}

/// The next vectors of an index after the row `after`: (row, message, vector).
pub fn meaning_vectors(conn: &Connection, index: i64, files: bool, after: i64, most: usize) -> Result<Vec<(i64, i64, Vec<i8>)>> {
    let mut stmt = conn.prepare_cached("SELECT id, message_id, vector FROM meaning_vectors WHERE index_id = ?1 AND id > ?2 AND (?3 OR file_text_id IS NULL) ORDER BY id LIMIT ?4")?;
    let rows = stmt.query_map(params![index, after, files, most as i64], |r| {
        let vector = r.get_ref(2)?.as_blob()?.iter().map(|n| *n as i8).collect();
        Ok((r.get(0)?, r.get(1)?, vector))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Where the passage of a vector stands: (file, start, end). None when it is gone.
pub fn meaning_place(conn: &Connection, vector: i64) -> Result<Option<(Option<i64>, i64, i64)>> {
    Ok(conn
        .prepare_cached("SELECT file_text_id, starts, ends FROM meaning_vectors WHERE id = ?1")?
        .query_row([vector], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?)
}

/// Whether an index has any vectors.
pub fn meaning_any(conn: &Connection, index: i64) -> Result<bool> {
    Ok(conn.prepare_cached("SELECT 1 FROM meaning_vectors WHERE index_id = ?1 LIMIT 1")?.exists([index])?)
}

/// How many bytes the vectors of an index take, about: a row has some 40 beside its vector.
pub fn meaning_size<'a>(db: impl Into<Turns<'a>>, index: i64) -> Result<i64> {
    let db = db.into();
    let length: Option<i64> = db.turn(|conn| Ok(conn.query_row("SELECT (SELECT length FROM meaning_indexes WHERE id = ?1)", [index], |r| r.get(0))?))?;
    let (mut count, mut after) = (0, Some(0));
    while let Some(last) = after {
        let sql = "SELECT count(*), max(id) FROM (SELECT id FROM meaning_vectors WHERE index_id = ?1 AND id > ?2 ORDER BY id LIMIT 50000)";
        let part: (i64, Option<i64>) = db.turn(|conn| Ok(conn.prepare_cached(sql)?.query_row([index, last], |r| Ok((r.get(0)?, r.get(1)?)))?))?;
        (count, after) = (count + part.0, part.1);
    }
    Ok(count * (40 + length.unwrap_or(0)))
}

/// Add to the one line this server has for the day in the list of requests. Called before they leave.
pub fn count_meaning_sent(conn: &Connection, now: i64, day: &str, host: &str, model: &str, passages: i64, questions: i64) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let earlier: Option<(i64, i64, i64)> = tx
        .query_row("SELECT request_id, passages, questions FROM meaning_sent WHERE day = ?1 AND host = ?2", [day, host], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    let (passages, questions) = earlier.map_or((passages, questions), |e| (e.1 + passages, e.2 + questions));
    let subject = [(passages, "passage"), (questions, "question")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{} {what}{}", grouped(*n), if *n == 1 { "" } else { "s" }))
        .collect::<Vec<_>>()
        .join(" · ");
    match earlier {
        Some((id, ..)) => {
            tx.execute("UPDATE ai_requests SET at = ?2, subject = ?3, model = ?4 WHERE id = ?1", params![id, now, subject, model])?;
            tx.execute("UPDATE meaning_sent SET passages = ?3, questions = ?4 WHERE day = ?1 AND host = ?2", params![day, host, passages, questions])?;
        }
        None => {
            let request = AiRequest { kind: "meaning".into(), subject, host: host.into(), result: "sent".into(), model: model.into(), ..Default::default() };
            let id = log_ai_request(&tx, now, &request, "The passages are not kept here.")?;
            tx.execute("INSERT INTO meaning_sent (day, host, request_id, passages, questions) VALUES (?1, ?2, ?3, ?4, ?5)", params![day, host, id, passages, questions])?;
        }
    }
    Ok(tx.commit()?)
}

/// 1240 as "1,240".
fn grouped(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// What a question was found to be near to. Kept in memory only, and gone when the app is closed.
/// The connection that reads keeps it, so it may write for this one moment; a temporary table is its
/// own and never reaches the database.
pub fn set_meaning_asked(conn: &Connection, question: &str, index: i64, failed: Option<&str>, near: &[(i64, f32, i64)]) -> Result<()> {
    let reads_only: bool = conn.query_row("PRAGMA query_only", [], |r| r.get(0))?;
    conn.pragma_update(None, "query_only", false)?;
    let kept = keep_asked(conn, question, index, failed, near);
    conn.pragma_update(None, "query_only", reads_only)?;
    kept
}

/// How many bytes a message takes in `near`: its id, its score and the row of the vector.
const NEAR: usize = 20;

fn keep_asked(conn: &Connection, question: &str, index: i64, failed: Option<&str>, near: &[(i64, f32, i64)]) -> Result<()> {
    /// How many questions are remembered: the one that is asked, and those just before it.
    const ASKED: i64 = 4;
    let mut near = near.to_vec();
    near.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(b.0.cmp(&a.0)));
    let mut bytes = Vec::with_capacity(near.len() * NEAR);
    for (message, score, vector) in near {
        bytes.extend_from_slice(&message.to_le_bytes());
        bytes.extend_from_slice(&score.to_le_bytes());
        bytes.extend_from_slice(&vector.to_le_bytes());
    }
    conn.execute_batch("CREATE TEMP TABLE IF NOT EXISTS meaning_asked (id INTEGER PRIMARY KEY AUTOINCREMENT, question TEXT NOT NULL UNIQUE, index_id INTEGER NOT NULL, failed TEXT, near BLOB NOT NULL)")?;
    conn.execute("INSERT OR REPLACE INTO temp.meaning_asked (question, index_id, failed, near) VALUES (?1, ?2, ?3, ?4)", params![question, index, failed, bytes])?;
    conn.execute("DELETE FROM temp.meaning_asked WHERE id <= ?1", [conn.last_insert_rowid() - ASKED])?;
    Ok(())
}

/// What is kept of a question: (its id, the index it was looked up in, why that failed).
pub fn meaning_asked(conn: &Connection, question: &str) -> Result<Option<(i64, i64, Option<String>)>> {
    if !conn.prepare_cached("SELECT 1 FROM sqlite_temp_master WHERE name = 'meaning_asked'")?.exists([])? {
        return Ok(None);
    }
    Ok(conn
        .query_row("SELECT id, index_id, failed FROM temp.meaning_asked WHERE question = ?1", [question], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?)
}

/// The messages a question is near to, the nearest first: (message, score, row of the vector).
/// Only those in `among`, and at most `most`.
pub fn meaning_near(conn: &Connection, asked: i64, among: &HashSet<i64>, most: usize) -> Result<Vec<(i64, f32, i64)>> {
    let Some(bytes) = conn.query_row("SELECT near FROM temp.meaning_asked WHERE id = ?1", [asked], |r| r.get::<_, Vec<u8>>(0)).optional()? else {
        return Ok(Vec::new());
    };
    let whole = |eight: &[u8]| i64::from_le_bytes(std::array::from_fn(|at| eight[at]));
    let near = bytes.chunks_exact(NEAR).map(|one| (whole(&one[..8]), f32::from_le_bytes(std::array::from_fn(|at| one[8 + at])), whole(&one[12..])));
    Ok(near.filter(|one| among.contains(&one.0)).take(most).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An inbox and a trash folder, with a message for each id in the inbox, the highest the newest.
    fn mailbox(ids: &[i64]) -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy', 'imap')", []).unwrap();
        for (id, role) in [(10, "inbox"), (12, "trash")] {
            conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (?1, 1, ?2, ?2, ?2)", params![id, role]).unwrap();
        }
        for id in ids {
            conn.execute("INSERT INTO messages (id, account_id, subject, date) VALUES (?1, 1, 'Boats', ?1)", [id]).unwrap();
            conn.execute("INSERT INTO message_folders (message_id, folder_id) VALUES (?1, 10)", [id]).unwrap();
            conn.execute("INSERT INTO bodies (message_id, plain) VALUES (?1, 'The harbour is closed.')", [id]).unwrap();
        }
        conn
    }

    fn index(conn: &Connection) -> i64 {
        add_meaning_index(conn, &MeaningIndex { model: "basic".into(), ..Default::default() }).unwrap()
    }

    fn vector(message: i64, file: Option<i64>, vector: &[i8]) -> MeaningVector {
        MeaningVector { message, file, start: 0, end: 5, vector: vector.into() }
    }

    fn file(conn: &Connection, message: i64, text: &str) -> i64 {
        conn.execute("INSERT INTO attachments (message_id, name) VALUES (?1, 'list.pdf')", [message]).unwrap();
        conn.execute("INSERT INTO file_text (attachment_id, text) VALUES (?1, ?2)", params![conn.last_insert_rowid(), text]).unwrap();
        conn.last_insert_rowid()
    }

    fn vectors(conn: &Connection, index: i64) -> Vec<(i64, Vec<i8>)> {
        meaning_vectors(conn, index, true, 0, 100).unwrap().into_iter().map(|v| (v.1, v.2)).collect()
    }

    #[test]
    fn the_newest_wait_first_and_trash_not_at_all() {
        let conn = mailbox(&[1, 2, 3]);
        conn.execute("UPDATE message_folders SET folder_id = 12 WHERE message_id = 2", []).unwrap();
        let it = index(&conn);
        assert_eq!(meaning_waiting(&conn, it, false, 9).unwrap(), [3, 1]);
        meaning_done(&conn, it, 3, false, false).unwrap();
        assert_eq!(meaning_waiting(&conn, it, false, 9).unwrap(), [1]);
        assert_eq!(meaning_progress(&conn, it, false).unwrap(), (1, 2));
        assert!(meaning_waits(&conn, it, false, 1).unwrap());
        assert!(!meaning_waits(&conn, it, false, 2).unwrap() && !meaning_waits(&conn, it, false, 3).unwrap());
    }

    #[test]
    fn a_message_whose_text_changes_or_goes_loses_its_vectors() {
        let conn = mailbox(&[1, 2, 3]);
        let it = index(&conn);
        for id in [1, 2, 3] {
            add_meaning_vector(&conn, it, &vector(id, None, &[1, -2])).unwrap();
            meaning_done(&conn, it, id, false, false).unwrap();
        }
        conn.execute("INSERT OR REPLACE INTO bodies (message_id, plain) VALUES (1, 'New')", []).unwrap();
        conn.execute("DELETE FROM messages WHERE id = 2", []).unwrap();
        assert_eq!(vectors(&conn, it), [(3, vec![1, -2])]);
        assert_eq!(meaning_waiting(&conn, it, false, 9).unwrap(), [1]);
        conn.execute("DELETE FROM bodies WHERE message_id = 3", []).unwrap();
        assert!(vectors(&conn, it).is_empty());
    }

    #[test]
    fn the_text_of_a_file_is_waited_for_only_when_it_is_wanted() {
        let conn = mailbox(&[1]);
        let it = index(&conn);
        add_meaning_vector(&conn, it, &vector(1, None, &[1, 1])).unwrap();
        meaning_done(&conn, it, 1, true, false).unwrap();
        let text = file(&conn, 1, "Ten boats");
        assert_eq!(meaning_waiting(&conn, it, false, 9).unwrap(), [1], "a new file is looked at");
        meaning_done(&conn, it, 1, false, false).unwrap();
        assert!(meaning_waiting(&conn, it, false, 9).unwrap().is_empty());
        assert_eq!(meaning_waiting(&conn, it, true, 9).unwrap(), [1]);
        add_meaning_vector(&conn, it, &vector(1, Some(text), &[2, 2])).unwrap();
        assert_eq!(meaning_stored(&conn, it, 1).unwrap(), HashSet::from([(None, 0), (Some(text), 0)]));
        assert_eq!(meaning_vectors(&conn, it, false, 0, 9).unwrap().len(), 1);
        conn.execute("DELETE FROM attachments", []).unwrap();
        assert_eq!(vectors(&conn, it), [(1, vec![1, 1])]);
    }

    #[test]
    fn an_index_keeps_to_one_length_and_to_itself() {
        let conn = mailbox(&[1]);
        let (one, two) = (index(&conn), index(&conn));
        add_meaning_vector(&conn, one, &vector(1, None, &[1, 1])).unwrap();
        assert!(add_meaning_vector(&conn, one, &vector(1, None, &[1, 1, 1])).is_err());
        add_meaning_vector(&conn, two, &vector(1, None, &[1, 1, 1])).unwrap();
        assert_eq!(vectors(&conn, one), [(1, vec![1, 1])]);
        assert_eq!(meaning_size(&conn, one).unwrap(), 42);
        delete_meaning_index(&conn, one).unwrap();
        assert!(sweep_meaning(&conn).unwrap() && !sweep_meaning(&conn).unwrap());
        assert!(vectors(&conn, one).is_empty());
        assert_eq!(vectors(&conn, two).len(), 1);
    }

    #[test]
    fn a_server_has_one_line_a_day_in_the_list_of_requests() {
        let conn = mailbox(&[]);
        let subjects = || -> Vec<(String, String, String)> {
            super::super::ai_requests(&conn, 9).unwrap().into_iter().map(|r| (r.kind, r.host, r.subject)).collect()
        };
        let line = |host: &str, subject: &str| ("meaning".to_string(), host.to_string(), subject.to_string());
        count_meaning_sent(&conn, 100, "2026-05-01", "a.example", "m", 1, 0).unwrap();
        assert_eq!(subjects(), [line("a.example", "1 passage")]);
        count_meaning_sent(&conn, 101, "2026-05-01", "a.example", "m", 1_239, 0).unwrap();
        assert_eq!(subjects(), [line("a.example", "1,240 passages")]);
        count_meaning_sent(&conn, 102, "2026-05-01", "a.example", "m", 0, 1).unwrap();
        assert_eq!(subjects(), [line("a.example", "1,240 passages · 1 question")]);
        count_meaning_sent(&conn, 103, "2026-05-01", "b.example", "m", 0, 3).unwrap();
        count_meaning_sent(&conn, 104, "2026-05-02", "a.example", "m", 1_000_000, 2).unwrap();
        assert_eq!(subjects(), [line("a.example", "1,000,000 passages · 2 questions"), line("b.example", "3 questions"), line("a.example", "1,240 passages · 1 question")]);
        let first = super::super::ai_requests(&conn, 9).unwrap().pop().unwrap();
        assert_eq!((first.at, first.result.as_str(), first.model.as_str()), (102, "sent", "m"));
        assert_eq!(super::super::ai_request_text(&conn, first.id).unwrap().unwrap().1, "The passages are not kept here.");
        // Thirty days later the line is gone, and a new one can be made.
        count_meaning_sent(&conn, 40 * 86_400, "2026-05-01", "c.example", "m", 1, 0).unwrap();
        count_meaning_sent(&conn, 40 * 86_400, "2026-05-01", "a.example", "m", 2, 0).unwrap();
        assert_eq!(subjects(), [line("a.example", "2 passages"), line("c.example", "1 passage")]);
    }

    #[test]
    fn the_last_questions_are_kept_in_memory_with_the_nearest_messages() {
        let conn = mailbox(&[]);
        assert_eq!(meaning_asked(&conn, "boats?").unwrap(), None);
        set_meaning_asked(&conn, "boats?", 7, None, &[(1, 0.5, 11), (2, 0.9, 12), (3, 0.7, 13)]).unwrap();
        let (asked, index, failed) = meaning_asked(&conn, "boats?").unwrap().unwrap();
        assert_eq!((index, failed), (7, None));
        assert_eq!(meaning_near(&conn, asked, &HashSet::from([1, 3]), 9).unwrap(), [(3, 0.7, 13), (1, 0.5, 11)]);
        assert_eq!(meaning_near(&conn, asked, &HashSet::from([1, 2, 3]), 1).unwrap(), [(2, 0.9, 12)]);
        for n in 0..4 {
            set_meaning_asked(&conn, &n.to_string(), 7, Some("No answer"), &[]).unwrap();
        }
        assert_eq!(meaning_asked(&conn, "boats?").unwrap(), None);
        assert_eq!(meaning_asked(&conn, "3").unwrap().unwrap().2.as_deref(), Some("No answer"));
        // Compiled so that nothing of a question reaches the disk unencrypted.
        let compiled: bool = conn.prepare("SELECT 1 FROM pragma_compile_options WHERE compile_options IN ('TEMP_STORE=2', 'TEMP_STORE=3')").unwrap().exists([]).unwrap();
        assert!(compiled);
    }

    /// To delete all at once holds the database: what a deleted index was through with goes in parts too.
    #[test]
    fn what_a_deleted_index_was_through_with_is_swept_in_parts() {
        let conn = mailbox(&(1..=5).collect::<Vec<_>>());
        let (one, two) = (index(&conn), index(&conn));
        for id in 1..=5 {
            meaning_done(&conn, one, id, false, false).unwrap();
            meaning_done(&conn, two, id, false, false).unwrap();
        }
        let done = |index: i64| conn.query_row("SELECT count(*) FROM meaning_done WHERE index_id = ?1", [index], |r| r.get::<_, i64>(0)).unwrap();
        delete_meaning_index(&conn, one).unwrap();
        assert_eq!((done(one), done(two)), (5, 5), "deleting the index itself is one small write");
        while sweep_meaning(&conn).unwrap() {}
        assert_eq!((done(one), done(two)), (0, 5));
    }

    #[test]
    fn counting_and_looking_for_what_waits_give_the_database_to_others_in_between() {
        let conn = mailbox(&(1..=400).collect::<Vec<_>>());
        let it = index(&conn);
        for id in 1..=100 {
            meaning_done(&conn, it, id, false, id <= 50).unwrap();
            add_meaning_vector(&conn, it, &vector(id, None, &[1, 1])).unwrap();
        }
        let db: super::super::Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        let (counted, others) = super::super::turns_of_another(&db, || meaning_progress(&db, it, false).unwrap());
        assert_eq!(counted, (100, 400));
        assert!(others >= 5, "{others}");
        let (waiting, others) = super::super::turns_of_another(&db, || meaning_waiting(&db, it, false, 150).unwrap());
        assert_eq!(waiting, (251..=400).rev().collect::<Vec<_>>(), "the newest of all ranges");
        assert!(others >= 5, "{others}");
        let (_, others) = super::super::turns_of_another(&db, || recheck_held_meaning(&db).unwrap());
        assert_eq!(meaning_progress(&db, it, false).unwrap(), (50, 400));
        assert!(others >= 5, "{others}");
        assert_eq!(meaning_size(&db, it).unwrap(), 4_200);
    }

    #[test]
    fn the_connection_that_reads_keeps_a_question_and_still_cannot_write() {
        let conn = mailbox(&[1]);
        conn.pragma_update(None, "query_only", true).unwrap();
        set_meaning_asked(&conn, "boats?", 7, None, &[(1, 0.5, 11)]).unwrap();
        assert_eq!(meaning_asked(&conn, "boats?").unwrap().unwrap().1, 7);
        assert!(conn.execute("DELETE FROM messages", []).is_err());
    }
}
