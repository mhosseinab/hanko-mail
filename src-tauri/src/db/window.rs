//! The part of the mail that SQL written by a model can see: the views `mail` and `files`, which
//! hold only what may be sent, and tables that were filled from them. Everything else in the
//! database is out of reach.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rusqlite::functions::{Context, FunctionFlags};
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::types::Value;
use rusqlite::{params_from_iter, Connection};
use sha2::{Digest, Sha256};

use super::auth_server;
use crate::error::{Error, Result};
use crate::guard::{self, Never};

/// How long one query may take. An optimised test has the time of the app: the trials need it.
const TIME: Duration = Duration::from_secs(if cfg!(all(test, debug_assertions)) { 1 } else { 10 });

/// What a query may call. Nothing that cuts or joins text: a part of a name or of a number would
/// get past the mask, which hides them whole.
pub const FUNCTIONS: &[&str] = &[
    "abs", "avg", "coalesce", "count", "date", "datetime", "ifnull", "iif", "julianday", "like", "match", "max", "min",
    "nullif", "round", "strftime", "sum", "total", "unixepoch",
];

const MAIL: &str = "
    SELECT m.id, m.thread_key AS thread, (SELECT address FROM accounts WHERE id = m.account_id) AS account,
           datetime(m.date, 'unixepoch', 'localtime') AS date,
           m.from_name, m.from_address, m.to_list AS recipients, m.cc_list AS cc, m.subject, own_text(b.plain) AS text,
           (SELECT group_concat(f.name, ', ') FROM message_folders mf JOIN folders f ON f.id = mf.folder_id
             WHERE mf.message_id = m.id) AS folders,
           m.unread, m.flagged,
           (SELECT group_concat(name, ', ') FROM attachments WHERE message_id = m.id) AS attachments,
           s.search_index AS words {pdfs}
      FROM messages m JOIN search_index s ON s.rowid = m.id
      LEFT JOIN bodies b ON b.message_id = m.id
     WHERE {seen} AND may_go(m.id, {facts}, b.plain, {identity})";

// Only available when the user has enabled AI attachment access. Include PDFs
// without extracted text, which have no searchable row in files.
const PDFS: &str = ", (SELECT group_concat(coalesce(text_status, 'pending')) FROM attachments
    WHERE message_id = m.id AND (name LIKE '%.pdf' OR mime_type = 'application/pdf')) AS pdf_status";

const FILES: &str = "
    SELECT m.id AS message, (t.id & 0xFFFFF) + 1 AS part, a.name,
           t.page, t.text, i.file_index AS words, t.attachment_id AS document,
           a.text_status = 'read' AS complete, (a.name LIKE '%.pdf' OR a.mime_type = 'application/pdf') AS pdf
      FROM file_text t JOIN file_index i ON i.rowid = t.id
      JOIN attachments a ON a.id = t.attachment_id
      JOIN messages m ON m.id = t.id >> 20 AND m.id = a.message_id AND t.id BETWEEN m.id << 20 AND (m.id << 20) + 0xFFFFF
     WHERE {seen} AND may_go(m.id, {facts}, (SELECT plain FROM bodies WHERE message_id = m.id), {identity})
       AND may_go(m.id, {facts}, t.text, NULL)";

/// Not deleted mail, junk or drafts.
const SEEN: &str = "EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id
       WHERE mf.message_id = m.id AND f.role NOT IN ('trash', 'junk', 'drafts'))";

/// What the rules need to know of a message.
const FACTS: &str = "m.account_id, m.from_address, m.subject, m.auth,
       (SELECT group_concat(folder_id) FROM message_folders WHERE message_id = m.id),
       (SELECT group_concat(mime_type) FROM attachments WHERE message_id = m.id), m.from_name, m.to_list, m.cc_list";

