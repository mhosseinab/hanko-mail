//! Searches the mail servers for message text that is not downloaded yet, and downloads what they find.

use std::collections::HashSet;

use crate::db;
use crate::error::{Error, Result};
use crate::sessions::{return_session, take_session};
use crate::state::AppState;
use crate::sync::{fetch_bodies, Notifier};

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

/// Finds messages that hold all the `words`, in one account or in all of them.
pub(crate) async fn search(state: &AppState, words: &[String], account_id: Option<i64>, notifier: &dyn Notifier) -> Result<Found> {
    let (mut fetched, mut left, mut failed) = (HashSet::new(), HashSet::new(), Vec::new());
    let Some(criteria) = criteria(words)? else { return Ok(Found::default()) };
    let accounts = state
        .read(db::list_accounts)
        .await?
        .into_iter()
        .filter(|a| account_id.is_none_or(|id| id == a.id))
        // A POP3 server cannot search; all of its mail is downloaded already.
        .filter(|a| a.kind != "pop3");
    for account in accounts {
        if let Err(error) = search_account(state, &criteria, account.id, notifier, &mut fetched, &mut left).await {
            failed.push(format!("{}: {}", account.address, error.0));
        }
    }
    Ok(Found { fetched: fetched.len() as u32, left: left.difference(&fetched).count() as u32, failed })
}

/// Searches every folder of one account, and adds the messages to those `fetched` and `left`.
async fn search_account(
    state: &AppState,
    criteria: &str,
    account: i64,
    notifier: &dyn Notifier,
    fetched: &mut HashSet<i64>,
    left: &mut HashSet<i64>,
) -> Result<()> {
    let mut session = take_session(state, account).await?;
    let folders = state.read(move |conn| db::account_folders(conn, account)).await?;
    for (folder_id, path) in folders {
        if session.select(&path).await.is_err() {
            continue;
        }
        let hits: Vec<u32> = session.uid_search(criteria).await?.into_iter().collect();
        let missing = state.read(move |conn| db::without_body(conn, folder_id, &hits)).await?;
        let (now, later) = missing.split_at(missing.len().min(AT_ONCE * TIMES));
        for chunk in now.chunks(AT_ONCE) {
            fetch_bodies(&state.db, &mut session, &path, chunk, notifier).await?;
            fetched.extend(chunk.iter().map(|(id, _)| *id));
        }
        left.extend(later.iter().map(|(id, _)| *id));
    }
    return_session(state, account, session).await;
    notifier.changed(account);
    Ok(())
}

/// The words as an IMAP search, or nothing when none is left to search for.
fn criteria(words: &[String]) -> Result<Option<String>> {
    if !words.iter().all(|word| word.is_ascii()) {
        return Err(Error("Server search only supports plain English letters and digits for now.".into()));
    }
    // Without quotes and line ends a word cannot end the search and begin a command of its own.
    let words = words.iter().map(|word| word.replace(|c: char| c.is_control() || matches!(c, '\\' | '"'), ""));
    let asked: Vec<String> = words.filter(|word| !word.trim().is_empty()).map(|word| format!("TEXT \"{word}\"")).collect();
    Ok(Some(asked.join(" ")).filter(|asked| !asked.is_empty()))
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
        assert!(criteria(&words(&["Zürich"])).unwrap_err().0.starts_with("Server search only supports"));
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
            while let Ok(Some(line)) = lines.next_line().await {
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
