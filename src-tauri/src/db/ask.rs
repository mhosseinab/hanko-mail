//! Messages as the assistant looks them up: by a filter, which narrows in SQL before anything is
//! cut, and one by one. A message filed in several folders counts once. A search looks through the
//! mailbox in turns (`turns.rs`): the database is free for others between them.

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

use super::files::PAGE_BITS;
use super::rows::{summary, SUMMARY};
use super::turns::Turns;
use crate::error::Result;
use crate::model::MessageSummary;

/// What a message must be like to be looked at. An empty filter lets every message through that
/// is not deleted, junk or a draft.
#[derive(Debug, Default, Clone)]
pub struct AskFilter {
    /// The start of a name or address of the sender, and of a recipient.
    pub from: String,
    pub to: String,
    /// Unix seconds; `before` is the first second that is too late.
    pub after: Option<i64>,
    pub before: Option<i64>,
    pub unread: bool,
    pub flagged: bool,
    pub has_attachment: bool,
    /// Only these messages, whatever folder they are in.
    pub within: Option<Vec<i64>>,
}

/// One message as the rules and the request need it.
pub struct AskSource {
    pub summary: MessageSummary,
    /// Every folder it is filed in.
    pub folders: Vec<i64>,
    pub cc: String,
    pub plain: String,
    pub attachment_types: Vec<String>,
}

/// A word as the index looks it up: from its start. None when it holds no letter or digit.
fn term(word: &str) -> Option<String> {
    let word = word.trim();
    word.chars()
        .any(char::is_alphanumeric)
        .then(|| format!("\"{}\"*", word.replace('"', "\"\"")))
}

pub(super) fn terms(words: &[String]) -> Vec<String> {
    words.iter().filter_map(|word| term(word)).collect()
}

fn any_of(words: &[String]) -> Option<String> {
    let terms = terms(words);
    (!terms.is_empty()).then(|| terms.join(" OR "))
}

impl AskFilter {
    /// The conditions on `messages m`, and the values they are bound to: `?1` and `?2` are the
    /// first and the last id of the range that is looked through.
    fn conditions(&self, range: (i64, i64)) -> (Vec<String>, Vec<Value>) {
        let mut wheres = vec!["m.id BETWEEN ?1 AND ?2".to_string()];
        let mut values = vec![Value::Integer(range.0), Value::Integer(range.1)];
        let mut bind = |clause: &str, value: Value| {
            values.push(value);
            wheres.push(clause.replace("?n", &format!("?{}", values.len())));
        };
        if let Some(sender) = term(&self.from) {
            bind(
                "m.id IN (SELECT rowid FROM search_index WHERE search_index MATCH ?n AND rowid BETWEEN ?1 AND ?2)",
                Value::Text(format!("sender : {sender}")),
            );
        }
        if let Some(recipient) = term(&self.to) {
            // The index holds a recipient's name in place of the address, so an address is also looked for where addresses are kept.
            let address = self.to.trim().to_lowercase();
            if address.contains('@') {
                bind(
                    "(instr(lower(m.to_addresses), ?n) > 0 OR instr(lower(m.cc_addresses), ?n) > 0 OR instr(lower(m.to_list), ?n) > 0)",
                    Value::Text(address),
                );
            } else {
                bind(
                    "m.id IN (SELECT rowid FROM search_index WHERE search_index MATCH ?n AND rowid BETWEEN ?1 AND ?2)",
                    Value::Text(format!("recipients : {recipient}")),
                );
            }
        }
        if let Some(after) = self.after {
            bind("m.date >= ?n", Value::Integer(after));
        }
        if let Some(before) = self.before {
            bind("m.date < ?n", Value::Integer(before));
        }
        if let Some(within) = &self.within {
            bind(
                "m.id IN (SELECT value FROM json_each(?n))",
                Value::Text(serde_json::json!(within).to_string()),
            );
        } else {
            wheres.push("EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = m.id AND f.role NOT IN ('trash', 'junk', 'drafts'))".into());
        }
        for (wanted, clause) in [
            (self.unread, "m.unread = 1"),
            (self.flagged, "m.flagged = 1"),
            (self.has_attachment, "m.has_attachment = 1"),
        ] {
            if wanted {
                wheres.push(clause.into());
            }
        }
        (wheres, values)
    }
}