// Keep identity inside the trusted views. Neither the header nor the digest
// is a column the model can query. Message-ID alone can be missing or reused.
const IDENTITY: &str = "json_array(m.account_id, m.message_id, m.date, m.size,
    m.from_address, m.to_list, m.cc_list, m.subject, m.thread_key,
    (SELECT uid FROM pop3_messages WHERE message_id = m.id),
    (SELECT json_array(mf.folder_id, f.uid_validity, mf.uid) FROM message_folders mf
     JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = m.id AND mf.uid IS NOT NULL
     ORDER BY mf.folder_id LIMIT 1))";

/// What a query found.
#[derive(Debug)]
pub struct Rows {
    pub columns: Vec<String>,
    /// The first rows, as many as were asked for.
    pub rows: Vec<Vec<Value>>,
    pub total: usize,
}

/// A table beside the mail that queries can read. Its names are trusted.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Table {
    /// Begins with "collected_".
    pub name: String,
    pub columns: Vec<String>,
    #[serde(with = "super::cells")]
    pub rows: Vec<Vec<Value>>,
}

/// The mail that queries came across.
#[derive(Debug, Default, Clone)]
pub struct Met {
    /// Previously visible messages must still be allowed when resuming a question.
    pub allowed: HashSet<(i64, [u8; 32])>,
    /// The messages that matched and were left out, because they may not be sent.
    pub held: HashSet<i64>,
    /// Who the others are from and to, as names to hide.
    pub people: HashSet<String>,
    /// The addresses they came from and to, for the countries their phone numbers may be of.
    pub addresses: HashSet<String>,
}

/// The views on one connection, for as long as this lives.
pub struct Window<'c> {
    conn: &'c Connection,
    /// The views behind `mail` and `files`. Only they may read the tables, and SQLite tells who
    /// reads by a name that a query can give itself: so nobody must be able to guess it.
    secret: String,
    files: bool,
    /// The only messages that may be seen. None for all of them.
    within: Option<Vec<i64>>,
    tables: Vec<String>,
    running: Arc<AtomicBool>,
    refused: Arc<Mutex<Option<String>>>,
    met: Arc<Mutex<Met>>,
}

impl<'c> Window<'c> {
    /// `files`: whether the text of attached files may be seen too. `within`: the only messages
    /// that may be seen, in whatever folder they are; None for all mail.
    pub fn open(conn: &'c Connection, never: Vec<Never>, files: bool, within: Option<Vec<i64>>, tables: &[Table]) -> Result<Self> {
        let secret: String = conn.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        let names = tables.iter().map(|table| table.name.clone()).collect();
        let window = Self { conn, secret, files, within, tables: names, running: Default::default(), refused: Default::default(), met: Default::default() };
        window.add_functions(never)?;
        window.add_views(tables)?;
        window.watch()?;
        Ok(window)
    }

    fn views(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        [("mail", MAIL), ("files", FILES)].into_iter().take(if self.files { 2 } else { 1 })
    }

