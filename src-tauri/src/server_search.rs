//! Searches the mail servers for message text that is not downloaded yet, and downloads what they find.

use std::collections::HashSet;

use async_imap::imap_proto::{MailboxDatum, Response, Status};
use tokio::io::AsyncWriteExt;

use crate::db;
use crate::error::{Error, Result};
use crate::imap::Session;

mod outlook;
use crate::sessions::{return_session, take_session, AccountOwner};
use crate::state::AppState;
use crate::sync::{fetch_selected, Notifier};

/// How many messages are fetched at once, and how many times for each folder.
const AT_ONCE: usize = 20;
const TIMES: usize = 10;

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Found {
    /// The messages whose text was downloaded.
    pub(crate) fetched: u32,
    /// Those that match too and are still to be downloaded: searching again fetches them.
    pub(crate) left: u32,
    /// The accounts that could not be searched, each with the reason.
    pub(crate) failed: Vec<String>,
}

/// What a folder is searched with: the mail server's own search, or the Message-IDs Outlook found.
enum Ask {
    Imap(String),
    Ids(HashSet<String>),
}

/// Outlook's mail server searches for plain English letters only: other words go to Outlook's own search.
fn over_graph(kind: &str, criteria: &str) -> bool {
    kind == "outlook" && criteria.starts_with("CHARSET")
}

/// Finds messages that hold all the `words`, in one account or in all of them.
pub(crate) async fn search(state: &AppState, words: &[String], account_id: Option<i64>, notifier: &dyn Notifier) -> Result<Found> {
    let (mut fetched, mut left, mut failed) = (HashSet::new(), HashSet::new(), Vec::new());
    let Some(criteria) = criteria(words)? else { return Ok(Found::default()) };
    // Capture every owner with the account list. An earlier search can take
    // long enough for a later account to be removed and its ID reused.
    let accounts = {
        let _reading = state.credentials.lock().await;
        state.read(db::list_accounts).await?.into_iter()
            .filter(|a| a.kind != "pop3" && account_id.is_none_or(|id| id == a.id))
            .map(|a| (AccountOwner::new(&state.renewals, a.id), a))
            .collect::<Vec<_>>()
    };
    for (owner, account) in accounts {
        if owner.check().is_err() { continue }
        let asked = match over_graph(&account.kind, &criteria) {
            true => outlook::message_ids(state, &owner, &cleaned(words)).await.map(Ask::Ids),
            false => Ok(Ask::Imap(criteria.clone())),
        };
        let searched = match asked {
            Ok(ask) => search_mailbox(state, &ask, &owner, notifier, &mut fetched, &mut left).await,
            Err(error) => Err(error),
        };
        if let Err(error) = searched {
            failed.push(format!("{}: {}", account.address, error.0));
        }
    }
    Ok(Found { fetched: fetched.len() as u32, left: left.difference(&fetched).count() as u32, failed })
}

/// Searches every folder of one account, and adds the messages to those `fetched` and `left`.
async fn search_mailbox(
    state: &AppState,
    ask: &Ask,
    owner: &AccountOwner,
    notifier: &dyn Notifier,
    fetched: &mut HashSet<i64>,
    left: &mut HashSet<i64>,
) -> Result<()> {
    owner.check()?;
    let account = owner.id;
    let folders = state.read(move |conn| db::account_folders(conn, account)).await?;
    let mut skipped = folders.is_empty();
    let before = fetched.len();
    let mut active = None;
    for (folder_id, path) in folders {
        // Graph has done the search. Only open IMAP for folders where
        // there are actually messages to download.
        let (criteria, mut missing) = match ask {
            Ask::Ids(ids) => {
                let ids: Vec<String> = ids.iter().cloned().collect();
                let missing = state.read(move |conn| {
                    let hits = db::uids_with_message_ids(conn, folder_id, &ids)?;
                    db::without_body(conn, folder_id, &hits)
                }).await?;
                if missing.is_empty() { continue }
                (None, missing)
            }
            Ask::Imap(criteria) => (Some(criteria), Vec::new()),
        };
        let session = match &mut active {
            Some(session) => session,
            None => active.insert(take_session(state, account).await?),
        };
        owner.check()?;
        let Ok(selected) = session.select(&path).await else {
            skipped = true;
            continue;
        };
        if let Some(criteria) = criteria {
            let hits = uid_search(session, criteria).await?;
            missing = state.read(move |conn| db::without_body(conn, folder_id, &hits)).await?;
        }
        let (now, later) = missing.split_at(missing.len().min(AT_ONCE * TIMES));
        for chunk in now.chunks(AT_ONCE) {
            fetch_selected(&state.db, session, (&path,selected.uid_validity), chunk, notifier, Some(owner)).await?;
            fetched.extend(chunk.iter().map(|(id, _)| *id));
        }
        left.extend(later.iter().map(|(id, _)| *id));
    }
    if let Some(session) = active { return_session(state, account, session).await; }
    if fetched.len() > before { notifier.changed(account); }
    if skipped {
        return Err(Error("Some folders could not be searched.".into()));
    }
    Ok(())
}

