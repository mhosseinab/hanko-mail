//! SQLite storage: opening the encrypted database and applying migrations.
//!
//! The file is encrypted with SQLCipher. Its key is 32 random bytes (64 hex
//! digits) that the app keeps in the system keyring, never on disk.

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, Result};

/// Migrations in order. The database's `user_version` is the number applied.
/// Never edit a released migration; append a new one.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_initial.sql"),
    include_str!("../migrations/0002_send_local_categories.sql"),
    include_str!("../migrations/0003_index_labelled_messages.sql"),
    include_str!("../migrations/0004_pop3.sql"),
    include_str!("../migrations/0005_pop3_keep.sql"),
    include_str!("../migrations/0006_files.sql"),
    // 7 was search by meaning, which was never released.
    "",
    include_str!("../migrations/0008_remove_meaning.sql"),
    include_str!("../migrations/0009_calendar.sql"),
    include_str!("../migrations/0010_calendar_accounts.sql"),
    include_str!("../migrations/0011_redownload_lost_pictures.sql"),
    include_str!("../migrations/0012_templates.sql"),
    include_str!("../migrations/0013_follow_ups.sql"),
    include_str!("../migrations/0014_deadlines.sql"),
    include_str!("../migrations/0015_screened.sql"),
    include_str!("../migrations/0016_ai_suggestions.sql"),
    include_str!("../migrations/0017_first_import.sql"),
    include_str!("../migrations/0018_message_kind.sql"),
    include_str!("../migrations/0019_hidden_folders.sql"),
    include_str!("../migrations/0020_ask_checkpoints.sql"),
    include_str!("../migrations/0021_mail_identity.sql"),
    include_str!("../migrations/0022_mail_recovery.sql"),
];

const PLAIN_HEADER: &[u8; 16] = b"SQLite format 3\0";

/// True when the file is an ordinary, unencrypted SQLite database.
pub fn is_plain(path: &Path) -> bool {
    let mut start = [0u8; 16];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut start))
        .is_ok()
        && &start == PLAIN_HEADER
}

fn key_literal(key: &str) -> Result<String> {
    if key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(format!("\"x'{key}'\""))
    } else {
        Err(rusqlite::Error::InvalidParameterName(
            "the database key must be 64 hex digits".into(),
        ))
    }
}

/// Open the encrypted database, creating it if needed.
pub fn open(path: &Path, key: &str) -> Result<Connection> {
    let mut conn = unlock(path, key)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    // Changes reach the disk a little later: a power cut may undo the last of them, but cannot
    // damage the file. What must not be undone goes through `durable`.
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    configure(&mut conn)?;
    // Interrupted SMTP submission has an uncertain outcome. Require an explicit retry.
    conn.execute("UPDATE outbox SET delivery='queued', send_after=253402300799,
        last_error='Delivery interrupted. Check Sent before retrying.', attempts=attempts+1
        WHERE delivery='sending'", [])?;
    Ok(conn)
}

/// Another connection to the database `open` has prepared, which can only read. It answers
/// while the first one writes.
pub fn open_reader(path: &Path, key: &str) -> Result<Connection> {
    let conn = unlock(path, key)?;
    conn.pragma_update(None, "query_only", "ON")?;
    Ok(conn)
}

/// The log of changes is moved into the database file once it is this long.
const LONG_LOG: u64 = 4_000_000;

/// How often the log's length is looked at.
const LOG_PAUSE: Duration = Duration::from_secs(1);

/// From now on the log is moved by a thread with a connection of its own, for as long as the app
/// runs: moving it waits for the disk, and the writer, who did it before, would hold up every
/// other change meanwhile.
pub fn move_log_aside(writer: &Connection, path: &Path, key: &str) -> Result<()> {
    let conn = unlock(path, key)?;
    let mut log = path.as_os_str().to_owned();
    log.push("-wal");
    writer.pragma_update(None, "wal_autocheckpoint", 0)?;
    std::thread::spawn(move || loop {
        if std::fs::metadata(&log).is_ok_and(|log| log.len() > LONG_LOG) {
            // What fails now, such as on a full disk, is tried again: the log keeps every change.
            let _ = conn.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()));
        }
        std::thread::sleep(LOG_PAUSE);
    });
    Ok(())
}

/// Runs a write that is on the disk, with everything written before it, once this returns.
/// Not inside a transaction.
pub fn durable<T>(conn: &Connection, write: impl FnOnce(&Connection) -> crate::error::Result<T>) -> crate::error::Result<T> {
    conn.pragma_update(None, "synchronous", "FULL")?;
    let written = write(conn);
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    written
}

fn unlock(path: &Path, key: &str) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(&format!("PRAGMA key = {};", key_literal(key)?))?;
    // A wrong key only shows when the file is first read.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(conn)
}

/// A fresh in-memory database with the full schema, for tests.
pub fn open_in_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    configure(&mut conn)?;
    Ok(conn)
}

fn configure(conn: &mut Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(conn)?;
    crate::db::init_body_retries(conn)?;
    crate::db::init_discard_buffer(conn)
}