/// The ids of the messages that pass the filter and, when there are words, hold any of them
/// themselves or in their files; newest first.
pub fn ask_newest<'a>(db: impl Into<Turns<'a>>, words: &[String], filter: &AskFilter) -> Result<Vec<i64>> {
    let query = any_of(words);
    let mut found: Vec<(i64, i64)> = Vec::new();
    db.into().ranges(|conn, range| {
        let (mut wheres, mut values) = filter.conditions(range);
        if let Some(query) = &query {
            values.push(Value::Text(query.clone()));
            wheres.push(format!(
                "m.id IN (SELECT rowid FROM search_index WHERE search_index MATCH ?{0} AND rowid BETWEEN ?1 AND ?2
                 UNION ALL SELECT rowid >> {PAGE_BITS} FROM file_index WHERE file_index MATCH ?{0} AND rowid BETWEEN ?1 << {PAGE_BITS} AND (?2 + 1 << {PAGE_BITS}) - 1)",
                values.len()
            ));
        }
        let mut stmt = conn.prepare_cached(&format!("SELECT m.date, m.id FROM messages m WHERE {}", wheres.join(" AND ")))?;
        for row in stmt.query_map(params_from_iter(values), |r| Ok((r.get(0)?, r.get(1)?)))? {
            found.push(row?);
        }
        Ok(())
    })?;
    found.sort_unstable_by(|a, b| b.cmp(a));
    Ok(found.into_iter().map(|(_, id)| id).collect())
}

/// One message as a list shows it, in a folder that is not for deleted mail, junk or drafts if
/// there is one. None when it is gone.
pub fn ask_summary(conn: &Connection, id: i64) -> Result<Option<MessageSummary>> {
    Ok(conn
        .prepare_cached(&format!("{SUMMARY} WHERE m.id = ?1 ORDER BY f.role IN ('trash', 'junk', 'drafts'), f.id LIMIT 1"))?
        .query_row([id], summary)
        .optional()?)
}

