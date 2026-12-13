//! Finding messages by the text of their attached files. A message and its files count as one: a
//! word may stand in either.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};

use super::ask::terms;
use super::files::PAGE_BITS;
use crate::error::Result;
use crate::model::MatchedFile;

/// The terms of a search beyond this many are not looked for in files.
const MOST_TERMS: usize = 64;

/// The ids of all messages: what is left of a number when it also has to hold a page.
const EVERY: (i64, i64) = (0, (i64::MAX >> PAGE_BITS) - 1);

/// One bit for each term that was found.
type Terms = u64;

/// Where the terms of a search stand, for a message with at least one of them in its files.
#[derive(Default)]
struct Hit {
    /// In the message itself.
    own: Terms,
    /// In each page of its files that has any.
    pages: Vec<(i64, Terms)>,
}

/// A page of an attached file, as it is sent along with its message.
pub struct FilePage {
    pub name: String,
    pub page: Option<u32>,
    pub text: String,
}

/// The messages of a range that hold some of these index terms in their files. Each term is
/// looked up once for all: asking for one message alone costs nearly as much.
fn hits(conn: &Connection, (first, last): (i64, i64), terms: &[String], wanted: impl Fn(i64) -> bool) -> Result<HashMap<i64, Hit>> {
    let mut pages: Vec<(i64, Terms)> = Vec::new();
    let mut stmt = conn.prepare_cached("SELECT rowid FROM file_index WHERE file_index MATCH ?1 AND rowid BETWEEN ?2 AND ?3")?;
    for (n, term) in terms.iter().take(MOST_TERMS).enumerate() {
        let mut rows = stmt.query(params![term, first << PAGE_BITS, ((last + 1) << PAGE_BITS) - 1])?;
        while let Some(row) = rows.next()? {
            let page: i64 = row.get(0)?;
            if wanted(page >> PAGE_BITS) {
                pages.push((page, 1 << n));
            }
        }
    }
    pages.sort_unstable();
    let mut found: HashMap<i64, Hit> = HashMap::new();
    for page in pages.chunk_by(|a, b| a.0 == b.0) {
        let all = page.iter().fold(0, |all, (_, term)| all | term);
        found.entry(page[0].0 >> PAGE_BITS).or_default().pages.push((page[0].0, all));
    }
    if found.is_empty() {
        return Ok(found);
    }
    let mut stmt = conn.prepare_cached("SELECT rowid FROM search_index WHERE search_index MATCH ?1 AND rowid BETWEEN ?2 AND ?3")?;
    for (n, term) in terms.iter().take(MOST_TERMS).enumerate() {
        let mut rows = stmt.query(params![term, first, last])?;
        while let Some(row) = rows.next()? {
            if let Some(hit) = found.get_mut(&row.get(0)?) {
                hit.own |= 1 << n;
            }
        }
    }
    Ok(found)
}

impl Hit {
    /// The page with the most of the terms that the message itself does not have; of two like
    /// ones the page with more of all terms, then the first. None when the message has them all.
    fn best(&self) -> Option<i64> {
        let missing = |terms: &Terms| (terms & !self.own).count_ones();
        self.pages
            .iter()
            .filter(|(_, terms)| missing(terms) > 0)
            .max_by_key(|(page, terms)| (missing(terms), terms.count_ones(), -page))
            .map(|(page, _)| *page)
    }
}