/// The words as an IMAP search, or nothing when none is left to search for.
fn criteria(words: &[String]) -> Result<Option<String>> {
    let words = cleaned(words);
    // A quoted word holds plain letters only: any other goes as a literal, counted in bytes.
    let asked: Vec<String> = words
        .iter()
        .map(|word| match word.is_ascii() {
            true => format!("TEXT \"{word}\""),
            false => format!("TEXT {{{}}}\r\n{word}", word.len()),
        })
        .collect();
    let charset = if words.iter().all(|word| word.is_ascii()) { "" } else { "CHARSET UTF-8 " };
    Ok(Some(asked.join(" ")).filter(|asked| !asked.is_empty()).map(|asked| format!("{charset}{asked}")))
}

/// The words to search for. Without quotes and line ends a word cannot end the search and begin
/// a command of its own.
fn cleaned(words: &[String]) -> Vec<String> {
    let words = words.iter().map(|word| word.replace(|c: char| c.is_control() || matches!(c, '\\' | '"'), ""));
    words.filter(|word| !word.trim().is_empty()).collect()
}

/// The UIDs that match. A search with literals waits for the server's go-ahead before each one.
async fn uid_search(session: &mut Session, criteria: &str) -> Result<Vec<u32>> {
    if !criteria.contains("\r\n") {
        return Ok(session.uid_search(criteria).await?.into_iter().collect());
    }
    let mut parts = criteria.split("\r\n");
    let tag = session.run_command(format!("UID SEARCH {}", parts.next().unwrap_or_default())).await?;
    for part in parts {
        let answer = session.read_response().await?.ok_or_else(|| Error("The server closed the connection.".into()))?;
        if !matches!(answer.parsed(), Response::Continue { .. }) {
            return Err(Error("The server cannot search for these words.".into()));
        }
        let stream = session.get_mut();
        stream.write_all(format!("{part}\r\n").as_bytes()).await?;
        stream.flush().await?;
    }
    let mut uids = Vec::new();
    while let Some(answer) = session.read_response().await? {
        match answer.parsed() {
            Response::MailboxData(MailboxDatum::Search(found)) => uids.extend(found),
            Response::Done { tag: done, status, .. } if *done == tag => {
                return match status {
                    Status::Ok => Ok(uids),
                    _ => Err(Error("The server cannot search for these words.".into())),
                };
            }
            _ => {}
        }
    }
    Err(Error("The server closed the connection.".into()))
}