/// What the rules and the request need of one message. None when it is gone.
pub fn ask_source(conn: &Connection, id: i64) -> Result<Option<AskSource>> {
    let Some(summary) = ask_summary(conn, id)? else {
        return Ok(None);
    };
    let (cc, plain): (String, Option<String>) = conn.query_row(
        "SELECT m.cc_list, (SELECT plain FROM bodies b WHERE b.message_id = m.id) FROM messages m WHERE m.id = ?1",
        params![id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut folders =
        conn.prepare_cached("SELECT folder_id FROM message_folders WHERE message_id = ?1")?;
    let mut types =
        conn.prepare_cached("SELECT mime_type FROM attachments WHERE message_id = ?1")?;
    let source = AskSource {
        summary,
        folders: folders
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
        cc,
        plain: plain.unwrap_or_default(),
        attachment_types: types
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
    };
    Ok(Some(source))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;
    const NOW: i64 = 1_800_000_000;

    /// An empty mailbox with one folder of each role that matters here, and one to leave mail in.
    fn mailbox() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy', 'imap')", []).unwrap();
        for (id, role) in [(10, "inbox"), (11, "archive"), (12, "trash"), (13, "junk"), (14, "drafts"), (15, "sent")] {
            conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (?1, 1, ?2, ?2, ?2)", params![id, role]).unwrap();
        }
        conn
    }

    fn add(conn: &Connection, id: i64, thread: &str, date: i64, from: &str, subject: &str, body: &str) {
        conn.execute("INSERT INTO messages (id, account_id, from_name, from_address, to_list, to_addresses, subject, date, thread_key) VALUES (?1, 1, ?2, ?3, 'Katy Reid', 'katy@example.com', ?4, ?5, ?6)",
            params![id, from, format!("{}@mail.example", from.to_lowercase()), subject, date, thread]).unwrap();
        file(conn, id, 10);
        conn.execute("INSERT INTO bodies (message_id, plain) VALUES (?1, ?2)", params![id, body]).unwrap();
        conn.execute("INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (?1, ?2, ?3, 'Katy Reid', ?4)",
            params![id, subject, format!("{from} {}@mail.example", from.to_lowercase()), body]).unwrap();
    }

    fn file(conn: &Connection, id: i64, folder: i64) {
        conn.execute("INSERT INTO message_folders (message_id, folder_id) VALUES (?1, ?2)", [id, folder]).unwrap();
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|w| w.to_string()).collect()
    }

    fn sorted(mut ids: Vec<i64>) -> Vec<i64> {
        ids.sort();
        ids
    }

    #[test]
    fn a_filter_narrows_before_the_best_are_taken() {
        let conn = mailbox();
        for id in 1..=300 {
            add(&conn, id, &format!("t{id}"), NOW - 10 * DAY, "Zed", "invoice invoice", "invoice");
        }
        // The worst match of all is the only one inside the dates.
        add(&conn, 999, "t999", NOW - DAY, "Zed", "Hello", &format!("{} invoice", "word ".repeat(400)));
        let filter = AskFilter { after: Some(NOW - 2 * DAY), ..Default::default() };
        assert_eq!(ask_newest(&conn, &words(&["invoice"]), &filter).unwrap(), [999]);
        assert_eq!(ask_newest(&conn, &words(&["invoice"]), &AskFilter::default()).unwrap().len(), 301);
    }

    #[test]
    fn a_message_in_two_folders_counts_once_and_deleted_junk_and_drafts_do_not() {
        let conn = mailbox();
        for id in 1..=5 {
            add(&conn, id, &format!("t{id}"), NOW - id, "Zed", "invoice", "invoice");
        }
        file(&conn, 1, 11);
        for (id, folder) in [(2, 12), (3, 13), (4, 14)] {
            conn.execute("UPDATE message_folders SET folder_id = ?2 WHERE message_id = ?1", [id, folder]).unwrap();
        }
        // Also filed in the archive: it is still there when its copy is deleted.
        file(&conn, 5, 12);
        let none = AskFilter::default();
        assert_eq!(ask_newest(&conn, &[], &none).unwrap(), [1, 5]);
        assert_eq!(ask_newest(&conn, &words(&["invoice"]), &none).unwrap(), [1, 5]);
        assert_eq!(ask_summary(&conn, 5).unwrap().unwrap().folder_id, 10);
        assert!(ask_summary(&conn, 77).unwrap().is_none());
        assert_eq!(sorted(ask_source(&conn, 5).unwrap().unwrap().folders), [10, 12]);
        // A conversation is taken whole, wherever its messages are.
        let within = AskFilter { within: Some(vec![2, 5]), ..Default::default() };
        assert_eq!(ask_newest(&conn, &[], &within).unwrap(), [2, 5]);
    }

    #[test]
    fn each_filter_lets_only_its_own_messages_through() {
        let conn = mailbox();
        for (id, from) in [(1, "Laurence"), (2, "Lena"), (3, "Zed"), (4, "Zed"), (5, "Zed")] {
            add(&conn, id, &format!("t{id}"), NOW - id * DAY, from, "Plan", "text");
        }
        conn.execute("UPDATE messages SET unread = (id = 3), flagged = (id = 4), has_attachment = (id = 5)", []).unwrap();
        conn.execute("UPDATE messages SET to_addresses = '', cc_addresses = 'Omar <omar@x_y.example>' WHERE id = 2", []).unwrap();
        conn.execute("UPDATE search_index SET recipients = 'Omar Haddad' WHERE rowid = 2", []).unwrap();
        let found = |filter: AskFilter| ask_newest(&conn, &[], &filter).unwrap();
        let none = AskFilter::default;
        assert_eq!(found(AskFilter { from: "laur".into(), ..none() }), [1]);
        assert_eq!(found(AskFilter { from: "lena@mail.example".into(), ..none() }), [2]);
        assert_eq!(found(AskFilter { to: "Omar".into(), ..none() }), [2]);
        assert_eq!(found(AskFilter { to: "OMAR@x_y.example".into(), ..none() }), [2]);
        assert_eq!(found(AskFilter { to: "omar@xzy.example".into(), ..none() }), Vec::<i64>::new());
        assert_eq!(found(AskFilter { unread: true, ..none() }), [3]);
        assert_eq!(found(AskFilter { flagged: true, ..none() }), [4]);
        assert_eq!(found(AskFilter { has_attachment: true, ..none() }), [5]);
        assert_eq!(found(AskFilter { after: Some(NOW - 2 * DAY), before: Some(NOW - DAY), ..none() }), [2]);
        // What holds no letter is no filter, and quotes in one are only text.
        assert_eq!(found(AskFilter { from: " \" ".into(), ..none() }).len(), 5);
        assert_eq!(found(AskFilter { from: "a\" OR subject : \"Plan".into(), ..none() }), Vec::<i64>::new());
    }

    #[test]
    fn a_sender_is_looked_for_among_senders_and_a_recipient_among_recipients() {
        let conn = mailbox();
        add(&conn, 1, "a", NOW - DAY, "Laurence", "Plan", "text");
        add(&conn, 2, "b", NOW - DAY, "Zed", "Laurence", "Ask Laurence about it.");
        conn.execute("UPDATE search_index SET recipients = 'Laurence' WHERE rowid = 2", []).unwrap();
        let found = |filter: AskFilter| ask_newest(&conn, &[], &filter).unwrap();
        assert_eq!(found(AskFilter { from: "Laurence".into(), ..Default::default() }), [1]);
        assert_eq!(found(AskFilter { to: "Laurence".into(), ..Default::default() }), [2]);
    }
}