/// The messages that have all of these terms only together with their files. The operators, when
/// there are any, have to fit the message itself.
pub(super) fn found_by_files(conn: &Connection, terms: &[String], operators: Option<&str>) -> Result<Vec<i64>> {
    if terms.is_empty() || terms.len() > MOST_TERMS {
        return Ok(Vec::new());
    }
    let all = Terms::MAX >> (MOST_TERMS - terms.len());
    let mut found = hits(conn, EVERY, terms, |_| true)?;
    found.retain(|_, hit| hit.own != all && hit.pages.iter().fold(hit.own, |all, (_, terms)| all | terms) == all);
    let mut ids: Vec<i64> = found.into_keys().collect();
    if let Some(operators) = operators.filter(|_| !ids.is_empty()) {
        let mut stmt = conn.prepare_cached("SELECT rowid FROM search_index WHERE search_index MATCH ?1")?;
        let fitting: HashSet<i64> = stmt.query_map([operators], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        ids.retain(|id| fitting.contains(id));
    }
    Ok(ids)
}

/// For each message of a range with files that hold words it does not have itself: the page that
/// matches best, as the id of its text.
pub fn best_pages(conn: &Connection, range: (i64, i64), words: &[String]) -> Result<Vec<(i64, i64)>> {
    let found = hits(conn, range, &terms(words), |_| true)?;
    Ok(found.into_iter().filter_map(|(id, hit)| Some((id, hit.best()?))).collect())
}

/// The file that each of these messages was found by. One that has all the terms itself is not among them.
pub(super) fn matched_files(conn: &Connection, ids: &[i64], terms: &[String]) -> Result<HashMap<i64, MatchedFile>> {
    let (Some(first), Some(last)) = (ids.iter().min(), ids.iter().max()) else {
        return Ok(HashMap::new());
    };
    let ids: HashSet<i64> = ids.iter().copied().collect();
    let mut named = conn.prepare_cached("SELECT a.name, t.page FROM file_text t JOIN attachments a ON a.id = t.attachment_id WHERE t.id = ?1")?;
    let mut files = HashMap::new();
    for (id, hit) in hits(conn, (*first, *last), terms, |id| ids.contains(&id))? {
        let Some(page) = hit.best() else { continue };
        let file = named.query_row([page], |r| Ok(MatchedFile { name: r.get(0)?, page: r.get(1)? })).optional()?;
        files.extend(file.map(|file| (id, file)));
    }
    Ok(files)
}

/// The text of one page of a message's files. None when it is gone.
pub fn file_page(conn: &Connection, message_id: i64, page: i64) -> Result<Option<FilePage>> {
    let sql = "SELECT a.name, t.page, t.text FROM file_text t JOIN attachments a ON a.id = t.attachment_id WHERE t.id = ?1 AND a.message_id = ?2";
    Ok(conn
        .prepare_cached(sql)?
        .query_row([page, message_id], |r| Ok(FilePage { name: r.get(0)?, page: r.get(1)?, text: r.get(2)? }))
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::model::{MatchedFile, SearchFilters};

    const DAY: i64 = 86_400;
    const NOW: i64 = 1_800_000_000;

    fn mailbox() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy', 'imap')", []).unwrap();
        conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox'), (12, 1, 'Trash', 'Trash', 'trash')", []).unwrap();
        conn
    }

    /// A message and the pages of its files: (file, page, text). A higher id is newer.
    fn add(conn: &Connection, id: i64, from: &str, subject: &str, body: &str, pages: &[(&str, Option<u32>, &str)]) {
        conn.execute("INSERT INTO messages (id, account_id, from_name, from_address, to_list, subject, date, thread_key) VALUES (?1, 1, ?2, 'x@mail.example', 'Katy Reid', ?3, ?4, 't' || ?1)",
            rusqlite::params![id, from, subject, NOW - 100 * DAY + id * DAY]).unwrap();
        conn.execute("INSERT INTO message_folders (message_id, folder_id) VALUES (?1, 10)", [id]).unwrap();
        conn.execute("INSERT INTO bodies (message_id, plain) VALUES (?1, ?2)", rusqlite::params![id, body]).unwrap();
        conn.execute("INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (?1, ?2, ?3, 'Katy Reid', ?4)", rusqlite::params![id, subject, from, body]).unwrap();
        for (n, (name, page, text)) in pages.iter().enumerate() {
            let first = n == 0 || pages[n - 1].0 != *name;
            if first {
                conn.execute("INSERT INTO attachments (message_id, name, text_status) VALUES (?1, ?2, 'read')", rusqlite::params![id, name]).unwrap();
            }
            let file: i64 = conn.query_row("SELECT max(id) FROM attachments", [], |r| r.get(0)).unwrap();
            let row = (id << 20) + n as i64;
            conn.execute("INSERT INTO file_text (id, attachment_id, page, text) VALUES (?1, ?2, ?3, ?4)", rusqlite::params![row, file, page, text]).unwrap();
            conn.execute("INSERT INTO file_index (rowid, name, text) VALUES (?1, ?2, ?3)", rusqlite::params![row, if first { name } else { "" }, text]).unwrap();
        }
    }

    /// What the search box finds, with the file and page each message was found by.
    fn found(conn: &Connection, query: &str) -> Vec<(i64, Option<(String, Option<u32>)>)> {
        let now = chrono::DateTime::from_timestamp(NOW, 0).unwrap();
        let list = search(conn, query, &SearchFilters { date: "any".into(), ..Default::default() }, now, 300).unwrap();
        list.into_iter().map(|m| (m.id, m.matched_file.map(|MatchedFile { name, page }| (name, page)))).collect()
    }

    fn by(name: &str, page: Option<u32>) -> Option<(String, Option<u32>)> {
        Some((name.into(), page))
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn the_search_box_finds_a_message_by_what_is_in_its_files() {
        let conn = mailbox();
        add(&conn, 1, "Lena", "Lease", "See the file.", &[("contract.pdf", Some(1), "Parties"), ("contract.pdf", Some(2), "The deposit is due in May.")]);
        add(&conn, 2, "Omar", "Deposit", "The deposit came back.", &[]);
        add(&conn, 3, "Omar", "Lunch", "Noon?", &[("menu.docx", None, "Soup")]);
        assert_eq!(found(&conn, "deposit"), [(2, None), (1, by("contract.pdf", Some(2)))]);
        // One word in the message and one in its file, and the two in different files.
        assert_eq!(found(&conn, "lease deposit"), [(1, by("contract.pdf", Some(2)))]);
        assert_eq!(found(&conn, "soup"), [(3, by("menu.docx", None))]);
        assert_eq!(found(&conn, "deposit soup"), []);
        // By the name of the file, and by a phrase.
        assert_eq!(found(&conn, "menu"), [(3, by("menu.docx", None))]);
        assert_eq!(found(&conn, "\"due in May\""), [(1, by("contract.pdf", Some(2)))]);
        assert_eq!(found(&conn, "\"in due May\""), []);
        // What holds no letter or digit asks for nothing.
        assert_eq!(found(&conn, "soup - lunch"), [(3, by("menu.docx", None))]);
    }

    #[test]
    fn an_operator_looks_at_the_message_and_every_filter_still_holds() {
        let conn = mailbox();
        add(&conn, 1, "Lena", "Plan", "Text", &[("a.pdf", Some(1), "deposit from Omar")]);
        add(&conn, 2, "Omar", "Plan", "Text", &[("b.pdf", Some(1), "deposit")]);
        add(&conn, 3, "Lena", "Plan", "Text", &[("c.pdf", Some(1), "deposit")]);
        conn.execute("UPDATE messages SET unread = (id = 3)", []).unwrap();
        assert_eq!(found(&conn, "from:lena deposit"), [(3, by("c.pdf", Some(1))), (1, by("a.pdf", Some(1)))]);
        assert_eq!(found(&conn, "from:omar deposit"), [(2, by("b.pdf", Some(1)))]);
        assert_eq!(found(&conn, "subject:deposit"), []);
        assert_eq!(found(&conn, "deposit is:unread"), [(3, by("c.pdf", Some(1)))]);
        assert_eq!(found(&conn, "from:lena"), [(3, None), (1, None)]);
    }

    #[test]
    fn the_file_named_is_the_page_with_the_most_of_what_the_message_lacks() {
        let conn = mailbox();
        let pages = [("a.pdf", Some(1), "boat boat boat"), ("a.pdf", Some(2), "boat price"), ("b.xlsx", Some(1), "price deposit"), ("b.xlsx", Some(2), "boat price deposit"), ("b.xlsx", Some(3), "boat price deposit")];
        add(&conn, 1, "Lena", "Boat", "Files.", &pages);
        add(&conn, 2, "Lena", "Boat price deposit", "Files.", &pages);
        // Page 2 has no more of the missing words than page 1, but it also has the message's own.
        let file = |id| ask_files(&conn, &[id], &words(&["boat", "price", "deposit"])).unwrap().remove(&id).map(|f| (f.name, f.page));
        assert_eq!(file(1), by("b.xlsx", Some(2)));
        assert_eq!(file(2), None);
        assert_eq!(ask_files(&conn, &[1, 2], &words(&["boat"])).unwrap().len(), 0);
        assert_eq!(ask_files(&conn, &[], &words(&["boat"])).unwrap().len(), 0);
    }

    #[test]
    fn a_question_finds_a_message_once_by_its_text_or_its_files() {
        let conn = mailbox();
        add(&conn, 1, "Lena", "Lease", "See the file.", &[("c.pdf", Some(1), "deposit"), ("c.pdf", Some(2), "deposit deposit"), ("d.pdf", Some(1), "deposit")]);
        add(&conn, 2, "Omar", "Deposit", "The deposit came back.", &[("e.pdf", Some(1), "deposit")]);
        add(&conn, 3, "Omar", "Lunch", "Noon?", &[]);
        // More than one range of ids (40 in tests), and one in the trash.
        add(&conn, 90, "Omar", "Plan", "Text", &[("f.pdf", Some(1), "deposit")]);
        add(&conn, 91, "Omar", "Plan", "Text", &[("g.pdf", Some(1), "deposit")]);
        conn.execute("UPDATE message_folders SET folder_id = 12 WHERE message_id = 91", []).unwrap();
        let (deposit, all) = (words(&["deposit"]), AskFilter::default());
        assert_eq!(ask_newest(&conn, &deposit, &all).unwrap(), [90, 2, 1]);
        let mut ranked = ask_ranked(&conn, &deposit, &all, NOW).unwrap();
        // The subject says more than a page of a file.
        assert_eq!(ranked[0], 2);
        ranked.sort();
        assert_eq!(ranked, [1, 2, 90]);
        let omar = AskFilter { from: "omar".into(), ..Default::default() };
        assert_eq!(ask_newest(&conn, &deposit, &omar).unwrap(), [90, 2]);
        assert_eq!(ask_ranked(&conn, &deposit, &AskFilter { before: Some(NOW - 50 * DAY), ..omar }, NOW).unwrap(), [2]);
    }

    #[test]
    fn messages_with_a_file_that_is_not_read_are_counted_inside_the_filter() {
        let conn = mailbox();
        let states = ["read", "partial", "nothing", "waiting", "unsupported", "too-large", "scan", "locked", "broken"];
        for (id, state) in (1..).zip(states) {
            add(&conn, id, if id < 6 { "Lena" } else { "Omar" }, "Plan", "Text", &[("a.pdf", None, "text"), ("b.pdf", None, "text")]);
            conn.execute("UPDATE attachments SET text_status = ?2 WHERE message_id = ?1", rusqlite::params![id, state]).unwrap();
        }
        assert_eq!(ask_files_unread(&conn, &AskFilter::default()).unwrap(), 6);
        assert_eq!(ask_files_unread(&conn, &AskFilter { from: "lena".into(), ..Default::default() }).unwrap(), 2);
        // One not looked at yet, and one whose only such file is beside a read one.
        conn.execute("UPDATE attachments SET text_status = NULL WHERE message_id = 1 AND name = 'a.pdf'", []).unwrap();
        assert_eq!(ask_files_unread(&conn, &AskFilter::default()).unwrap(), 7);
    }
}