    fn add_functions(&self, never: Vec<Never>) -> Result<()> {
        let mut servers = std::collections::HashMap::new();
        for account in self.conn.prepare("SELECT id, address FROM accounts")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?)))? {
            let (id, address) = account?;
            servers.insert(id, auth_server(self.conn, id)?);
            self.met.lock().unwrap().addresses.insert(address);
        }
        let met = self.met.clone();
        self.conn.create_scalar_function("may_go", 12, FunctionFlags::SQLITE_UTF8, move |row| {
            let server = servers.get(&row.get(1)?).and_then(Option::as_deref);
            let plain = text(row, 10)?;
            let may = may_go(row, server, &never, &plain)?;
            let mut met = met.lock().unwrap();
            if may {
                // A file also checks its parent mail. Only the parent supplies
                // the identity, so a page's text never replaces the message body.
                if let Some(header) = row.get::<Option<String>>(11)? {
                    let mut digest = Sha256::new();
                    digest.update(header);
                    digest.update(&plain);
                    met.allowed.insert((row.get(0)?, digest.finalize().into()));
                }
                met.people.insert(format!("{}, {}, {}", text(row, 7)?, text(row, 8)?, text(row, 9)?));
                met.addresses.insert(text(row, 2)?);
            } else {
                met.held.insert(row.get(0)?);
            }
            Ok(may)
        })?;
        self.conn.create_scalar_function("own_text", 1, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |row| {
            Ok(row.get::<Option<String>>(0)?.map(|plain| guard::trim(&plain)))
        })?;
        Ok(())
    }

    /// Adds the views, and the tables that stand beside them.
    fn add_views(&self, tables: &[Table]) -> Result<()> {
        let seen = match &self.within {
            Some(ids) => format!("m.id IN ({})", ids.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")),
            None => SEEN.to_string(),
        };
        self.write(|| {
            for (name, sql) in self.views() {
                let sql = sql.replace("{seen}", &seen).replace("{facts}", FACTS)
                    .replace("{identity}", IDENTITY).replace("{pdfs}", if self.files { PDFS } else { "" });
                let behind = format!("{name}_{}", self.secret);
                self.conn.execute_batch(&format!("CREATE TEMP VIEW {behind} AS {sql}; CREATE TEMP VIEW {name} AS SELECT * FROM {behind};"))?;
            }
            for Table { name, columns, rows } in tables {
                self.conn.execute_batch(&format!("CREATE TEMP TABLE {name} (\"{}\")", columns.join("\", \"")))?;
                let mut add = self.conn.prepare(&format!("INSERT INTO temp.{name} VALUES (?{})", ", ?".repeat(columns.len() - 1)))?;
                for row in rows {
                    add.execute(params_from_iter(row))?;
                }
            }
            Ok(())
        })
    }

    /// Views and tables of a connection's own are a write too, also where the mail is only read.
    fn write(&self, work: impl FnOnce() -> Result<()>) -> Result<()> {
        let only_reads: bool = self.conn.query_row("PRAGMA query_only", [], |r| r.get(0))?;
        self.conn.pragma_update(None, "query_only", false)?;
        let done = work();
        self.conn.pragma_update(None, "query_only", only_reads)?;
        done
    }

    fn watch(&self) -> Result<()> {
        let mut tables = self.conn.prepare("SELECT lower(name) FROM sqlite_master WHERE type = 'table'")?;
        let tables: HashSet<String> = tables.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let (secret, running, refused) = (self.secret.clone(), self.running.clone(), self.refused.clone());
        self.conn.authorizer(Some(move |asked: AuthContext| {
            // SQLite asks while a query is prepared. What it asks while one runs comes from the
            // search index, which reads its own tables then.
            if running.load(Ordering::Relaxed) {
                return match asked.action {
                    AuthAction::Select | AuthAction::Read { .. } | AuthAction::Pragma { pragma_name: "data_version", .. } => Authorization::Allow,
                    _ => Authorization::Deny,
                };
            }
            match allowed(&asked, &secret, &tables) {
                Ok(()) => Authorization::Allow,
                Err(what) => {
                    refused.lock().unwrap().get_or_insert(what);
                    Authorization::Deny
                }
            }
        }));
        Ok(())
    }

    /// Runs one query and keeps its first rows. An error is for whoever wrote the query.
    pub fn select(&self, sql: &str, rows: usize) -> Result<Rows> {
        *self.refused.lock().unwrap() = None;
        let found = self.run(sql, rows);
        self.running.store(false, Ordering::Relaxed);
        self.conn.progress_handler(0, None::<fn() -> bool>);
        found.map_err(|error| match self.refused.lock().unwrap().take() {
            Some(what) => Error(what),
            None => Error(error.0.replace(&format!("_{}", self.secret), "")),
        })
    }

    fn run(&self, sql: &str, most: usize) -> Result<Rows> {
        let mut query = self.conn.prepare(sql)?;
        if !query.readonly() || query.is_explain() != 0 || query.column_count() == 0 {
            return Err(Error("Only a single SELECT can be run.".into()));
        }
        let until = Instant::now() + TIME;
        self.conn.progress_handler(1_000, Some(move || Instant::now() > until));
        self.running.store(true, Ordering::Relaxed);
        let columns: Vec<String> = query.column_names().into_iter().map(String::from).collect();
        let mut found = Rows { rows: Vec::new(), total: 0, columns };
        let mut rows = query.query([])?;
        let interrupted = |error: rusqlite::Error| match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::OperationInterrupted) => Error("The query took too long. Narrow it down, such as by words or by date.".into()),
            _ => error.into(),
        };
        while let Some(row) = rows.next().map_err(interrupted)? {
            found.total += 1;
            if found.rows.len() < most {
                found.rows.push((0..found.columns.len()).map(|n| row.get(n)).collect::<rusqlite::Result<_>>()?);
            }
        }
        Ok(found)
    }

    /// What the queries so far came across.
    pub fn met(&self) -> Met {
        self.met.lock().unwrap().clone()
    }
}