#[cfg(test)]
async fn search_account(
    state: &AppState, ask: &Ask, id: i64, notifier: &dyn Notifier,
    fetched: &mut HashSet<i64>, left: &mut HashSet<i64>,
) -> Result<()> {
    let owner = AccountOwner::new(&state.renewals, id);
    search_mailbox(state, ask, &owner, notifier, fetched, left).await
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    use super::*;
    use crate::imap::{IoStream, Session};
    use crate::model::{AccountSettings, ImapSettings, Security};
    use crate::sync::Silent;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn every_word_must_be_in_the_message() {
        assert_eq!(criteria(&words(&["invoice", "march 2026"])).unwrap().unwrap(), "TEXT \"invoice\" TEXT \"march 2026\"");
    }

    #[test]
    fn a_word_cannot_hold_a_command_of_its_own() {
        let asked = words(&["a\" DELETED", "b\\", "c\r\nA9 DELETE INBOX"]);
        assert_eq!(criteria(&asked).unwrap().unwrap(), "TEXT \"a DELETED\" TEXT \"b\" TEXT \"cA9 DELETE INBOX\"");
    }

    #[test]
    fn a_word_with_nothing_in_it_is_not_searched_for() {
        assert_eq!(criteria(&words(&["\"", " ", "\r\n"])).unwrap(), None, "it would match all mail");
        assert_eq!(criteria(&words(&["\"\"", "boat"])).unwrap().unwrap(), "TEXT \"boat\"");
    }

    #[test]
    fn a_word_in_other_letters_is_sent_counted_in_bytes() {
        let asked = criteria(&words(&["Zürich", "boat"])).unwrap().unwrap();
        assert_eq!(asked, "CHARSET UTF-8 TEXT {7}\r\nZürich TEXT \"boat\"");
    }

    /// A signed-in connection to a server where every message matches in every folder. `uids`: those it finds.
    pub(crate) async fn server(uids: std::ops::RangeInclusive<u32>) -> (Session, Arc<Mutex<Vec<String>>>) {
        let (ours, theirs) = tokio::io::duplex(1 << 20);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hearing = heard.clone();
        tokio::spawn(async move {
            let (read, mut write) = tokio::io::split(theirs);
            let mut lines = BufReader::new(read).lines();
            write.write_all(b"* OK ready\r\n").await.unwrap();
            let mut begun = String::new();
            while let Ok(Some(line)) = lines.next_line().await {
                // A line that ends in a count goes on with that many bytes, once the server says so.
                if line.ends_with('}') {
                    begun += &format!("{line}\r\n");
                    write.write_all(b"+ go ahead\r\n").await.unwrap();
                    continue;
                }
                let line = std::mem::take(&mut begun) + &line;
                let (tag, command) = line.split_once(' ').unwrap();
                hearing.lock().unwrap().push(command.to_string());
                let mut said = String::new();
                if command.starts_with("UID SEARCH") {
                    said = format!("* SEARCH {}\r\n", uids.clone().map(|uid| uid.to_string()).collect::<Vec<_>>().join(" "));
                } else if let Some(asked) = command.strip_prefix("UID FETCH ") {
                    for uid in asked.split(' ').next().unwrap().split(',') {
                        let mail = format!("Subject: Boat {uid}\r\n\r\nBoat {uid} leaves at nine.\r\n");
                        said += &format!("* {uid} FETCH (UID {uid} BODY[] {{{}}}\r\n{mail})\r\n", mail.len());
                    }
                } else if command.starts_with("SELECT") {
                    said = "* 1 EXISTS\r\n* 0 RECENT\r\n".into();
                }
                write.write_all(format!("{said}{tag} OK done\r\n").as_bytes()).await.unwrap();
            }
        });
        let mut client = async_imap::Client::new(Box::new(ours) as Box<dyn IoStream>);
        client.read_response().await.unwrap();
        let session = client.login("katy", "pass").await.map_err(|(error, _)| error).unwrap();
        (session, heard)
    }

    /// A signed-in connection to a server that then never answers again, and does not hang up either.
    pub(crate) async fn silent_server() -> Session {
        let (ours, mut theirs) = tokio::io::duplex(1 << 20);
        theirs.write_all(b"* OK ready\r\nA0001 OK done\r\n").await.unwrap();
        tokio::spawn(async move {
            let _open = theirs;
            std::future::pending::<()>().await
        });
        let mut client = async_imap::Client::new(Box::new(ours) as Box<dyn IoStream>);
        client.read_response().await.unwrap();
        client.login("katy", "pass").await.map_err(|(error, _)| error).unwrap()
    }

    /// Katy's account with `count` messages in the folder INBOX, and the first one in Work too. None has its text.
    pub(crate) async fn mailbox(count: u32) -> AppState {
        let state = AppState::new(crate::store::open_in_memory().unwrap());
        state
            .write(move |conn| {
                conn.execute_batch("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy Reid', 'imap'), (2, 'katy@pop.example', 'Katy Reid', 'pop3');
                    INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox'), (11, 1, 'Work', 'Work', 'custom');")?;
                for uid in 1..=count {
                    conn.execute("INSERT INTO messages (id, account_id, from_name, from_address, subject, date, thread_key) VALUES (?1, 1, 'Lena', 'lena@vogt.example', 'Boat', ?1, ?1)", [uid])?;
                    conn.execute("INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (?1, 'Boat', 'Lena', '', '')", [uid])?;
                    conn.execute("INSERT INTO message_folders (message_id, folder_id, uid) VALUES (?1, 10, ?1)", [uid])?;
                }
                conn.execute("INSERT INTO message_folders (message_id, folder_id, uid) VALUES (1, 11, 1)", [])?;
                Ok(())
            })
            .await
            .unwrap();
        state
    }

    async fn texts(state: &AppState) -> i64 {
        state.read(|conn| Ok(conn.query_row("SELECT count(*) FROM bodies WHERE plain LIKE 'Boat % leaves at nine.%'", [], |r| r.get(0))?)).await.unwrap()
    }

    #[tokio::test]
    async fn all_mail_reports_a_skipped_folder_and_searches_the_next_one() {
        use tokio::io::AsyncReadExt;

        let state = mailbox(1).await;
        let (ours, mut theirs) = tokio::io::duplex(2048);
        theirs.write_all(b"* OK ready\r\nA0001 OK login\r\nA0002 OK noop\r\nA0003 NO unavailable\r\nA0004 OK selected\r\n* SEARCH\r\nA0005 OK done\r\n").await.unwrap();
        theirs.shutdown().await.unwrap();
        let mut client = async_imap::Client::new(Box::new(ours) as Box<dyn IoStream>);
        client.read_response().await.unwrap();
        let session = client.login("katy", "pass").await.map_err(|(error, _)| error).unwrap();
        state.interactive.lock().await.insert(1, session);
        let found = search(&state, &words(&["nine"]), None, &Silent).await.unwrap();
        assert_eq!(found.failed.len(), 1);
        let mut commands = String::new();
        state.interactive.lock().await.clear();
        theirs.read_to_string(&mut commands).await.unwrap();
        assert!(commands.contains("UID SEARCH"));
    }

    #[tokio::test]
    async fn delayed_download_cannot_fill_a_replacement_mailbox() {
        replace_during_download(false).await;
    }

    #[tokio::test]
    async fn delayed_search_cannot_fill_a_replacement_mailbox() {
        replace_during_download(true).await;
    }

    async fn replace_during_download(searching: bool) {
        let state = mailbox(1).await;
        let (ours, mut theirs) = tokio::io::duplex(4096);
        theirs.write_all(b"* OK ready\r\nA0001 OK login\r\nA0002 OK noop\r\nA0003 OK selected\r\n").await.unwrap();
        if searching { theirs.write_all(b"* SEARCH 1\r\nA0004 OK done\r\n").await.unwrap(); }
        let mut client = async_imap::Client::new(Box::new(ours) as Box<dyn IoStream>);
        client.read_response().await.unwrap();
        let session = client.login("katy", "pass").await.map_err(|(error, _)| error).unwrap();
        state.interactive.lock().await.insert(1, session);

        let replace_during_fetch = async {
            let mut lines = BufReader::new(&mut theirs).lines();
            let tag = loop {
                let line = lines.next_line().await.unwrap().expect("expected UID FETCH");
                if let Some((tag, _)) = line.split_once(" UID FETCH ") { break tag.to_string() }
            };
            let _removing = state.credentials.lock().await;
            db::delete_account(&state.conn(), 1).unwrap();
            crate::sessions::retire_account(&state, &crate::calendar::Runtime::default(), 1).await;
            state.conn().execute_batch(
                "INSERT INTO accounts (id, address, kind) VALUES (1, 'other@example.test', 'imap');
                 INSERT INTO folders (id, account_id, path, name) VALUES (10, 1, 'INBOX', 'Inbox');
                 INSERT INTO messages (id, account_id, date) VALUES (1, 1, 0);
                 INSERT INTO message_folders (message_id, folder_id, uid) VALUES (1, 10, 1);"
            ).unwrap();
            let mail = "Subject: Old\r\n\r\nOld mailbox\r\n";
            let reply = format!("* 1 FETCH (UID 1 BODY[] {{{}}}\r\n{mail})\r\n{tag} OK done\r\n", mail.len());
            theirs.write_all(reply.as_bytes()).await.unwrap();
            theirs.shutdown().await.unwrap();
        };
        let download = async {
            if searching {
                let found = search(&state, &words(&["nine"]), Some(1), &Silent).await.unwrap();
                assert_eq!(found.fetched, 0);
            } else {
                assert!(crate::commands::messages::load_message(&state, 1, &Silent).await.is_err());
            }
        };
        tokio::join!(download, replace_during_fetch);
        assert!(!db::has_body(&state.conn(), 1).unwrap(), "the old download reached a new message");
    }

    #[tokio::test]
    async fn a_search_cannot_start_on_a_replacement_while_another_account_is_busy() {
        let state = mailbox(1).await;
        state.conn().execute("UPDATE accounts SET kind='imap' WHERE id=2", []).unwrap();
        let mut sessions = state.interactive.lock().await;
        sessions.insert(1, server(1..=1).await.0);
        let query = words(&["nine"]);
        let searching = search(&state, &query, None, &Silent);
        tokio::pin!(searching);
        tokio::select! {
            _ = &mut searching => panic!("the first session was still held"),
            _ = async {
                while !state.renewals.lock().unwrap().contains_key(&1) { tokio::task::yield_now().await; }
            } => {}
        }
        db::delete_account(&state.conn(), 2).unwrap();
        state.renewals.lock().unwrap().remove(&2);
        assert_eq!(db::insert_account(&state.conn(), "new@example.test", "", "imap", &Default::default()).unwrap(), 2);
        db::upsert_folder(&state.conn(), 2, "INBOX", "Inbox", "inbox").unwrap();
        let (replacement, heard) = server(1..=1).await;
        sessions.insert(2, replacement);
        drop(sessions);
        searching.await.unwrap();
        assert!(!heard.lock().unwrap().iter().any(|cmd| cmd.starts_with("UID SEARCH")));
    }

    #[tokio::test]
    async fn what_the_server_finds_is_downloaded() {
        let state = mailbox(3).await;
        let (session, heard) = server(2..=3).await;
        state.interactive.lock().await.insert(1, session);
        let found = search(&state, &words(&["nine"]), None, &Silent).await.unwrap();
        assert_eq!(found, Found { fetched: 2, ..Found::default() });
        assert_eq!(texts(&state).await, 2);
        assert_eq!(heard.lock().unwrap().iter().filter(|said| *said == "UID SEARCH TEXT \"nine\"").count(), 2, "in both folders");
        assert!(state.interactive.lock().await.contains_key(&1), "the connection is kept for the next time");
        assert_eq!(search(&state, &words(&["nine"]), Some(1), &Silent).await.unwrap().fetched, 0, "nothing twice");
        assert_eq!(search(&state, &words(&["nine"]), Some(2), &Silent).await.unwrap().fetched, 0, "a POP3 server cannot search");
    }

    #[tokio::test]
    async fn what_did_not_fit_is_counted_and_comes_the_next_time() {
        let state = mailbox(205).await;
        state.interactive.lock().await.insert(1, server(1..=205).await.0);
        let asked = words(&["nine"]);
        assert_eq!(search(&state, &asked, None, &Silent).await.unwrap(), Found { fetched: 200, left: 5, failed: Vec::new() });
        assert_eq!(search(&state, &asked, None, &Silent).await.unwrap(), Found { fetched: 5, ..Found::default() });
        assert_eq!(texts(&state).await, 205);
    }

    #[tokio::test]
    async fn a_word_in_other_letters_is_searched_for_on_the_server() {
        let state = mailbox(3).await;
        let (session, heard) = server(2..=3).await;
        state.interactive.lock().await.insert(1, session);
        let found = search(&state, &words(&["Zürich"]), Some(1), &Silent).await.unwrap();
        assert_eq!(found, Found { fetched: 2, ..Found::default() });
        assert_eq!(texts(&state).await, 2);
        let asked = "UID SEARCH CHARSET UTF-8 TEXT {7}\r\nZürich";
        assert_eq!(heard.lock().unwrap().iter().filter(|said| *said == asked).count(), 2, "in both folders");
        assert!(state.interactive.lock().await.contains_key(&1), "the connection is kept for the next time");
    }

    #[tokio::test]
    async fn messages_outlook_finds_by_their_message_id_are_downloaded() {
        let state = mailbox(3).await;
        state.write(|conn| Ok(conn.execute_batch("UPDATE messages SET message_id = 'm' || id || '@x.example'")?)).await.unwrap();
        let (session, heard) = server(1..=3).await;
        state.interactive.lock().await.insert(1, session);
        let found = HashSet::from(["m2@x.example".to_string(), "m9@x.example".to_string()]);
        let (mut fetched, mut left) = (HashSet::new(), HashSet::new());
        search_account(&state, &Ask::Ids(found), 1, &Silent, &mut fetched, &mut left).await.unwrap();
        assert_eq!(fetched, HashSet::from([2]));
        assert_eq!(texts(&state).await, 1);
        assert!(!heard.lock().unwrap().iter().any(|said| said.starts_with("UID SEARCH")), "the mail server is not asked");
    }

    #[test]
    fn only_outlook_is_asked_over_graph_and_only_for_other_letters() {
        assert!(over_graph("outlook", "CHARSET UTF-8 TEXT {7}\r\nZürich"));
        assert!(!over_graph("outlook", "TEXT \"boat\""));
        assert!(!over_graph("gmail", "CHARSET UTF-8 TEXT {7}\r\nZürich"));
    }

    #[tokio::test]
    async fn nothing_is_asked_without_a_word() {
        let state = mailbox(1).await;
        assert_eq!(search(&state, &words(&["\""]), None, &Silent).await.unwrap(), Found::default());
    }

    #[tokio::test]
    async fn an_account_that_cannot_be_searched_does_not_keep_the_others_from_it() {
        let state = mailbox(3).await;
        state
            .write(|conn| Ok(conn.execute_batch("UPDATE accounts SET kind = 'imap' WHERE id = 2; UPDATE accounts SET position = 3 - id;")?))
            .await
            .unwrap();
        state.interactive.lock().await.insert(1, server(1..=3).await.0);
        let found = search(&state, &words(&["nine"]), None, &Silent).await.unwrap();
        assert_eq!((found.fetched, found.failed.len()), (3, 1), "{found:?}");
        assert!(found.failed[0].starts_with("katy@pop.example: "), "{found:?}");
    }

    /// Katy's mailbox on the local mail server of docs/development.md, without its texts. Nothing without that server.
    /// The guard keeps away the tests that report a change of the network, which ends every connection.
    pub(crate) async fn real_mailbox() -> Option<(AppState, i64, tokio::sync::MutexGuard<'static, ()>)> {
        let Ok(target) = std::env::var("HANKOMAIL_TEST_IMAP") else {
            eprintln!("HANKOMAIL_TEST_IMAP not set; skipping");
            return None;
        };
        let alone = crate::network::tests::SERIAL.lock().await;
        let (host, port) = target.split_once(':').unwrap();
        let imap = ImapSettings { host: host.into(), port: port.parse().unwrap(), security: Security::None, username: "katy@work.test".into(), trusted_certificate: None };
        let state = AppState::new(crate::store::open_in_memory().unwrap());
        let mut session = crate::imap::connect(&imap, "pass").await.unwrap();
        let settings = AccountSettings { imap: Some(imap), ..Default::default() };
        let account = db::insert_account(&state.conn(), "katy@work.test", "Katy Reid", "imap", &settings).unwrap();
        crate::sync::sync_headers(&state.db, &mut session, account, &Silent).await.unwrap();
        state.interactive.lock().await.insert(account, session);
        // The newest texts came along with the headers.
        state.write(|conn| Ok(conn.execute_batch("DELETE FROM bodies; UPDATE search_index SET body = '';")?)).await.unwrap();
        Some((state, account, alone))
    }

    #[tokio::test]
    async fn a_real_server_is_searched_and_its_mail_stays_unread() {
        let Some((state, account, _alone)) = real_mailbox().await else { return };
        let asked = words(&["updated instructions", "Laurence"]);
        assert_eq!(search(&state, &asked, None, &Silent).await.unwrap(), Found { fetched: 1, ..Found::default() });
        let (uid, text) = state
            .read(|conn| Ok(conn.query_row("SELECT f.uid, b.plain FROM bodies b JOIN message_folders f ON f.message_id = b.message_id", [], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)))?))
            .await
            .unwrap();
        assert!(text.contains("updated instructions for expense reports"), "{text}");
        assert_eq!(search(&state, &asked, None, &Silent).await.unwrap(), Found::default());

        let mut session = take_session(&state, account).await.unwrap();
        session.select("INBOX").await.unwrap();
        let flags = crate::imap::fetch(&mut session, &uid.to_string(), "(UID FLAGS)").await.unwrap();
        assert!(crate::imap::flags_of(&flags[0]).0, "it was marked as read");
    }
}