pub fn schema_version(conn: &Connection) -> Result<i64> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let applied = schema_version(conn)? as usize;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (index + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Connection {
        open_in_memory().unwrap()
    }

    #[test]
    fn migrations_apply_and_set_version() {
        let conn = memory();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.len() as i64);
    }

    #[test]
    fn migrating_twice_is_a_no_op() {
        let mut conn = memory();
        migrate(&mut conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.len() as i64);
    }

    /// Pictures written into a mail were once removed when it was saved: IMAP mail that lost one
    /// is downloaded again; mail with its pictures, and POP3 mail, keep their saved copy.
    #[test]
    fn imap_mail_that_lost_a_picture_is_downloaded_again() {
        let mut conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..10] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            r#"PRAGMA user_version = 10;
             INSERT INTO accounts (id, address, kind) VALUES (1, 'a@example.com', 'imap'), (2, 'b@example.com', 'pop3');
             INSERT INTO folders (id, account_id, path, name) VALUES (1, 1, 'INBOX', 'Inbox'), (2, 2, 'INBOX', 'Inbox');
             INSERT INTO messages (id, account_id, date) VALUES (1, 1, 1), (2, 1, 1), (3, 1, 1), (4, 2, 1);
             INSERT INTO message_folders (message_id, folder_id, uid) VALUES (1, 1, 11), (2, 1, 12), (3, 1, 13), (4, 2, NULL);
             INSERT INTO pop3_messages (account_id, uid, message_id) VALUES (2, 'u4', 4);
             INSERT INTO bodies (message_id, html) VALUES
               (1, '<img alt="Logo"><p>Hi</p>'),
               (2, '<img src="https://example.com/a.png"><img src="cid:x">'),
               (3, '<p>No pictures</p>'),
               (4, '<img alt="Logo">');"#,
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let mut stmt = conn.prepare("SELECT message_id FROM bodies ORDER BY message_id").unwrap();
        let kept: Vec<i64> = stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(kept, [2, 3, 4]);
    }

    /// Folders synced before the first import was recorded keep counting as imported.
    #[test]
    fn folders_synced_before_count_as_imported() {
        let mut conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..16] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "PRAGMA user_version = 16;
             INSERT INTO accounts (id, address, kind) VALUES (1, 'a@example.com', 'imap');
             INSERT INTO folders (id, account_id, path, name, uid_validity) VALUES (1, 1, 'INBOX', 'Inbox', 7), (2, 1, 'Sent', 'Sent', NULL), (3, 1, 'Old', 'Old', NULL);
             INSERT INTO messages (id, account_id, date) VALUES (1, 1, 1);
             INSERT INTO message_folders (message_id, folder_id, uid) VALUES (1, 3, 11);",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let mut stmt = conn.prepare("SELECT id FROM folders WHERE imported = 1 ORDER BY id").unwrap();
        let imported: Vec<i64> = stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(imported, [1, 3]);
    }

    /// Mail stored before kinds were kept is given its kind by the rule of db/kinds.rs.
    #[test]
    fn mail_stored_before_is_given_its_kind() {
        let mut conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..17] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "PRAGMA user_version = 17;
             INSERT INTO accounts (id, address, kind) VALUES (1, 'a@example.com', 'imap');
             INSERT INTO messages (id, account_id, from_address, unsubscribe, focused, date) VALUES
               (1, 1, 'news@shop.example', '{}', 0, 1),
               (2, 1, 'No-Reply@bank.example', '{}', 0, 1),
               (3, 1, 'builds@ci.example', '', 0, 1),
               (4, 1, 'Notifications@github.example', '', 1, 1),
               (5, 1, 'lena@work.example', '', 1, 1),
               (6, 1, 'no_reply@shop.example', '', 1, 1),
               (7, 1, 'noxreply@shop.example', '', 1, 1);",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let mut stmt = conn.prepare("SELECT kind FROM messages ORDER BY id").unwrap();
        let kinds: Vec<String> = stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(kinds, ["newsletter", "notice", "notice", "notice", "person", "notice", "person"]);
    }

    /// Builds that were never released had search by meaning as migration 7.
    #[test]
    fn what_search_by_meaning_stored_is_removed() {
        let mut conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..6] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "CREATE TABLE meaning (one INTEGER);
             CREATE TABLE meaning_done (message_id INTEGER);
             CREATE INDEX bodies_by_message ON bodies (message_id);
             CREATE TRIGGER meaning_body_gone AFTER DELETE ON bodies BEGIN DELETE FROM meaning_done; END;
             INSERT INTO ai_requests (at, kind, result) VALUES (1, 'meaning', 'sent'), (2, 'ask', 'sent');
             PRAGMA user_version = 7;",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(count("SELECT count(*) FROM sqlite_master WHERE name LIKE 'meaning%' OR name = 'bodies_by_message'"), 0);
        assert_eq!((count("SELECT count(*) FROM ai_requests"), count("SELECT count(*) FROM ai_requests WHERE kind = 'ask'")), (1, 1));
    }

    #[test]
    fn full_text_search_finds_old_mail() {
        let conn = memory();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'katy@work.com', 'imap');
             INSERT INTO messages (id, account_id, from_name, from_address, subject, date)
               VALUES (1, 1, 'Nordic Print', 'billing@nordicprint.example', 'Invoice 2023-1102', 1698915720);
             INSERT INTO search_index (rowid, subject, sender, recipients, body)
               VALUES (1, 'Invoice 2023-1102', 'Nordic Print', 'katy@work.com', 'Attached is your invoice.');",
        )
        .unwrap();
        let id: i64 = conn
            .query_row(
                "SELECT m.id FROM search_index s JOIN messages m ON m.id = s.rowid
                 WHERE search_index MATCH 'invoice' AND m.date < 1731000000",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(id, 1);
    }

    const KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn temp_db(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("hankomail-{name}-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn new_database_is_encrypted_and_needs_its_key() {
        let path = temp_db("new");
        open(&path, KEY)
            .unwrap()
            .execute(
                "INSERT INTO settings (key, value) VALUES ('secret', 'hello')",
                [],
            )
            .unwrap();
        assert!(!is_plain(&path));
        assert!(!std::fs::read(&path)
            .unwrap()
            .windows(5)
            .any(|w| w == b"hello"));
        assert!(open(&path, &KEY.replace('0', "1")).is_err());
        let value: String = open(&path, KEY)
            .unwrap()
            .query_row("SELECT value FROM settings WHERE key = 'secret'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(value, "hello");
        assert!(open(&path, "short").is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn deleting_an_account_removes_its_mail() {
        let conn = memory();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'a@b.c', 'imap');
             INSERT INTO messages (id, account_id, subject, date) VALUES (1, 1, 'x', 0);
             DELETE FROM accounts WHERE id = 1;",
        )
        .unwrap();
        let left: i64 = conn
            .query_row("SELECT count(*) FROM messages", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    /// The interface reads through a connection of its own, so a long write cannot hold it up.
    #[test]
    fn the_reader_answers_while_a_long_write_is_running() {
        let path = temp_db("reader");
        let writer = open(&path, KEY).unwrap();
        writer.execute("INSERT INTO settings (key, value) VALUES ('a', 'before')", []).unwrap();
        let reader = open_reader(&path, KEY).unwrap();
        let read = || reader.query_row("SELECT value FROM settings WHERE key = 'a'", [], |r| r.get::<_, String>(0)).unwrap();

        writer.execute_batch("BEGIN IMMEDIATE; UPDATE settings SET value = 'after' WHERE key = 'a';").unwrap();
        let started = std::time::Instant::now();
        assert_eq!(read(), "before");
        assert!(started.elapsed() < std::time::Duration::from_millis(500));
        writer.execute_batch("COMMIT").unwrap();
        // What was written is there for the next read.
        assert_eq!(read(), "after");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_reader_needs_the_key_and_cannot_write() {
        let path = temp_db("reader-key");
        open(&path, KEY).unwrap();
        assert!(open_reader(&path, &KEY.replace('0', "1")).is_err());
        let reader = open_reader(&path, KEY).unwrap();
        assert!(reader.execute("INSERT INTO settings (key, value) VALUES ('a', 'b')", []).is_err());
        let _ = std::fs::remove_file(&path);
    }

    /// Waiting for the disk after every change held the database for seconds when many came
    /// together. Only what must survive a power cut waits for it.
    #[test]
    fn a_write_waits_for_the_disk_only_when_asked_to() {
        let path = temp_db("durable");
        let conn = open(&path, KEY).unwrap();
        let level = |conn: &Connection| conn.query_row("PRAGMA synchronous", [], |r| r.get::<_, i64>(0)).unwrap();
        let (normal, full) = (1, 2);
        assert_eq!(level(&conn), normal);
        assert_eq!(durable(&conn, |conn| Ok(level(conn))).unwrap(), full);
        assert_eq!(level(&conn), normal);
        assert!(durable(&conn, |_| Err::<(), _>(crate::error::Error("failed".into()))).is_err());
        assert_eq!(level(&conn), normal);
        let _ = std::fs::remove_file(&path);
    }

    /// Moving the log into the database file waits for the disk: seconds, when it is busy. A
    /// change must not have to wait for that.
    #[test]
    fn the_log_is_moved_into_the_database_beside_the_writer() {
        let path = temp_db("log");
        let writer = open(&path, KEY).unwrap();
        move_log_aside(&writer, &path, KEY).unwrap();
        assert_eq!(writer.query_row("PRAGMA wal_autocheckpoint", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        let before = std::fs::metadata(&path).unwrap().len();
        writer.execute("INSERT INTO settings (key, value) VALUES ('a', hex(randomblob(4000000)))", []).unwrap();
        let moved = || std::fs::metadata(&path).unwrap().len() >= before + 8_000_000;
        let started = std::time::Instant::now();
        while !moved() && started.elapsed().as_secs() < 60 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(moved());
        let _ = std::fs::remove_file(&path);
    }
}