impl Drop for Window<'_> {
    fn drop(&mut self) {
        self.conn.authorizer(None::<fn(AuthContext) -> Authorization>);
        let _ = self.write(|| {
            for (name, _) in self.views() {
                let _ = self.conn.execute_batch(&format!("DROP VIEW temp.{name}; DROP VIEW temp.{name}_{};", self.secret));
            }
            for name in &self.tables {
                let _ = self.conn.execute_batch(&format!("DROP TABLE temp.{name}"));
            }
            Ok(())
        });
        let _ = self.conn.remove_function("may_go", 12);
        let _ = self.conn.remove_function("own_text", 1);
    }
}

fn text(row: &Context, n: usize) -> rusqlite::Result<String> {
    Ok(row.get::<Option<String>>(n)?.unwrap_or_default())
}

fn may_go(row: &Context, server: Option<&str>, never: &[Never], plain: &str) -> rusqlite::Result<bool> {
    let folders: Vec<i64> = text(row, 5)?.split(',').filter_map(|id| id.parse().ok()).collect();
    let types: Vec<String> = text(row, 6)?.split(',').map(String::from).collect();
    let mail = guard::Mail {
        account_id: row.get(1)?,
        from_address: &text(row, 2)?,
        subject: &text(row, 3)?,
        warned: guard::sender_check_failed(&text(row, 4)?, server),
        folder_id: 0,
        plain,
        attachment_types: &types,
    };
    Ok(guard::held_back_in(mail, &folders, never).is_none())
}

