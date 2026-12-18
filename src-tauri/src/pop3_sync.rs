//! Keeping the local database in step with a POP3 account: one round downloads what is new
//! into the Inbox and, when the user chose so, deletes server copies of mail put in Trash.
//! POP3 has no folders and no flags; everything else about a message lives only here.

use std::collections::HashMap;

use tokio::io::{AsyncRead, AsyncWrite};

use crate::arrivals::{inbox_filters, NewHeaders};
use crate::db::{self, Db};
use crate::error::{Error, Result};
use crate::imap::IoStream;
use crate::model::{Security, ServerSettings};
use crate::pop3::{Fetched, Pop3};
use crate::sync::{in_turns, Notifier};

const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

/// Connect over TLS and sign in. POP3 is offered over TLS only (usually port 995):
/// STARTTLS can be stripped by anyone on the way, and a plain connection would send
/// the password in the clear.
pub async fn connect(
    settings: &ServerSettings,
    password: &str,
) -> Result<Pop3<Box<dyn IoStream>>> {
    if settings.security != Security::Tls {
        return Err(Error("HankoMail connects to POP3 servers only with TLS (usually port 995).".into()));
    }
    let open = async {
        // Fails instead of hanging when the connection dies quietly (see network.rs).
        let tcp = crate::network::Watched::new(
            tokio::net::TcpStream::connect((settings.host.as_str(), settings.port)).await?,
        );
        let tls = crate::imap::tls(&settings.host, tcp, settings.trusted_certificate.as_deref())
            .await
            .map_err(|e| settings.explain_certificate_error(e.0))?;
        let mut pop = Pop3::greeted(tls).await?;
        pop.sign_in(&settings.username, password).await?;
        Ok(pop)
    };
    match tokio::time::timeout(CONNECT_TIMEOUT, open).await {
        Ok(result) => result,
        Err(_) => Err(Error(format!("Connecting to {} timed out.", settings.host))),
    }
}

/// One round on a signed-in session. Deletions take effect only when the server
/// confirms the end of the session; only then are they recorded here. Mail stored before
/// a failure is still filtered and announced.
pub async fn sync_round<S: AsyncRead + AsyncWrite + Unpin>(
    db: &Db,
    pop: Pop3<S>,
    account_id: i64,
    delete_from_server: bool,
    notifier: &dyn Notifier,
) -> Result<()> {
    let (inbox, known, first_done, filters) = in_turns(db, move |db| {
        let filters = inbox_filters(db, true)?;
        let conn = db::lock(db);
        let inbox = db::folder_by_role(&conn, account_id, "inbox")?
            .ok_or("This account has no Inbox.")?
            .0;
        Ok((inbox, db::active_uids(&conn, account_id)?, db::first_round_done(&conn, account_id)?, filters))
    }).await?;
    // Until one round brings in the whole mailbox, nothing is announced or filtered.
    let mut run = NewHeaders::new((account_id, inbox), true, first_done, &filters);
    let exchanged = exchange(db, pop, &known, &mut run, delete_from_server, notifier).await;
    run.finish(db, filters.rules, notifier).await?;
    exchanged
}

/// Downloads what is new, asks the server to delete what was deleted here, and ends the session.
async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(
    db: &Db,
    mut pop: Pop3<S>,
    known: &std::collections::HashSet<String>,
    run: &mut NewHeaders,
    delete_from_server: bool,
    notifier: &dyn Notifier,
) -> Result<()> {
    let account_id = run.account_id;
    let listed = pop.list().await?;
    let on_server: HashMap<&str, u32> = listed.iter().map(|l| (l.uid.as_str(), l.number)).collect();
    // Mail removed from the server some other way: never asked about again.
    let uncertain = in_turns(db, move |db| db::uncertain_deletions(&db::lock(db),account_id)).await?;
    let uncertain: HashMap<_,_> = uncertain.into_iter().collect();
    let gone: Vec<String> = known.iter().chain(uncertain.keys()).filter(|uid| !on_server.contains_key(uid.as_str())).cloned().collect();
    in_turns(db, move |db| db::mark_off_server(&db::lock(db), account_id, &gone)).await?;

    let (mut problems, mut refused) = (Vec::new(), false);
    for l in listed.iter().filter(|l| !known.contains(&l.uid)) {
        if uncertain.get(&l.uid) == Some(&None) {
            // Deleted here with its original: it cannot be checked, so it stays on the server.
            let uid = l.uid.clone();
            in_turns(db, move |db| db::keep_unverified(&db::lock(db), account_id, &uid)).await?;
            continue;
        }
        // A dropped connection ends the round without QUIT, so the server deletes nothing.
        let raw = match pop.fetch(l.number).await? {
            Fetched::Mail(raw) => raw,
            // Asked for again next round.
            Fetched::Refused(why) => {
                refused = true;
                problems.push(format!("The mail server would not give a message: {why}"));
                continue;
            }
            Fetched::TooLarge => {
                if uncertain.contains_key(&l.uid) {
                    problems.push("Cannot verify a large message after an interrupted deletion.".into());
                    continue;
                }
                let uid = l.uid.clone();
                in_turns(db, move |db| db::leave_on_server(&db::lock(db), account_id, &uid)).await?;
                problems.push("A message is too large to download; it stays on the server.".into());
                continue;
            }
        };
        if let Some(&Some(id)) = uncertain.get(&l.uid) {
            if still_on_server(db, account_id, l.uid.clone(), id, &raw).await? { continue; }
        }
        store_download(db, run, l.uid.clone(), raw, notifier).await?;
        notifier.changed(account_id);
    }
    if !refused {
        in_turns(db, move |db| db::mark_first_round_done(&db::lock(db), account_id)).await?;
    }

    finish_session(db,pop,account_id,delete_from_server,&on_server).await?;
    match problems.is_empty() {
        true => Ok(()),
        false => Err(Error(problems.join(" "))),
    }
}