#[cfg(test)]
mod body_request_tests {
    use super::*;
    use super::tests::{mailbox, server};
    use crate::sync::Silent;

    #[tokio::test]
    async fn keep_the_folder_selected_after_search_and_across_body_batches() {
        let state = mailbox(45).await;
        let (session, heard) = server(2..=45).await;
        state.interactive.lock().await.insert(1, session);
        let found = search(&state, &["nine".into()], Some(1), &Silent).await.unwrap();
        assert_eq!(found, Found { fetched: 44, ..Found::default() });
        let commands = heard.lock().unwrap();
        let count = |prefix| commands.iter().filter(|cmd| cmd.starts_with(prefix)).count();
        assert_eq!((count("SELECT "), count("UID SEARCH "), count("UID FETCH ")), (2, 2, 3));
    }

    #[tokio::test]
    async fn outlook_search_does_not_select_folders_without_missing_matches() {
        let state = mailbox(3).await;
        state.conn().execute_batch("UPDATE messages SET message_id = 'm' || id || '@x.example'").unwrap();
        let (session, heard) = server(1..=3).await;
        state.interactive.lock().await.insert(1, session);
        let found = Ask::Ids(HashSet::from(["m2@x.example".into()]));
        let (mut fetched, mut left) = (HashSet::new(), HashSet::new());
        search_account(&state, &found, 1, &Silent, &mut fetched, &mut left).await.unwrap();
        assert_eq!(fetched, HashSet::from([2]));
        assert_eq!(heard.lock().unwrap().iter().filter(|s| s.starts_with("SELECT ")).count(), 1);
    }

    #[tokio::test]
    async fn graph_matches_already_on_disk_leave_imap_idle() {
        let state = mailbox(3).await;
        state.conn().execute_batch("UPDATE messages SET message_id = 'm' || id || '@x.example'").unwrap();
        db::save_body(&mut state.conn(), 2, &crate::parse::Body::default()).unwrap();
        let (session, heard) = server(1..=3).await;
        state.interactive.lock().await.insert(1, session);
        let before = heard.lock().unwrap().len();
        let found = Ask::Ids(HashSet::from(["m2@x.example".into()]));
        let (mut fetched, mut left) = (HashSet::new(), HashSet::new());
        search_account(&state, &found, 1, &Silent, &mut fetched, &mut left).await.unwrap();
        assert!(fetched.is_empty());
        assert_eq!(heard.lock().unwrap().len() - before, 0);
    }
}