/// Whether a query may do this. `Err` says what it may not, in words for a model.
fn allowed(asked: &AuthContext, secret: &str, tables: &HashSet<String>) -> std::result::Result<(), String> {
    let behind = |name: &str| name.strip_suffix(secret).is_some();
    let by_us = asked.accessor.is_some_and(behind);
    match asked.action {
        AuthAction::Select | AuthAction::Recursive => Ok(()),
        _ if by_us && matches!(asked.action, AuthAction::Read { .. } | AuthAction::Function { .. }) => Ok(()),
        AuthAction::Read { table_name, .. } if asked.database_name == Some("temp") && (matches!(table_name, "mail" | "files") || table_name.starts_with("collected_")) => Ok(()),
        AuthAction::Read { table_name, .. } if behind(table_name) && matches!(asked.accessor, Some("mail" | "files")) => Ok(()),
        // No column is read, as by count(*). The name may be one the query made up itself, and the
        // index of words shows up like this when a view is read.
        AuthAction::Read { table_name, column_name: "" } if asked.database_name.is_none() => {
            let name = table_name.to_lowercase();
            let ours = matches!(name.as_str(), "search_index" | "file_index");
            if ours || !(tables.contains(&name) || name.starts_with("sqlite_")) { Ok(()) } else { Err(format!("There is no table {table_name}.")) }
        }
        AuthAction::Function { function_name } if FUNCTIONS.contains(&function_name.to_lowercase().as_str()) => Ok(()),
        AuthAction::Function { function_name } => Err(format!("The function {function_name} is not available. These are: {}.", FUNCTIONS.join(", "))),
        AuthAction::Read { table_name, .. } => Err(format!("There is no table {table_name}.")),
        _ => Err("Only a single SELECT can be run.".into()),
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::*;

    const SECRET_MAIL: &str = "Your verification code is 123456.";

    /// Five messages of Katy's: three that may be seen, one with a sign-in code (4), one that was deleted (5).
    fn fill(conn: &Connection) {
        conn.execute_batch("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy Reid', 'imap');
            INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox'), (12, 1, 'Trash', 'Trash', 'trash'), (16, 1, 'Private', 'Private', 'custom');").unwrap();
        for (id, folder, subject, plain) in [
            (1, 10, "Invoice 12", "Please pay 40 francs.\n-- \nLena"),
            (2, 10, "Boat", "The boat leaves at nine."),
            (3, 16, "Invoice 13", "Please pay 50 francs."),
            (4, 10, "Invoice for your sign-in", SECRET_MAIL),
            (5, 12, "Invoice 14", "Please pay 60 francs."),
        ] {
            conn.execute("INSERT INTO messages (id, account_id, from_name, from_address, to_list, subject, date, thread_key) VALUES (?1, 1, 'Lena Vogt', 'lena@vogt.example', 'Katy Reid', ?2, 1790000000 + ?1, ?1)", params![id, subject]).unwrap();
            conn.execute("INSERT INTO message_folders (message_id, folder_id) VALUES (?1, ?2)", [id, folder]).unwrap();
            conn.execute("INSERT INTO bodies (message_id, plain) VALUES (?1, ?2)", params![id, plain]).unwrap();
            conn.execute("INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (?1, ?2, 'Lena Vogt', 'Katy Reid', ?3)", params![id, subject, plain]).unwrap();
        }
        for (n, message, name, text) in [(0, 2, "boats.pdf", "Nine boats."), (1, 2, "boats.pdf", SECRET_MAIL), (0, 4, "invoice.pdf", "Total 70 francs.")] {
            conn.execute("INSERT INTO attachments (id, message_id, name, text_status) VALUES (?1, ?1, ?2, 'read') ON CONFLICT DO NOTHING", params![message, name]).unwrap();
            let id = (message << 20) + n;
            conn.execute("INSERT INTO file_text (id, attachment_id, page, text) VALUES (?1, ?2, ?3, ?4)", params![id, message, n + 1, text]).unwrap();
            conn.execute("INSERT INTO file_index (rowid, name, text) VALUES (?1, ?2, ?3)", params![id, name, text]).unwrap();
        }
    }

    /// The connection that only reads, as the app has it, on a file.
    fn reader(name: &str) -> Connection {
        let key = "0123456789abcdef".repeat(4);
        let path = std::env::temp_dir().join(format!("hankomail-window-{name}-{}.db", std::process::id()));
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
        fill(&crate::store::open(&path, &key).unwrap());
        crate::store::open_reader(&path, &key).unwrap()
    }

    fn ids(window: &Window, sql: &str) -> Vec<i64> {
        let found = window.select(sql, 50).unwrap_or_else(|e| panic!("{sql}: {}", e.0));
        found.rows.iter().map(|row| match row[0] { Value::Integer(id) => id, ref other => panic!("{other:?}") }).collect()
    }

    #[test]
    fn a_query_can_be_kept_within_some_messages() {
        let conn = reader("within");
        let window = Window::open(&conn, vec![Never::Folder(16)], true, Some(vec![2, 3]), &[]).unwrap();
        assert_eq!(ids(&window, "SELECT id FROM mail"), [2]); // the rules hold for them too
        assert_eq!(ids(&window, "SELECT count(*) FROM files WHERE message <> 2"), [0]);
    }

    #[test]
    fn a_query_sees_only_mail_that_may_be_sent() {
        let conn = reader("sees");
        let window = Window::open(&conn, vec![Never::Folder(16)], true, None, &[]).unwrap();
        assert_eq!(ids(&window, "SELECT id FROM mail ORDER BY id"), [1, 2]);
        assert_eq!(ids(&window, "SELECT count(*) FROM mail"), [2]);
        assert_eq!(window.met().held, HashSet::from([3, 4]), "what matched and stays here is known, without the deleted one");
        assert_eq!(window.met().people, HashSet::from(["Lena Vogt, Katy Reid, ".to_string()]));
    }

    #[test]
    fn a_query_finds_by_words_by_fields_and_in_files() {
        let conn = reader("finds");
        let window = Window::open(&conn, vec![], true, None, &[]).unwrap();
        assert_eq!(ids(&window, "SELECT id FROM mail WHERE words MATCH 'invoice' ORDER BY date DESC"), [3, 1]);
        assert_eq!(ids(&window, "SELECT count(*) FROM mail WHERE words MATCH 'invoice' AND text LIKE '%50 francs%'"), [1]);
        assert_eq!(ids(&window, "SELECT count(DISTINCT m.id) FROM mail m JOIN files f ON f.message = m.id WHERE f.words MATCH 'boats'"), [1]);
        assert_eq!(ids(&window, "SELECT page FROM files"), [1], "neither the page with a code nor the file of a message with one");
        assert_eq!(ids(&window, "WITH i AS (SELECT * FROM mail WHERE words MATCH 'invoice') SELECT count(*) FROM i UNION ALL SELECT count(*) FROM i WHERE from_name = 'Lena Vogt'"), [2, 2]);
        let found = window.select("SELECT text, folders, strftime('%Y', date) FROM mail WHERE id IN (1, 3) ORDER BY id", 1).unwrap();
        assert_eq!(found.columns, ["text", "folders", "strftime('%Y', date)"]);
        let text = |text: &str| Value::Text(text.into());
        assert_eq!(found.rows, [[text("Please pay 40 francs."), text("Inbox"), text("2026")]], "only as many rows as asked for");
        assert_eq!(found.total, 2, "and how many there are");
    }

    #[test]
    fn files_are_out_of_sight_until_the_user_lets_them_go() {
        let conn = reader("files");
        let window = Window::open(&conn, vec![], false, None, &[]).unwrap();
        assert!(window.select("SELECT * FROM files", 50).is_err());
    }

    #[test]
    fn a_query_reads_the_tables_it_is_given_beside_the_mail() {
        let conn = reader("tables");
        let rows = vec![vec![Value::Integer(1), Value::Real(40.5)], vec![Value::Integer(2), Value::Null], vec![Value::Integer(4), Value::Integer(7)]];
        let table = Table { name: "collected_1".into(), columns: vec!["message".into(), "order".into()], rows };
        for _ in 0..2 {
            let window = Window::open(&conn, vec![], true, None, std::slice::from_ref(&table)).unwrap();
            assert_eq!(ids(&window, "SELECT count(*) FROM collected_1"), [3]);
            assert_eq!(ids(&window, "SELECT m.id FROM mail m JOIN collected_1 c ON c.message = m.id WHERE c.\"order\" > 40"), [1]);
            assert_eq!(ids(&window, "WITH c AS (SELECT * FROM collected_1) SELECT count(*) FROM mail WHERE id IN (SELECT message FROM c)"), [2], "not the one with a code");
            for sql in ["SELECT * FROM collected_2", "INSERT INTO collected_1 VALUES (3, 1)", "DELETE FROM collected_1", "DROP TABLE collected_1", "WITH collected_1 AS (SELECT subject FROM messages) SELECT * FROM collected_1"] {
                assert!(window.select(sql, 50).is_err(), "{sql}");
            }
        }
        assert_eq!(conn.query_row("SELECT count(*) FROM temp.sqlite_master", [], |r| r.get::<_, i64>(0)).unwrap(), 0, "nothing stays behind");
    }

    #[test]
    fn nothing_else_can_be_read_or_changed() {
        let conn = reader("gate");
        let window = Window::open(&conn, vec![Never::Folder(16)], true, None, &[]).unwrap();
        let secret = window.secret.clone();
        for sql in [
            "SELECT subject FROM messages",
            "SELECT count(*) FROM messages",
            "SELECT * FROM settings",
            "SELECT count(*) FROM Settings",
            "SELECT count(*) FROM main.messages",
            "SELECT count(*) FROM sqlite_master",
            "SELECT * FROM search_index",
            "SELECT * FROM search_index_content",
            "SELECT c3 FROM search_index_content",
            "SELECT id FROM file_index_docsize",
            "SELECT * FROM sqlite_master",
            "SELECT * FROM temp.sqlite_master",
            "SELECT sql FROM sqlite_temp_schema",
            "SELECT * FROM pragma_table_info('messages')",
            "SELECT * FROM json_each('[1]')",
            // A query that gives itself the name of a view is not the view.
            "WITH mail AS (SELECT subject FROM messages) SELECT * FROM mail",
            "WITH files AS (SELECT plain FROM bodies) SELECT * FROM files",
            "WITH mail AS (SELECT count(*) FROM bodies) SELECT * FROM mail",
            "SELECT * FROM (SELECT plain FROM bodies) AS mail",
            "SELECT may_go(1, 1, '', '', '', '', '', '')",
            "SELECT own_text(text) FROM mail",
            "SELECT substr(from_name, 2) FROM mail",
            "SELECT lower(from_name) FROM mail",
            "SELECT group_concat(from_name, 'x') FROM mail",
            "SELECT from_name -> '$' FROM mail",
            "SELECT highlight(words, 0, '', 'x') FROM mail WHERE words MATCH 'invoice'",
            "SELECT randomblob(9)",
            "SELECT load_extension('x')",
            "PRAGMA query_only = 0",
            "PRAGMA table_info(mail)",
            "ATTACH ':memory:' AS other",
            "EXPLAIN SELECT * FROM mail",
            "EXPLAIN QUERY PLAN SELECT * FROM mail",
            "DELETE FROM messages",
            "DROP VIEW mail",
            "CREATE TEMP TABLE mine (a)",
            "BEGIN",
            "VACUUM",
            "",
        ] {
            match window.select(sql, 50) {
                Ok(found) => panic!("{sql}: {found:?}"),
                Err(error) => assert!(!error.0.contains(&secret), "{sql}: {}", error.0),
            }
        }
        for sql in ["SELECT nothing FROM mail", "SELECT * FROM nowhere", "SELECT id FROM mail WHERE words MATCH '\"'"] {
            let error = window.select(sql, 50).unwrap_err();
            assert!(!error.0.contains(&secret), "{}", error.0);
        }
        assert!(window.select("SELECT lower(subject) FROM mail", 50).unwrap_err().0.starts_with("The function lower is not available."));
        assert_eq!(ids(&window, "SELECT count(*) FROM mail"), [2], "and the window still works");
    }

    /// Calendar data never goes to the model server: its tables are out of a query's reach.
    #[test]
    fn calendar_data_cannot_be_read() {
        let conn = reader("calendar");
        let window = Window::open(&conn, vec![], true, None, &[]).unwrap();
        for sql in [
            "SELECT * FROM calendars",
            "SELECT title FROM events",
            "SELECT count(*) FROM events",
            "SELECT * FROM attendees",
            "SELECT * FROM calendar_accounts",
            "SELECT count(*) FROM main.events",
        ] {
            assert!(window.select(sql, 50).is_err(), "{sql}");
        }
    }

    #[test]
    fn a_query_that_never_ends_is_ended() {
        let conn = reader("ends");
        let window = Window::open(&conn, vec![], true, None, &[]).unwrap();
        let error = window.select("WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n) SELECT count(*) FROM n", 50).unwrap_err();
        assert!(error.0.starts_with("The query took too long."), "{}", error.0);
        assert_eq!(ids(&window, "SELECT count(*) FROM mail"), [3]);
    }

    #[test]
    fn a_closed_window_leaves_the_connection_as_it_was() {
        let conn = reader("closed");
        for _ in 0..2 {
            drop(Window::open(&conn, vec![], true, None, &[]).unwrap());
        }
        assert_eq!(conn.query_row("SELECT count(*) FROM messages", [], |r| r.get::<_, i64>(0)).unwrap(), 5);
        assert_eq!(conn.query_row("SELECT count(*) FROM temp.sqlite_master", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        assert!(conn.execute("DELETE FROM messages", []).is_err(), "it still only reads");
    }
}