async fn finish_session<S: AsyncRead + AsyncWrite + Unpin>(
    db: &Db, mut pop: Pop3<S>, account_id: i64, delete_from_server: bool, on_server: &HashMap<&str,u32>,
) -> Result<()> {
    let mut deleted = Vec::new();
    if delete_from_server {
        // Read first: the database is never held across a wait on the network.
        let wanted = in_turns(db, move |db| db::server_deletions(&db::lock(db), account_id)).await?;
        for uid in wanted {
            if let Some(&number) = on_server.get(uid.as_str()) {
                verify_deletions(db, account_id, std::slice::from_ref(&uid)).await?;
                // A refusal is asked again next round.
                if pop.try_delete(number).await? {
                    deleted.push(uid);
                }
            }
        }
    }
    if deleted.is_empty() { return pop.quit().await; }
    verify_deletions(db, account_id, &deleted).await?;
    let pending = deleted.clone();
    in_turns(db, move |db| db::set_quitting(&db::lock(db), account_id,&pending,true)).await?;
    match pop.quit_reply().await? {
        None => in_turns(db, move |db| db::mark_off_server(&db::lock(db),account_id,&deleted)).await,
        Some(reason) => {
            in_turns(db, move |db| db::set_quitting(&db::lock(db),account_id,&deleted,false)).await?;
            Err(Error(format!("The mail server said: {reason}")))
        }
    }
}

async fn verify_deletions(db: &Db, account: i64, deleted: &[String]) -> Result<()> {
    let wanted = in_turns(db, move |db| db::server_deletions(&db::lock(db), account)).await?;
    if deleted.iter().any(|uid| !wanted.contains(uid)) {
        return Err("The POP3 deletion request changed. Checking again.".into());
    }
    Ok(())
}

/// After a lost QUIT reply: whether the listed mail is the one asked to be deleted.
async fn still_on_server(db: &Db, account_id: i64, uid: String, id: i64, raw: &[u8]) -> Result<bool> {
    let original = in_turns(db, move |db| db::pop3_original(db,id)).await?;
    let same = original.is_some_and(|o| comparable(&o) == comparable(raw));
    in_turns(db, move |db| {
        let c = db::lock(db);
        if same { db::set_quitting(&c,account_id,&[uid],false) }
        else { db::mark_off_server(&c,account_id,&[uid]) }
    }).await?;
    Ok(same)
}

/// The mail's lines without line-ending differences and the read markers some servers add.
fn comparable(raw: &[u8]) -> Vec<&[u8]> {
    let (mut lines, mut in_head, mut skipping) = (Vec::new(), true, false);
    for line in raw.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if in_head && line.is_empty() { in_head = false; }
        if in_head && !line.starts_with(b" ") && !line.starts_with(b"\t") {
            let name = line.split(|&b| b == b':').next().unwrap_or_default().trim_ascii();
            skipping = [&b"status"[..], b"x-status", b"x-uidl"].iter().any(|n| name.eq_ignore_ascii_case(n));
        }
        if !(in_head && skipping) { lines.push(line); }
    }
    lines
}

