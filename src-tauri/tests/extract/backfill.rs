//! Downloading older mail again for its files: only what the user asked for, and no more a day than
//! the limit.

use super::child::CHILD;
use super::common::*;
use chrono::{Local, TimeZone};
use hankomail_lib::db::{self, Db};
use hankomail_lib::extract::backfill::{fetch_older, progress, DAILY_BYTES};
use hankomail_lib::extract::child::ARGUMENT;
use hankomail_lib::extract::reader::Reader;
use hankomail_lib::imap::{self, Session};
use hankomail_lib::model::{FilesProgress, Progress, Security, ServerSettings};
use hankomail_lib::{settings, store, sync};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// What the server says to a command instead of doing it: (part of the command, answer).
type Refusal = Option<(&'static str, &'static str)>;

/// A mail server on this computer with the messages of INBOX by their id. It notes what was
/// fetched, and calls `fetched` before it answers.
async fn server(mail: HashMap<u32, Vec<u8>>, refusal: Refusal, fetched: impl Fn(u32) + Send + 'static) -> Session {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let (read, mut write) = socket.into_split();
        let mut lines = BufReader::new(read).lines();
        write.write_all(b"* OK ready\r\n").await.unwrap();
        while let Ok(Some(line)) = lines.next_line().await {
            let (tag, command) = line.split_once(' ').unwrap();
            if let Some((_, answer)) = refusal.filter(|(part, _)| command.contains(part)) {
                write.write_all(format!("{tag} {answer}\r\n").as_bytes()).await.unwrap();
                continue;
            }
            if let Some(rest) = command.strip_prefix("UID FETCH ") {
                let uid: u32 = rest.split(' ').next().unwrap().parse().unwrap();
                fetched(uid);
                if let Some(raw) = mail.get(&uid) {
                    write.write_all(format!("* 1 FETCH (UID {uid} BODY[] {{{}}}\r\n", raw.len()).as_bytes()).await.unwrap();
                    write.write_all(raw).await.unwrap();
                    write.write_all(b")\r\n").await.unwrap();
                }
            }
            write.write_all(format!("{tag} OK done\r\n").as_bytes()).await.unwrap();
        }
    });
    let settings = ServerSettings {
        host: "127.0.0.1".into(),
        port,
        security: Security::None,
        username: "me".into(),
        trusted_certificate: None,
    };
    imap::connect(&settings, "pass").await.unwrap()
}

#[derive(Default)]
struct Heard(Mutex<Vec<FilesProgress>>);

impl sync::Notifier for Heard {
    fn progress(&self, _: Progress) {}
    fn changed(&self, _: i64) {}
    fn files(&self, progress: FilesProgress) {
        self.0.lock().unwrap().push(progress);
    }
}

/// Noon of a day in March 2026, where the user is.
fn march(day: u32) -> i64 {
    Local.with_ymd_and_hms(2026, 3, day, 12, 0, 0).unwrap().timestamp()
}

struct Case {
    db: Db,
    mail: HashMap<u32, Vec<u8>>,
    refusal: Refusal,
    reader: Arc<Reader>,
    heard: Heard,
}

impl Case {
    /// One message a day with a file, from the first of March on; its id is its day.
    fn new(days: u32) -> Self {
        let db = mailbox();
        let mut mail = HashMap::new();
        for day in 1..=days {
            let raw = message(&[("a.txt", "text/plain", format!("paper {day}").as_bytes())]);
            add(&db, day.into(), march(day), &raw);
            mail.insert(day, raw);
        }
        let reader = Arc::new(Reader::new(Path::new(CHILD).to_path_buf(), &[ARGUMENT]));
        let (running, own) = (reader.clone(), db.clone());
        tokio::spawn(async move { running.run(own).await });
        Case { db, mail, refusal: None, reader, heard: Heard::default() }
    }

    fn set(&self, key: &str, value: &str) {
        settings::store(&db::lock(&self.db), key, value).unwrap();
    }

    fn older(&self, on: &str, from: &str, to: &str) {
        self.set("files_older", on);
        self.set("files_older_from", from);
        self.set("files_older_to", to);
    }

    /// Runs it, and gives the messages the server was asked for.
    async fn run(&self) -> Vec<u32> {
        self.run_with(|_| {}).await
    }

