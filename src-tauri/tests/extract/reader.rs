//! The one reader behind the app: new mail hands it files and never waits for it.

use super::child::{bad_child, CHILD, packed_spaces};
use super::common::*;
use hankomail_lib::db::{self, Db};
use hankomail_lib::extract::child::ARGUMENT;
use hankomail_lib::extract::reader::Reader;
use std::path::Path;
use std::sync::Arc;

fn reading(program: &Path, args: &'static [&'static str], db: &Db) -> Arc<Reader> {
    let reader = Arc::new(Reader::new(program.to_path_buf(), args));
    let (running, db) = (reader.clone(), db.clone());
    tokio::spawn(async move { running.run(db).await });
    reader
}

fn offer(db: &Db, reader: &Reader, id: i64, files: &[(&str, &str, &[u8])]) {
    let raw = message(files);
    add(db, id, 1_000, &raw);
    reader.offer(db, id, &raw).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn files_of_new_mail_are_read_behind_the_sync() {
    let db = mailbox();
    let reader = reading(Path::new(CHILD), &[ARGUMENT], &db);
    let files: [(&str, &str, &[u8]); 3] =
        [("notes.txt", "text/plain", b"the harbour lease"), ("tune.mp3", "audio/mpeg", b"la"), ("more.csv", "text/csv", b"a;b")];
    offer(&db, &reader, 1, &files);
    reader.quiet().await;
    assert_eq!(stored(&db, 1).0, ["the harbour lease", "| a | b |"]);
    assert_eq!(stored(&db, 1).1, ["read", "nothing", "read"]);
    assert!(!reader.failed());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_ends_the_child_is_broken_and_the_next_one_is_read() {
    let db = mailbox();
    let reader = reading(&bad_child(), &["abort"], &db);
    offer(&db, &reader, 1, &[("a.txt", "text/plain", b"one")]);
    reader.quiet().await;
    assert_eq!(stored(&db, 1).1, ["broken"]);
    assert!(!reader.failed(), "the file is at fault, not the reader");

    let reader = reading(Path::new(CHILD), &[ARGUMENT], &db);
    let files: [(&str, &str, &[u8]); 2] =
        [("bad.docx", "", b"PK\x03\x04 nothing of a ZIP file"), ("good.txt", "text/plain", b"two")];
    offer(&db, &reader, 2, &files);
    reader.quiet().await;
    assert_eq!(stored(&db, 2).1, ["broken", "read"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reader_that_does_not_start_leaves_the_files_for_later() {
    let db = mailbox();
    let reader = reading(Path::new("/no/such/program"), &[], &db);
    offer(&db, &reader, 1, &[("a.txt", "text/plain", b"one")]);
    reader.quiet().await;
    assert_eq!(stored(&db, 1).1, ["waiting"]);
    assert!(reader.failed());
    assert!(!reader.starts().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn files_that_do_not_fit_in_the_queue_stay_unread_and_nobody_waits() {
    let db = mailbox();
    // Nothing takes files out of this one.
    let reader = Reader::new(CHILD.into(), &[ARGUMENT]);
    let large = vec![b'x'; 24 * 1024 * 1024];
    for id in 1..=3 {
        offer(&db, &reader, id, &[("large.txt", "text/plain", &large)]);
    }
    offer(&db, &reader, 4, &[("small.txt", "text/plain", b"fits")]);
    assert_eq!(reader.held(), [1, 2, 4], "the third does not fit into 64 MB");
    assert_eq!(stored(&db, 3).1, ["waiting"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_that_is_not_the_one_stored_gives_no_text() {
    let db = mailbox();
    let reader = reading(Path::new(CHILD), &[ARGUMENT], &db);
    add(&db, 1, 1_000, &message(&[("a.txt", "text/plain", b"one")]));
    reader.offer(&db, 1, &message(&[("other.txt", "text/plain", b"of somebody else")])).unwrap();
    reader.quiet().await;
    let (text, status) = stored(&db, 1);
    assert_eq!((text.join(""), status), (String::new(), vec!["broken".to_string()]));
}

#[tokio::test(flavor = "multi_thread")]
async fn files_of_mail_kept_here_are_read_from_it() {
    let db = mailbox();
    let reader = reading(Path::new(CHILD), &[ARGUMENT], &db);
    for id in 1..=3 {
        let raw = message(&[("a.txt", "text/plain", format!("number {id}").as_bytes())]);
        add(&db, id, 1_000 * id, &raw);
        if id < 3 {
            let packed = zlib(&raw);
            let sql = "INSERT INTO pop3_messages (account_id, uid, message_id, raw) VALUES (1, ?1, ?1, ?2)";
            db::lock(&db).execute(sql, (id, packed)).unwrap();
        }
    }
    reader.read_kept(&db, 1).await.unwrap();
    assert_eq!(stored(&db, 1).0, ["number 1"]);
    assert_eq!(stored(&db, 2).0, ["number 2"]);
    assert_eq!(stored(&db, 3).1, ["waiting"], "it is only on the server");
}

/// Files that the app would otherwise start on again every time it starts.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_pdf_that_needs_too_much_memory_is_stored_as_broken_and_not_tried_again() {
    let db = mailbox();
    let reader = reading(Path::new(CHILD), &[ARGUMENT], &db);
    let files: [(&str, &str, &[u8]); 2] = [("bomb.pdf", "application/pdf", &packed_spaces()), ("good.txt", "text/plain", b"after it")];
    offer(&db, &reader, 1, &files);
    reader.quiet().await;
    assert_eq!(stored(&db, 1).1, ["broken", "read"]);
    assert!(db::waiting_files(&db::lock(&db), 1).unwrap().is_empty());
    assert!(!reader.failed());
}

#[tokio::test(flavor = "multi_thread")]
async fn mail_with_hostile_files_is_stored_at_once_and_each_file_gets_its_own_answer() {
    let db = mailbox();
    let reader = reading(Path::new(CHILD), &[ARGUMENT], &db);
    let spaces = " ".repeat(60_000_000);
    let bomb = docx_with("<w:document/>", &[("word/media/a", &spaces)]);
    let (locked, whole) = (fixture("locked.pdf"), fixture("chromium.pdf"));
    let cases: [(&str, &str, &[u8], &str); 5] = [
        ("bomb.docx", "application/octet-stream", &bomb, "too-large"),
        ("broken.pdf", "application/pdf", b"%PDF-1.7\nnothing here", "broken"),
        ("locked.pdf", "application/pdf", &locked, "locked"),
        ("half.pdf", "application/pdf", &whole[..whole.len() / 3], "partial"),
        ("good.txt", "text/plain", b"the harbour lease", "read"),
    ];
    for (id, (name, mime, bytes, _)) in (1..).zip(&cases) {
        let raw = message(&[(name, mime, bytes)]);
        add(&db, id, 1_000, &raw);
        let start = std::time::Instant::now();
        reader.offer(&db, id, &raw).unwrap();
        assert!(start.elapsed().as_secs() < 2, "{name} held up the sync for {:?}", start.elapsed());
    }
    reader.quiet().await;
    for (id, (name, _, _, status)) in (1..).zip(&cases) {
        assert_eq!(stored(&db, id).1, [*status], "{name}");
        let body: String = db::lock(&db).query_row("SELECT plain FROM bodies WHERE message_id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(body.trim(), "See the files.");
    }
    assert!(!reader.failed());
}