/// Parse and store the whole message away from the session's runtime thread.
async fn store_download(db: &Db, run: &mut NewHeaders, uid: String, raw: Vec<u8>, notifier: &dyn Notifier) -> Result<()> {
    let (account_id, inbox) = (run.account_id, run.folder_id);
    let (header, raw) = tokio::task::spawn_blocking(move || (crate::parse::parse_header(&raw), raw)).await?;
    let header = run.with_focus_override(header);
    let files = notifier.file_reader();
    let (id, header) = in_turns(db, move |db| {
        let received = chrono::Utc::now().timestamp();
        let id = db::store_pop3_download(db, account_id, inbox, &uid, &raw, &header, received)?;
        if let Some(reader) = files { let _ = reader.offer(db, id, &raw); }
        Ok((id, header))
    }).await?;
    if run.note(id, header, true) {
        in_turns(db, move |db| db::set_screened(&db::lock(db), &[id])).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pop3::fake::server;
    use crate::sync::Silent;
    use std::sync::{Arc, Mutex};

    const MAIL_A: &str = "+OK\r\nFrom: Ann <ann@example.com>\r\nSubject: A\r\n\r\nfirst\r\n.\r\n";
    const MAIL_B: &str = "+OK\r\nFrom: Bob <bob@example.com>\r\nSubject: B\r\n\r\nsecond\r\n.\r\n";

    fn account() -> Db {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'me@example.com', 'Me', 'pop3');
             INSERT INTO folders (id, account_id, path, name, role) VALUES
               (1, 1, 'INBOX', 'Inbox', 'inbox'), (2, 1, 'Trash', 'Trash', 'trash'), (3, 1, 'Junk', 'Junk', 'junk');",
        )
        .unwrap();
        Arc::new(Mutex::new(conn))
    }

    async fn signed_in(script: Vec<(&'static str, &'static str)>) -> Pop3<tokio::io::DuplexStream> {
        let mut steps = vec![("", "+OK hi\r\n")];
        steps.extend(script);
        Pop3::greeted(server(steps)).await.unwrap()
    }

    fn subjects(db: &Db) -> Vec<String> {
        let conn = db::lock(db);
        let mut stmt = conn.prepare("SELECT m.subject FROM messages m JOIN message_folders mf ON mf.message_id = m.id WHERE mf.folder_id = 1 ORDER BY m.subject").unwrap();
        stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
    }

    #[tokio::test]
    async fn only_tls_is_accepted() {
        for security in [Security::Starttls, Security::None] {
            let settings = ServerSettings {
                host: "127.0.0.1".into(),
                port: 1,
                security,
                username: "ann".into(),
                trusted_certificate: None,
            };
            let e = connect(&settings, "pw").await.err().unwrap();
            assert!(e.0.contains("TLS"), "{}", e.0);
        }
    }

    #[tokio::test]
    async fn new_mail_is_downloaded_into_the_inbox_once() {
        let db = account();
        let pop = signed_in(vec![
            ("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"),
            ("RETR 1", MAIL_A),
            ("RETR 2", MAIL_B),
            ("QUIT", "+OK\r\n"),
        ])
        .await;
        sync_round(&db, pop, 1, false, &Silent).await.unwrap();
        assert_eq!(subjects(&db), vec!["A", "B"]);
        // The next round downloads nothing it already has.
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &Silent).await.unwrap();
        assert_eq!(subjects(&db), vec!["A", "B"]);
    }

    #[tokio::test]
    async fn a_failed_download_keeps_what_came_before_and_reports_the_error() {
        let db = account();
        let pop = signed_in(vec![
            ("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"),
            ("RETR 1", MAIL_A),
            ("RETR 2", "-ERR busy\r\n"),
        ])
        .await;
        assert!(sync_round(&db, pop, 1, false, &Silent).await.is_err());
        assert_eq!(subjects(&db), vec!["A"]);
    }

    fn trash(db: &Db, subject: &str) {
        db::lock(db)
            .execute("UPDATE message_folders SET folder_id = 2 WHERE message_id = (SELECT id FROM messages WHERE subject = ?1)", [subject])
            .unwrap();
    }

    async fn two_downloaded() -> Db {
        let db = account();
        let pop = signed_in(vec![
            ("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"),
            ("RETR 1", MAIL_A),
            ("RETR 2", MAIL_B),
            ("QUIT", "+OK\r\n"),
        ])
        .await;
        sync_round(&db, pop, 1, false, &Silent).await.unwrap();
        db
    }

    #[tokio::test]
    async fn with_the_option_on_mail_in_trash_is_deleted_on_the_server_once() {
        let db = two_downloaded().await;
        trash(&db, "B");
        // Numbers are per session: "b" is now number 1.
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 b\r\n2 a\r\n.\r\n"), ("DELE 1", "+OK\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, true, &Silent).await.unwrap();
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n.\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, true, &Silent).await.unwrap();
        // The message stays in Trash here, with its original.
        let id: i64 = db::lock(&db).query_row("SELECT id FROM messages WHERE subject = 'B'", [], |r| r.get(0)).unwrap();
        assert!(db::pop3_original(&db::lock(&db), id).unwrap().is_some());
    }

    #[tokio::test]
    async fn with_the_option_off_the_server_keeps_everything() {
        let db = two_downloaded().await;
        trash(&db, "B");
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &Silent).await.unwrap();
    }

    #[tokio::test]
    async fn deletions_count_only_once_the_server_ends_the_session() {
        let db = two_downloaded().await;
        trash(&db, "B");
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("DELE 2", "+OK\r\n"), ("QUIT", "-ERR could not update\r\n")]).await;
        assert!(sync_round(&db, pop, 1, true, &Silent).await.is_err());
        // Asked again next time.
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("DELE 2", "+OK\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, true, &Silent).await.unwrap();
    }

    struct Heard(Mutex<Vec<(String, String)>>);
    impl Notifier for Heard {
        fn progress(&self, _: crate::model::Progress) {}
        fn changed(&self, _: i64) {}
        fn new_mail(&self, _: i64, mail: &[(String, String)]) {
            self.0.lock().unwrap().extend_from_slice(mail);
        }
    }

    #[tokio::test]
    async fn only_mail_after_the_first_round_is_announced() {
        let db = account();
        let heard = Heard(Mutex::new(Vec::new()));
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n.\r\n"), ("RETR 1", MAIL_A), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &heard).await.unwrap();
        assert!(heard.0.lock().unwrap().is_empty());
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("RETR 2", MAIL_B), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &heard).await.unwrap();
        assert_eq!(*heard.0.lock().unwrap(), vec![("Bob".to_string(), "B".to_string())]);
    }

    const MAIL_C: &str = "+OK\r\nFrom: Cy <cy@example.com>\r\nSubject: C\r\n\r\nthird\r\n.\r\n";

    #[tokio::test]
    async fn a_refused_message_does_not_hold_back_the_rest() {
        let db = account();
        let pop = signed_in(vec![
            ("UIDL", "+OK\r\n1 a\r\n2 b\r\n3 c\r\n.\r\n"),
            ("RETR 1", MAIL_A),
            ("RETR 2", "-ERR locked\r\n"),
            ("RETR 3", MAIL_C),
            ("QUIT", "+OK\r\n"),
        ])
        .await;
        let e = sync_round(&db, pop, 1, false, &Silent).await.unwrap_err();
        assert!(e.0.contains("locked"), "{}", e.0);
        assert_eq!(subjects(&db), vec!["A", "C"]);
        // Asked for again next time.
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n3 c\r\n.\r\n"), ("RETR 2", MAIL_B), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &Silent).await.unwrap();
        assert_eq!(subjects(&db), vec!["A", "B", "C"]);
    }

    #[tokio::test]
    async fn a_message_too_large_is_left_on_the_server_and_said_once() {
        let db = account();
        let big = Box::leak(format!("+OK\r\n{}\r\n.\r\n", "x".repeat(200)).into_boxed_str());
        let mut pop = signed_in(vec![("UIDL", "+OK\r\n1 big\r\n2 a\r\n.\r\n"), ("RETR 1", big), ("RETR 2", MAIL_A), ("QUIT", "+OK\r\n")]).await;
        pop.largest = 150;
        let e = sync_round(&db, pop, 1, true, &Silent).await.unwrap_err();
        assert!(e.0.contains("too large"), "{}", e.0);
        assert_eq!(subjects(&db), vec!["A"]);
        // Neither downloaded again nor deleted there.
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 big\r\n2 a\r\n.\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, true, &Silent).await.unwrap();
    }

    #[tokio::test]
    async fn mail_stored_before_a_dropped_connection_is_still_announced() {
        let db = account();
        let heard = Heard(Mutex::new(Vec::new()));
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n.\r\n"), ("RETR 1", MAIL_A), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &heard).await.unwrap();
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n3 c\r\n.\r\n"), ("RETR 2", MAIL_B)]).await;
        assert!(sync_round(&db, pop, 1, false, &heard).await.is_err());
        assert_eq!(*heard.0.lock().unwrap(), vec![("Bob".to_string(), "B".to_string())]);
    }

    #[tokio::test]
    async fn the_first_mail_into_an_empty_mailbox_is_announced() {
        let db = account();
        let heard = Heard(Mutex::new(Vec::new()));
        let pop = signed_in(vec![("UIDL", "+OK\r\n.\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &heard).await.unwrap();
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n.\r\n"), ("RETR 1", MAIL_A), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &heard).await.unwrap();
        assert_eq!(*heard.0.lock().unwrap(), vec![("Ann".to_string(), "A".to_string())]);
    }

    #[tokio::test]
    async fn a_first_round_cut_short_does_not_announce_the_old_mail_after_it() {
        let db = account();
        let heard = Heard(Mutex::new(Vec::new()));
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("RETR 1", MAIL_A)]).await;
        assert!(sync_round(&db, pop, 1, false, &heard).await.is_err());
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("RETR 2", MAIL_B), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, false, &heard).await.unwrap();
        assert!(heard.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_refused_deletion_is_asked_again_without_failing_the_round() {
        let db = two_downloaded().await;
        trash(&db, "B");
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("DELE 2", "-ERR in use\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, true, &Silent).await.unwrap();
        let pop = signed_in(vec![("UIDL", "+OK\r\n1 a\r\n2 b\r\n.\r\n"), ("DELE 2", "+OK\r\n"), ("QUIT", "+OK\r\n")]).await;
        sync_round(&db, pop, 1, true, &Silent).await.unwrap();
    }

    #[tokio::test]
    async fn responsiveness_pop3_round_keeps_database_work_in_the_background() {
        let db = account();
        let pop = signed_in(vec![
            ("UIDL", "+OK\r\n1 a\r\n.\r\n"),
            ("RETR 1", MAIL_A),
            ("QUIT", "+OK\r\n"),
        ]).await;
        let verify = crate::state::AppState::check_background_sql(&db);
        sync_round(&db, pop, 1, true, &Silent).await.unwrap();
        verify();
    }

    #[tokio::test]
    async fn safeguard_lost_quit_ack_checks_reused_uid_before_deleting() {
        let db = two_downloaded().await;
        trash(&db, "B");
        let list = "+OK\r\n1 a\r\n2 b\r\n.\r\n";
        let lost = signed_in(vec![("UIDL",list),("DELE 2","+OK\r\n"),("QUIT","")]).await;
        assert!(sync_round(&db,lost,1,true,&Silent).await.is_err());
        let again = signed_in(vec![("UIDL",list),("RETR 2",MAIL_C),("QUIT","+OK\r\n")]).await;
        sync_round(&db,again,1,true,&Silent).await.unwrap();
        assert_eq!(subjects(&db),["A","C"]);
    }

    #[tokio::test]
    async fn receive_deleted_mail_is_not_brought_back_after_a_lost_quit_ack() {
        let db = two_downloaded().await;
        db::lock(&db).execute_batch("UPDATE accounts SET settings = '{\"deleteFromServer\":true}';
            DELETE FROM messages WHERE subject = 'B';").unwrap();
        let list = "+OK\r\n1 a\r\n2 b\r\n.\r\n";
        let lost = signed_in(vec![("UIDL",list),("DELE 2","+OK\r\n"),("QUIT","")]).await;
        assert!(sync_round(&db,lost,1,true,&Silent).await.is_err());
        assert_eq!(db::uncertain_deletions(&db::lock(&db),1).unwrap(),[("b".to_string(),None)]);
        // Still listed: it cannot be checked, so it is neither downloaded nor deleted again.
        for _ in 0..2 {
            let again = signed_in(vec![("UIDL",list),("QUIT","+OK\r\n")]).await;
            sync_round(&db,again,1,true,&Silent).await.unwrap();
        }
        assert_eq!(subjects(&db),["A"]);
    }

    #[tokio::test]
    async fn receive_read_marker_added_by_the_server_still_matches_after_a_lost_quit_ack() {
        const MAIL_B_READ: &str = "+OK\r\nFrom: Bob <bob@example.com>\r\nSubject: B\r\nStatus: RO\r\nX-UIDL: b\r\n\r\nsecond\r\n.\r\n";
        let db = two_downloaded().await;
        trash(&db, "B");
        let list = "+OK\r\n1 a\r\n2 b\r\n.\r\n";
        let lost = signed_in(vec![("UIDL",list),("DELE 2","+OK\r\n"),("QUIT","")]).await;
        assert!(sync_round(&db,lost,1,true,&Silent).await.is_err());
        // The same mail, marked read by the server: not a new message, and still to be deleted.
        let again = signed_in(vec![("UIDL",list),("RETR 2",MAIL_B_READ),("DELE 2","+OK\r\n"),("QUIT","+OK\r\n")]).await;
        sync_round(&db,again,1,true,&Silent).await.unwrap();
        assert_eq!(subjects(&db),["A"]);
    }
}