    async fn run_with(&self, and: impl Fn(u32) + Send + 'static) -> Vec<u32> {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let note = asked.clone();
        let mut session = server(self.mail.clone(), self.refusal, move |uid| {
            note.lock().unwrap().push(uid);
            and(uid);
        })
        .await;
        fetch_older(&self.db, &mut session, 1, &self.reader, &self.heard).await.unwrap();
        // The connection is still good, whatever the server said.
        session.noop().await.unwrap();
        let asked = asked.lock().unwrap().clone();
        asked
    }

    fn progress(&self) -> (&'static str, i64, i64, Option<String>) {
        let p = progress(&db::lock(&self.db), &self.reader).unwrap();
        (p.state, p.read, p.total, p.reason)
    }

    fn status(&self, id: i64) -> String {
        stored(&self.db, id).1.join(",")
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_downloaded_again_unless_the_user_switched_it_on() {
    let case = Case::new(2);
    assert_eq!(case.run().await, [0; 0]);
    assert_eq!(case.progress(), ("idle", 0, 0, None));
    case.set("files_older", "off");
    assert_eq!(case.run().await, [0; 0]);
    assert_eq!(case.status(1), "waiting");

    case.set("files_older", "on");
    assert_eq!(case.progress(), ("paused", 0, 2, Some("Waiting for the mail server.".into())));
    assert_eq!(case.run().await, [2, 1], "newest first");
    assert_eq!(stored(&case.db, 1).0, ["paper 1"]);
    assert_eq!(case.progress(), ("idle", 2, 2, None));
    assert_eq!(case.run().await, [0; 0], "each message once");
}

#[tokio::test(flavor = "multi_thread")]
async fn each_limit_holds_alone_and_both_together_with_their_first_and_last_day() {
    for (from, to, expected) in [
        ("2026-03-03", "", vec![5, 4, 3]),
        ("", "2026-03-02", vec![2, 1]),
        ("2026-03-02", "2026-03-04", vec![4, 3, 2]),
        ("2026-03-04", "2026-03-02", vec![]),
        ("3 March", "", vec![]),
        ("", "2026-03-32", vec![]),
    ] {
        let case = Case::new(5);
        case.older("on", from, to);
        let total = expected.len() as i64;
        assert_eq!(case.progress().2, total, "{from:?} to {to:?}");
        assert_eq!(case.run().await, expected, "{from:?} to {to:?}");
        assert_eq!(case.progress(), ("idle", total, total, None));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn mail_past_the_days_message_text_is_kept_for_is_not_downloaded_again() {
    let case = Case::new(2);
    let today = Local::now().timestamp() - 60;
    db::lock(&case.db).execute("UPDATE messages SET date = ?1 WHERE id = 2", [today]).unwrap();
    case.set("files_older", "on");
    case.set("body_days", "30");
    assert_eq!(case.run().await, [2]);
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_off_stops_before_the_next_message_and_keeps_what_was_read() {
    let case = Case::new(3);
    case.older("on", "", "");
    let db = case.db.clone();
    let off = move |_| settings::store(&db::lock(&db), "files_older", "off").unwrap();
    assert_eq!(case.run_with(off).await, [3]);
    case.reader.quiet().await;
    assert_eq!(stored(&case.db, 3).0, ["paper 3"]);
    assert_eq!(case.status(2), "waiting");
    assert_eq!(case.progress(), ("idle", 0, 0, None));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_limit_for_a_day_holds() {
    let case = Case::new(3);
    case.older("on", "", "");
    let day = Local::now().format("%Y-%m-%d").to_string();
    let one = case.mail[&3].len() as i64;
    let spent = DAILY_BYTES - one - one / 2;
    assert!(db::spend(&db::lock(&case.db), 1, &day, spent, DAILY_BYTES).unwrap());
    assert_eq!(case.run().await, [3], "the second does not fit any more");
    let reason = "The limit for today is reached. Reading goes on tomorrow.";
    assert_eq!(case.progress(), ("paused", 1, 3, Some(reason.into())));
    assert_eq!(case.run().await, [0; 0]);

    db::lock(&case.db).execute("UPDATE file_budget SET day = '2026-01-01'", []).unwrap();
    assert_eq!(case.run().await, [2, 1], "the next day goes on");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_asks_to_wait_is_left_alone_for_the_day() {
    for refusal in [("UID FETCH", "NO [OVERQUOTA] Account exceeded command or bandwidth limits."), ("SELECT", "NO not now")] {
        let mut case = Case::new(2);
        case.refusal = Some(refusal);
        case.older("on", "", "");
        // Asked again each day, it must not make the message count as one that cannot be read.
        for _ in 0..7 {
            db::lock(&case.db).execute("UPDATE file_budget SET day = '2026-01-01'", []).unwrap();
            assert_eq!(case.run().await, [0; 0]);
            let reason = "The mail server asked to wait. Reading goes on tomorrow.";
            assert_eq!(case.progress(), ("paused", 0, 2, Some(reason.into())), "{refusal:?}");
        }
        assert_eq!((case.status(1), case.status(2)), ("waiting".into(), "waiting".into()));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_the_server_does_not_give_is_given_up_after_a_few_tries() {
    let mut case = Case::new(2);
    case.mail.remove(&2);
    case.older("on", "", "");
    let mut asked = Vec::new();
    for _ in 0..8 {
        asked.extend(case.run().await);
    }
    assert_eq!(asked, [2, 2, 2, 2, 2, 1]);
    assert_eq!((case.status(1), case.status(2)), ("read".into(), "broken".into()));
}

#[tokio::test(flavor = "multi_thread")]
async fn progress_is_told_as_it_goes_and_at_the_end() {
    let case = Case::new(3);
    case.older("on", "", "");
    case.run().await;
    let heard = case.heard.0.lock().unwrap();
    let steps: Vec<_> = heard.iter().map(|p| (p.state, p.read, p.total)).collect();
    assert_eq!(steps.first(), Some(&("reading", 0, 3)));
    assert_eq!(steps.last(), Some(&("idle", 3, 3)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_connection_is_an_error_and_the_message_is_tried_again() {
    let case = Case::new(1);
    case.older("on", "", "");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let (read, mut write) = socket.into_split();
        let mut lines = BufReader::new(read).lines();
        write.write_all(b"* OK ready\r\n").await.unwrap();
        while let Ok(Some(line)) = lines.next_line().await {
            if line.contains("UID FETCH") {
                write.write_all(b"* 1 FETCH (UID 1 BODY[] {500}\r\nhalf").await.unwrap();
                return;
            }
            let tag = line.split(' ').next().unwrap();
            write.write_all(format!("{tag} OK done\r\n").as_bytes()).await.unwrap();
        }
    });
    let settings = ServerSettings {
        host: "127.0.0.1".into(),
        port,
        security: Security::None,
        username: "me".into(),
        trusted_certificate: None,
    };
    let mut session = imap::connect(&settings, "pass").await.unwrap();
    assert!(fetch_older(&case.db, &mut session, 1, &case.reader, &case.heard).await.is_err());
    assert_eq!(case.progress().0, "paused");
    assert_eq!(case.run().await, [1]);
    assert_eq!(case.status(1), "read");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_the_server_refuses_does_not_hold_up_the_others_for_ever() {
    let mut case = Case::new(2);
    case.refusal = Some(("UID FETCH 2 ", "NO [SERVERBUG] cannot read this message"));
    case.older("on", "", "");
    assert_eq!(case.run().await, [0; 0]);
    db::lock(&case.db).execute("UPDATE file_budget SET day = '2026-01-01'", []).unwrap();
    assert_eq!(case.run().await, [1]);
    assert_eq!((case.status(1), case.status(2)), ("read".into(), "broken".into()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_does_not_start_the_day_anew() {
    const KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    let folder = std::env::temp_dir().join(format!("hankomail-day-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("mail.db");
    let day = Local::now().format("%Y-%m-%d").to_string();
    let conn = store::open(&path, KEY).unwrap();
    conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'katy@example.com', 'imap')", []).unwrap();
    assert!(db::spend(&conn, 1, &day, DAILY_BYTES - 10, DAILY_BYTES).unwrap());
    drop(conn);

    let conn = store::open(&path, KEY).unwrap();
    assert_eq!(db::file_budget(&conn, 1, &day).unwrap(), (DAILY_BYTES - 10, 0));
    assert!(!db::spend(&conn, 1, &day, 11, DAILY_BYTES).unwrap());
    drop(conn);

    let conn = store::open(&path, KEY).unwrap();
    assert!(!db::spend(&conn, 1, &day, 1, DAILY_BYTES).unwrap(), "the account has stopped for the day");
    drop(conn);
    std::fs::remove_dir_all(&folder).unwrap();
}
