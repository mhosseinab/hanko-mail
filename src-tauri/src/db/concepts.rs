//! Which of the things asked for a message holds, itself or in its files, and how it and its files
//! are called.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::ask::terms;
use super::file_search::FilePage;
use super::files::PAGE_BITS;
use super::turns::Turns;
use crate::error::Result;

/// A file of more pages than this is not read whole.
const MOST_PAGES: i64 = 1_000;

/// What a message holds of some texts and words.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Held {
    /// One of the texts, in the message itself and in its files.
    pub own: bool,
    pub files: bool,
    /// The words it or its files hold, one bit for each of the first 64.
    pub words: u64,
}

/// The names of a message: its subject, and those of the files attached to it.
pub struct Titles {
    pub date: i64,
    pub subject: String,
    pub files: Vec<String>,
}

/// What each of these messages holds: any of the `texts` exactly as they are, and which of the
/// `words` from their start. A message that holds none is not among them.
pub fn ask_held(db: Turns, ids: &HashSet<i64>, texts: &[String], words: &[String]) -> Result<HashMap<i64, Held>> {
    let exact = texts.iter().map(|text| format!("\"{}\"", text.replace('"', "\"\""))).collect::<Vec<_>>().join(" OR ");
    let words = terms(words);
    let mut found: HashMap<i64, Held> = HashMap::new();
    db.ranges(|conn, (first, last)| {
        for (table, bits) in [("search_index", 0), ("file_index", PAGE_BITS)] {
            let sql = format!("SELECT DISTINCT rowid >> {bits} FROM {table} WHERE {table} MATCH ?1 AND rowid BETWEEN ?2 << {bits} AND (?3 + 1 << {bits}) - 1");
            let mut stmt = conn.prepare_cached(&sql)?;
            let mut each = |query: &str, note: &mut dyn FnMut(&mut Held)| -> Result<()> {
                let mut rows = stmt.query(rusqlite::params![query, first, last])?;
                while let Some(row) = rows.next()? {
                    let id = row.get(0)?;
                    if ids.contains(&id) {
                        note(found.entry(id).or_default());
                    }
                }
                Ok(())
            };
            if !exact.is_empty() {
                each(&exact, &mut |held| if bits == 0 { held.own = true } else { held.files = true })?;
            }
            for (n, word) in words.iter().take(64).enumerate() {
                each(word, &mut |held| held.words |= 1 << n)?;
            }
        }
        Ok(())
    })?;
    Ok(found)
}

/// The names of these messages. Pictures that stand in the text are no files.
pub fn ask_titles(db: Turns, ids: &[i64]) -> Result<HashMap<i64, Titles>> {
    let mut found = HashMap::new();
    for part in ids.chunks(500) {
        db.turn(|conn| {
            let mut mail = conn.prepare_cached("SELECT date, subject FROM messages WHERE id = ?1")?;
            let mut files = conn.prepare_cached("SELECT name FROM attachments WHERE message_id = ?1 AND NOT (content_id IS NOT NULL AND mime_type LIKE 'image/%')")?;
            for id in part {
                let Some(row) = mail.query([id])?.next()?.map(|r| Ok::<_, rusqlite::Error>((r.get(0)?, r.get(1)?))).transpose()? else { continue };
                let names = files.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                found.insert(*id, Titles { date: row.0, subject: row.1, files: names });
            }
            Ok(())
        })?;
    }
    Ok(found)
}

/// Every page of the files of a message, in order.
pub fn file_pages(conn: &Connection, message_id: i64) -> Result<Vec<FilePage>> {
    let sql = "SELECT a.name, t.page, t.text FROM file_text t JOIN attachments a ON a.id = t.attachment_id WHERE a.message_id = ?1 ORDER BY t.id LIMIT ?2";
    let mut stmt = conn.prepare_cached(sql)?;
    let pages = stmt.query_map([message_id, MOST_PAGES], |r| Ok(FilePage { name: r.get(0)?, page: r.get(1)?, text: r.get(2)? }))?;
    Ok(pages.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Message 1 says Q3 itself, message 2 in its file, message 3 nowhere.
    fn conn() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy Reid', 'imap');
             INSERT INTO messages (id, account_id, subject, date) VALUES (1, 1, 'Q3 report', 100), (2, 1, 'Figures', 200), (3, 1, 'Boat', 300);
             INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (1, 'Q3 report', '', '', 'Soon.'), (2, 'Figures', '', '', 'The finance team wrote it.'), (3, 'Boat', '', '', 'Q 3 boats.');
             INSERT INTO attachments (id, message_id, name, mime_type, content_id) VALUES
               (1, 2, 'b.pdf', 'application/pdf', NULL), (2, 2, 'a.pdf', 'application/pdf', 'cid'), (3, 2, 'logo.png', 'image/png', 'logo'), (4, 2, 'scan.png', 'image/png', NULL);",
        )
        .unwrap();
        for (n, file, page, text) in [(0, 1, 1, "Q3 reports"), (1, 1, 2, "Revenue"), (2, 2, 1, "Costs")] {
            let id = (2_i64 << PAGE_BITS) + n;
            conn.execute("INSERT INTO file_text (id, attachment_id, page, text) VALUES (?1, ?2, ?3, ?4)", rusqlite::params![id, file, page, text]).unwrap();
            conn.execute("INSERT INTO file_index (rowid, name, text) VALUES (?1, '', ?2)", rusqlite::params![id, text]).unwrap();
        }
        conn
    }

    #[test]
    fn a_message_holds_what_it_and_its_files_say() {
        let conn = conn();
        let words = ["report", "finance", "revenue"].map(String::from);
        let held = ask_held((&conn).into(), &HashSet::from([1, 2, 3]), &["q3".into()], &words).unwrap();
        assert_eq!(held[&1], Held { own: true, files: false, words: 0b001 });
        assert_eq!(held[&2], Held { own: false, files: true, words: 0b111 });
        assert!(!held.contains_key(&3), "q 3 is not q3");
        let held = ask_held((&conn).into(), &HashSet::from([1]), &[], &words).unwrap();
        assert_eq!((held.len(), held[&1].own), (1, false), "only the messages asked for");
    }

    #[test]
    fn a_message_is_called_by_its_subject_and_its_files_but_not_by_a_picture_in_its_text() {
        let titles = ask_titles((&conn()).into(), &[2, 99]).unwrap();
        assert_eq!((titles.len(), titles[&2].date, titles[&2].subject.as_str()), (1, 200, "Figures"));
        assert_eq!(titles[&2].files, ["b.pdf", "a.pdf", "scan.png"]);
    }

    #[test]
    fn the_pages_of_a_message_come_in_the_order_they_stand() {
        let pages = file_pages(&conn(), 2).unwrap();
        let pages: Vec<_> = pages.iter().map(|page| (page.name.as_str(), page.page, page.text.as_str())).collect();
        assert_eq!(pages, [("b.pdf", Some(1), "Q3 reports"), ("b.pdf", Some(2), "Revenue"), ("a.pdf", Some(1), "Costs")]);
    }
}
