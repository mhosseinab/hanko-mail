//! Keeping the local database in step with an IMAP account.
//!
//! Two passes (PLAN.md 4.1): headers and flags for every message, newest first,
//! with no age limit; then bodies in the background.

use std::collections::HashMap;

use crate::arrivals::{inbox_filters, NewHeaders};
use crate::db::{self, Db, NewMessage};
use crate::error::{Error, Result};
use crate::imap::{self, Session};
use crate::model::{FilesProgress, Progress};
use crate::parse;
use crate::sessions::AccountOwner;

/// How the sync engine reports to the outside (the UI in the app, nothing in tests).
pub trait Notifier: Send + Sync {
    fn progress(&self, progress: Progress);
    /// New unread mail arrived in the inbox after the first sync: (sender, subject) each.
    fn new_mail(&self, _account_id: i64, _mail: &[(String, String)]) {}
    /// The same, with the message a click on the notice opens (the first that arrived).
    fn new_mail_opening(&self, account_id: i64, mail: &[(String, String)], _open: i64) {
        self.new_mail(account_id, mail)
    }
    /// Receives attachments on the same worker that stores downloaded messages.
    fn file_reader(&self) -> Option<std::sync::Arc<crate::extract::reader::Reader>> { None }
    /// How far downloading older mail for its files has come.
    fn files(&self, _progress: FilesProgress) {}
    /// Folders or messages of this account changed; lists should be re-read.
    fn changed(&self, account_id: i64);
}

pub struct Silent;
impl Notifier for Silent {
    fn progress(&self, _: Progress) {}
    fn changed(&self, _: i64) {}
}

const HEADER_QUERY: &str = "(UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER])";
const HEADER_CHUNK: usize = 200;
const BODY_CHUNK: usize = 20;
/// Bodies downloaded right after the inbox's headers, ahead of everything else.
const NEWEST_FIRST: u32 = 60;

fn report(
    notifier: &dyn Notifier,
    account_id: i64,
    phase: &str,
    done: u32,
    total: u32,
    message: &str,
) {
    notifier.progress(Progress {
        account_id,
        sign_in_generation: None,
        phase: phase.into(),
        done,
        total,
        message: message.into(),
    });
}

/// Runs work that takes the database many times on a thread made for waiting.
pub(crate) async fn in_turns<T: Send + 'static>(db: &Db, work: impl FnOnce(&Db) -> Result<T> + Send + 'static) -> Result<T> {
    let db = db.clone();
    let active = crate::sync_loop::ACTIVE_SYNC.try_with(Clone::clone).ok();
    tokio::task::spawn_blocking(move || { let _active = active; work(&db) }).await?
}

/// Pass 1: folders, then every folder's headers and flags.
pub async fn sync_headers(
    db: &Db,
    session: &mut Session,
    account_id: i64,
    notifier: &dyn Notifier,
) -> Result<()> {
    report(notifier, account_id, "folders", 0, 0, "");
    let remote = imap::list_folders(session).await?;
    let folders = in_turns(db, move |db| {
        let remote = remote.iter().map(|f| (f.path.as_str(), f.name.as_str(), f.role));
        let (folders, kept) = db::save_folders(&db::lock(db), account_id, remote)?;
        db::keep_only_folders(db, account_id, &kept)?;
        Ok(folders)
    }).await?;
    notifier.changed(account_id);
    // Gmail's labels are the account's categories.
    let gmail = session.capabilities().await?.has_str("X-GM-EXT-1");

    // Inbox first, so the most useful mail appears first.
    let mut ordered = folders;
    ordered.sort_by_key(|f| !f.1.eq_ignore_ascii_case("INBOX"));
    for (folder_id, path, name) in ordered {
        sync_folder(db, session, (account_id, gmail), folder_id, &path, &name, notifier).await?;
        if path.eq_ignore_ascii_case("INBOX") {
            // The newest mail is what gets opened first: download its text now,
            // before the other folders, so it opens without a wait.
            sync_bodies(db, session, account_id, NEWEST_FIRST, 0, notifier).await?;
        }
    }
    Ok(())
}

/// A changed UIDVALIDITY means the server renumbered everything: start over.
/// The new number is stored last, so that a start cut short is made again.
fn check_uid_validity(db: &Db, folder_id: i64, uid_validity: Option<u32>) -> Result<bool> {
    let known = db::folder_uid_validity(&db::lock(db), folder_id)?;
    if known.is_some() && uid_validity.is_none() {
        return Err("The mail server did not confirm the folder identity.".into());
    }
    if known.is_some() && known != uid_validity {
        db::delete_folder_messages(db, folder_id)?;
    }
    db::set_folder_uid_validity(&db::lock(db), folder_id, uid_validity)?;
    Ok(known.is_some() && known == uid_validity)
}

/// Whether the folder's first import completed under this UIDVALIDITY, even if it is empty now.
fn first_import_done(db: &Db, folder_id: i64, uid_validity: Option<u32>) -> Result<bool> {
    check_uid_validity(db, folder_id, uid_validity)?;
    db::folder_imported(&db::lock(db), folder_id)
}

/// Flags of messages we already have (read elsewhere, flagged elsewhere).
async fn sync_known_flags(
    db: &Db,
    session: &mut Session,
    (account_id, gmail): (i64, bool),
    folder_id: i64,
    local: &std::collections::HashSet<u32>,
    notifier: &dyn Notifier,
) -> Result<()> {
    let query = if gmail {
        "(UID FLAGS X-GM-LABELS)"
    } else {
        "(UID FLAGS)"
    };
    let fetches = imap::fetch(session, "1:*", query).await?;
    let known = fetches.iter().filter_map(|f| {
        let uid = f.uid.filter(|uid| local.contains(uid))?;
        let (unread, flagged) = imap::flags_of(f);
        let labels = f.gmail_labels().filter(|_| gmail);
        Some(db::ServerFlags { uid, unread, flagged, categories: labels.map(|l| crate::labels::user_labels(l)) })
    });
    let flags: Vec<db::ServerFlags> = known.collect();
    if in_turns(db, move |db| db::store_server_flags(db, folder_id, &flags)).await? {
        notifier.changed(account_id);
    }
    Ok(())
}

/// Stores one chunk of fetched headers in a single transaction.
fn store_header_chunk(
    db: &Db,
    fetches: &[async_imap::types::Fetch],
    run: &mut NewHeaders,
) -> Result<()> {
    let account_id = run.account_id;
    let folder_id = run.folder_id;
    let mut conn = db::lock(db);
    let tx = conn.transaction()?;
    for f in fetches {
        let Some(uid) = f.uid else { continue };
        let Some(bytes) = f.header().or_else(|| f.body()) else { continue };
        let header = parse::parse_header(bytes);
        let (unread, flagged) = imap::flags_of(f);
        let header = run.with_focus_override(header);
        let id = db::insert_message(
            &tx,
            &NewMessage {
                account_id,
                folder_id,
                uid: Some(uid),
                header: &header,
                fallback_date: f.internal_date().map(|d| d.timestamp()).unwrap_or(0),
                size: f.size.unwrap_or(0),
                unread,
                flagged,
            },
        )?;
        run.note_stored(&tx, id, header, unread)?;
    }
    tx.commit()?;
    Ok(())
}

fn new_uids_newest_first(
    remote: &std::collections::HashSet<u32>,
    local: &std::collections::HashSet<u32>,
    leaving: &std::collections::HashSet<u32>,
) -> Vec<u32> {
    let mut new: Vec<u32> = remote
        .difference(local)
        .filter(|uid| !leaving.contains(uid))
        .copied()
        .collect();
    new.sort_unstable_by(|a, b| b.cmp(a));
    new
}

/// Messages deleted on the server are deleted here too.
async fn forget_gone(
    db: &Db,
    account_id: i64,
    folder_id: i64,
    gone: Vec<u32>,
    notifier: &dyn Notifier,
) -> Result<()> {
    if !gone.is_empty() {
        in_turns(db, move |db| db::delete_uids(db, folder_id, &gone)).await?;
        notifier.changed(account_id);
    }
    Ok(())
}

async fn sync_folder(
    db: &Db,
    session: &mut Session,
    (account_id, gmail): (i64, bool),
    folder_id: i64,
    path: &str,
    name: &str,
    notifier: &dyn Notifier,
) -> Result<()> {
    let mailbox = session.select(path).await?;
    // A disconnected SELECT can look like zero EXISTS. Even an empty snapshot
    // needs a successful SEARCH before replacing anything stored locally.
    let remote = imap::search_all(session, mailbox.exists).await?;
    let is_inbox = path.eq_ignore_ascii_case("INBOX");
    let (filters, imported) = in_turns(db, move |db| {
        Ok((inbox_filters(db, is_inbox)?, first_import_done(db, folder_id, mailbox.uid_validity)?))
    }).await?;

    // Messages queued to leave this folder are no longer shown here; do not bring them back.
    let path = path.to_owned();
    let (local, leaving) = in_turns(db, move |db| {
        let conn = db::lock(db);
        Ok((db::local_uids(&conn, folder_id)?, db::pending_move_uids(&conn, account_id, &path)?))
    }).await?;

    let gone: Vec<u32> = local.difference(&remote).copied().collect();
    let some_stay = local.len() > gone.len();
    forget_gone(db, account_id, folder_id, gone, notifier).await?;

    if some_stay {
        sync_known_flags(db, session, (account_id, gmail), folder_id, &local, notifier).await?;
    }

    // New headers, newest first, in chunks so the list fills while syncing.
    let new = new_uids_newest_first(&remote, &local, &leaving);
    let total = new.len() as u32;
    let mut done = 0;
    let mut run = NewHeaders::new((account_id, folder_id), is_inbox, imported, &filters);
    for chunk in new.chunks(HEADER_CHUNK) {
        let fetches = imap::fetch(session, &imap::uid_set(chunk), HEADER_QUERY).await?;
        if chunk.iter().any(|uid| !fetches.iter().any(|f| f.uid == Some(*uid) && (f.header().is_some() || f.body().is_some()))) {
            return Err("Some message headers were missing. Sync will retry.".into());
        }
        run = in_turns(db, move |db| {
            store_header_chunk(db, &fetches, &mut run)?;
            Ok(run)
        }).await?;
        done += chunk.len() as u32;
        report(notifier, account_id, "headers", done, total, name);
        notifier.changed(account_id);
    }
    in_turns(db, move |db| {
        db::drop_stale_placeholders(&db::lock(db), account_id, folder_id)?;
        db::set_folder_imported(&db::lock(db), folder_id)
    }).await?;
    run.finish(db, filters.rules, notifier).await
}

mod moves;

// No SELECT between the generation check and the last UID operation.
async fn replay_uid(db: &Db, session: &mut Session, op: &db::Op, uid: u32) -> Result<()> {
    let path = op.payload["srcPath"].as_str().unwrap_or_default();
    let expected = op.payload["uidValidity"].as_u64();
    let selected = session.select(path).await?;
    // Old, unbound operations cannot safely be replayed. Folder sync reconciles them.
    if expected.is_none() || selected.uid_validity.map(u64::from) != expected { return Ok(()); }
    match op.kind.as_str() {
        "move" => moves::replay(db, session, op, uid).await,
        "expunge" => remove_selected(session, uid).await,
        _ => {
            let flag = op.payload["flag"].as_str().unwrap_or_default();
            let sign = if op.payload["on"].as_bool() == Some(true) { "+" } else { "-" };
            session.run_command_and_check_ok(format!("UID STORE {uid} {sign}FLAGS.SILENT ({flag})")).await?;
            Ok(())
        }
    }
}

pub(crate) async fn remove_selected(session: &mut Session, uid: u32) -> Result<()> {
    session.run_command_and_check_ok(format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)")).await?;
    session.run_command_and_check_ok(format!("UID EXPUNGE {uid}")).await?;
    Ok(())
}

pub async fn remove_on_server(session: &mut Session, folder: &str, uid: u32) -> Result<()> {
    session.select(folder).await?;
    remove_selected(session, uid).await
}

pub async fn run_ops(db: &Db, session: &mut Session, account_id: i64) -> Result<u32> {
    let ops = in_turns(db, move |db| db::due_ops(&db::lock(db), account_id, crate::now())).await?;
    let mut ran = 0;
    for op in ops {
        let text = |key: &str| op.payload[key].as_str().unwrap_or_default().to_string();
        let uid = op.payload["uid"].as_u64().unwrap_or(0) as u32;
        let result = match op.kind.as_str() {
            "move" | "expunge" | "flag" => replay_uid(db, session, &op, uid).await,
            db::GMAIL_LABELS => {
                let id = op.payload["id"].as_i64().unwrap_or(0);
                crate::labels::push(db, session, &text("srcPath"), uid, id).await
            }
            // Sent over Microsoft Graph, not this connection (graph.rs).
            kind if crate::graph::over_graph(kind) => continue,
            // Older folder-wide requests have no safe snapshot of the intended UIDs.
            "mark-read" => Ok(()),
            "draft-upload" => {
                crate::drafts::upload(db, session, op.payload["draftId"].as_i64().unwrap_or(0))
                    .await
            }
            "draft-delete" => {
                crate::drafts::remove_copies(
                    session,
                    &text("dstPath"),
                    &text("messageIdHeader"),
                    None,
                )
                .await
            }
            _ => Ok(()),
        };
        ran += in_turns(db, move |db| {
            let conn = db::lock(db);
            match result {
                Ok(()) => {
                    db::remove_op(&conn, op.id)?;
                    if op.kind == "move" {
                        db::forget_in_all_mail(&conn, op.payload["messageId"].as_i64().unwrap_or(0))?;
                    }
                    return Ok(1);
                }
                // A repeatedly failing operation must not hold up the rest.
                Err(_) if op.attempts >= 5 => { db::remove_op(&conn, op.id)?; }
                Err(e) => db::fail_op(&conn, op.id, &e.0)?,
            }
            Ok(0)
        }).await?;
    }
    Ok(ran)
}

/// Download and store the bodies of the given (message id, uid) pairs in one folder.
pub async fn fetch_bodies(db: &Db, session: &mut Session, folder_path: &str, items: &[(i64, u32)], notifier: &dyn Notifier) -> Result<()> {
    let selected = session.select(folder_path).await?;
    fetch_selected(db, session, (folder_path, selected.uid_validity), items, notifier, None).await
}

/// Removal waits for background sync. Interactive downloads must check their owner at each write.
pub(crate) async fn fetch_selected(db: &Db, session: &mut Session, selected: (&str, Option<u32>), items: &[(i64, u32)], notifier: &dyn Notifier, owner: Option<&AccountOwner>) -> Result<()> {
    let uids: Vec<u32> = items.iter().map(|i| i.1).collect();
    let fetches = imap::fetch(session, &imap::uid_set(&uids), "(UID BODY.PEEK[])").await?;
    let wanted = items.to_vec();
    let (path,validity) = (selected.0.to_owned(),selected.1);
    let owner = owner.cloned();
    let reader = notifier.file_reader();
    in_turns(db, move |db| {
        let raw: HashMap<_, _> = fetches.iter().filter_map(|f| Some((f.uid?, f.body()?))).collect();
        let incomplete = wanted.iter().any(|(_, uid)| !raw.contains_key(uid));
        for (id, uid) in wanted {
            let Some(bytes) = raw.get(&uid).copied() else { continue };
            let body = parse::parse_body(bytes);
            {
                // A foreground request may have beaten this batch to the same
                // message. Replacing it would discard already indexed files.
                let mut conn = db::lock(db);
                if let Some(owner) = &owner { owner.check_message(&conn, id)?; }
                let Some(loc) = db::location(&conn,id)? else { continue };
                if loc.uid != uid || loc.folder_path != path || loc.validity != validity {
                    return Err("The mailbox changed during download. Refresh and retry.".into());
                }
                if db::has_body(&conn, id)? { continue }
                db::save_body(&mut conn, id, &body)?;
            }
            if let Some(reader) = &reader {
                // A failed handoff leaves the files pending and keeps the mail.
                let _ = reader.offer_for(db, id, bytes, owner.as_ref());
            }
        }
        if incomplete { return Err("Some message bodies were missing. Sync will retry.".into()); }
        Ok(())
    }).await
}

/// Make sure one message's body is stored, fetching it if needed.
pub async fn ensure_body(db: &Db, session: &mut Session, message_id: i64) -> Result<()> {
    ensure_body_and_tell(db, session, message_id, &Silent).await
}

pub async fn ensure_body_and_tell(db: &Db, session: &mut Session, message_id: i64, notifier: &dyn Notifier) -> Result<()> {
    ensure_body_for(db, session, message_id, notifier, None).await
}

pub(crate) async fn ensure_body_for(db: &Db, session: &mut Session, message_id: i64, notifier: &dyn Notifier, owner: Option<&AccountOwner>) -> Result<()> {
    let location = in_turns(db, move |db| {
        let conn = db::lock(db);
        if db::has_body(&conn, message_id)? { return Ok(None) }
        db::location(&conn, message_id)?.map(Some).ok_or(Error("This message is no longer on the server.".into()))
    }).await?;
    let Some(location) = location else { return Ok(()) };
    if let Some(owner) = owner { owner.check_account(location.account_id)?; }
    let selected = session.select(&location.folder_path).await?;
    if selected.uid_validity != location.validity { return Err("The mailbox changed. Sync again.".into()); }
    let folder = (location.folder_path.as_str(), selected.uid_validity);
    fetch_selected(db, session, folder, &[(message_id, location.uid)], notifier, owner).await
}

/// Pass 2: download up to `limit` missing bodies, newest first.
/// Returns how many are still missing afterwards.
/// `not_older_than` (Unix seconds) limits how far back message text is kept; 0 = everything.
pub async fn sync_bodies(
    db: &Db,
    session: &mut Session,
    account_id: i64,
    limit: u32,
    not_older_than: i64,
    notifier: &dyn Notifier,
) -> Result<u32> {
    let missing = in_turns(db, move |db| db::missing_bodies(db, account_id, limit, not_older_than)).await?;
    if missing.is_empty() {
        return Ok(0);
    }
    let (mut have, all) = in_turns(db, move |db| db::body_counts(db, account_id)).await?;
    // Visit folders in order of their newest missing message. Select each once
    // and cap the fetch size even when a whole round belongs to one folder.
    let mut by_folder: HashMap<&str, Vec<(i64, u32)>> = HashMap::new();
    for (id, path, uid) in &missing {
        by_folder.entry(path).or_default().push((*id, *uid));
    }
    let mut unreported = 0;
    for (_, path, _) in &missing {
        let Some(items) = by_folder.remove(path.as_str()) else { continue };
        let selected = session.select(path).await?;
        for chunk in items.chunks(BODY_CHUNK) {
            fetch_selected(db, session, (path,selected.uid_validity), chunk, notifier, None).await?;
            unreported += chunk.len();
            if unreported < BODY_CHUNK && !by_folder.is_empty() { continue }
            have += unreported as u32;
            unreported = 0;
            report(notifier, account_id, "bodies", have, all, "");
            notifier.changed(account_id);
        }
    }
    Ok(in_turns(db, move |db| db::missing_bodies(db, account_id, 1, not_older_than)).await?.len() as u32)
}

/// Tell the server about a flag change made here.
pub async fn store_flag(
    session: &mut Session,
    folder_path: &str,
    uid: u32,
    flag: &str,
    on: bool,
) -> Result<()> {
    use futures::TryStreamExt;
    session.select(folder_path).await?;
    let command = format!("{}FLAGS.SILENT ({flag})", if on { "+" } else { "-" });
    let _: Vec<_> = session
        .uid_store(uid.to_string(), command)
        .await?
        .try_collect()
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn new_mail_comes_newest_first_without_what_is_known_or_leaving() {
        let set = |uids: &[u32]| uids.iter().copied().collect::<HashSet<u32>>();
        let new = new_uids_newest_first(&set(&[1, 2, 3, 4, 5]), &set(&[1, 2]), &set(&[4]));
        assert_eq!(new, [5, 3]);
    }

    #[test]
    fn a_folder_synced_before_under_the_same_uid_validity_has_had_its_first_import_even_when_empty() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox');",
        )
        .unwrap();
        let db: Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        assert!(!check_uid_validity(&db, 10, Some(7)).unwrap(), "the first sync imports");
        assert!(check_uid_validity(&db, 10, Some(7)).unwrap());
        assert!(!check_uid_validity(&db, 10, Some(8)).unwrap(), "a new UIDVALIDITY imports again");
    }

    /// A first import cut short (the app closed, the network dropped) is a first import again at
    /// the next start: the rest of the old mail is not taken for new mail.
    #[test]
    fn a_first_import_counts_as_done_only_once_it_completed() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox');",
        )
        .unwrap();
        let db: Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        assert!(!first_import_done(&db, 10, Some(7)).unwrap());
        assert!(!first_import_done(&db, 10, Some(7)).unwrap(), "cut short, it is still the first import");
        db::set_folder_imported(&db::lock(&db), 10).unwrap();
        assert!(first_import_done(&db, 10, Some(7)).unwrap(), "done, even when the folder is empty later");
        assert!(!first_import_done(&db, 10, Some(8)).unwrap(), "a new UIDVALIDITY imports again");
        assert!(!first_import_done(&db, 10, Some(8)).unwrap(), "and that import too must complete");
    }
}

#[cfg(test)]
mod body_request_tests {
    use super::*;
    use crate::server_search::tests::{mailbox, server};

    #[tokio::test]
    async fn one_body_per_message_and_one_select_per_folder_for_interleaved_mail() {
        let state = mailbox(81).await;
        // The first message is in both folders. The others alternate between folders.
        state.conn().execute("UPDATE message_folders SET folder_id = 11 WHERE message_id % 2 = 0", []).unwrap();
        let (mut session, heard) = server(1..=81).await;
        assert_eq!(sync_bodies(&state.db, &mut session, 1, 100, 0, &Silent).await.unwrap(), 0);
        let commands = heard.lock().unwrap();
        let mut selected = Vec::new();
        let mut batches = 0;
        let mut count = 0;
        for cmd in &*commands {
            if let Some(folder) = cmd.strip_prefix("SELECT ") {
                selected.push(folder.trim_matches('"'));
            }
            if let Some(fetch) = cmd.strip_prefix("UID FETCH ") {
                let (uids, query) = fetch.split_once(' ').unwrap();
                assert_eq!(query, "(UID BODY.PEEK[])");
                let chunk = uids.split(',').map(|s| s.parse::<u32>().unwrap()).collect::<Vec<_>>();
                assert!(chunk.len() <= BODY_CHUNK);
                for uid in &chunk {
                    if *uid != 1 {
                        assert_eq!(*selected.last().unwrap(), if uid % 2 == 0 { "Work" } else { "INBOX" });
                    }
                }
                batches += 1;
                count += chunk.len();
            }
        }
        assert_eq!((selected.len(), batches, count), (2, 5, 81));
        assert_eq!(db::body_counts(&state.conn(), 1).unwrap(), (81, 81));
    }

    #[tokio::test]
    async fn saving_a_download_does_not_run_on_the_async_worker() {
        use std::sync::{Arc, Mutex};
        use std::thread::current;

        let state = mailbox(1).await;
        let (mut session, _) = server(1..=1).await;
        let threads = Arc::new(Mutex::new(Vec::new()));
        let written = threads.clone();
        state.conn().commit_hook(Some(move || {
            written.lock().unwrap().push(current().id());
            false
        }));
        ensure_body(&state.db, &mut session, 1).await.unwrap();
        let writes = threads.lock().unwrap();
        assert!(!writes.is_empty());
        assert!(!writes.contains(&current().id()));
    }

    #[tokio::test]
    async fn a_late_download_cannot_erase_an_already_saved_body_and_its_attachments() {
        let state = mailbox(1).await;
        let (mut session, _) = server(1..=1).await;
        let first = parse::parse_body(b"Subject: Files\r\nContent-Type: multipart/mixed; boundary=a\r\n\r\n--a\r\nContent-Type: text/plain\r\nContent-Disposition: attachment; filename=notes.txt\r\n\r\nhello\r\n--a--\r\n");
        db::save_body(&mut state.conn(), 1, &first).unwrap();
        assert_eq!(db::waiting_files(&state.conn(), 1).unwrap().len(), 1);
        fetch_bodies(&state.db, &mut session, "INBOX", &[(1, 1)], &Silent).await.unwrap();
        assert_eq!(db::waiting_files(&state.conn(), 1).unwrap().len(), 1);
    }

    #[tokio::test]
    async fn attachment_is_offered_after_the_body_is_stored() {
        use crate::extract::reader::Reader;
        use std::sync::Arc;
        use tokio::io::AsyncWriteExt;

        struct Files(Arc<Reader>);
        impl Notifier for Files {
            fn file_reader(&self) -> Option<Arc<Reader>> { Some(self.0.clone()) }
            fn progress(&self, _: Progress) {}
            fn changed(&self, _: i64) {}
        }

        let state = mailbox(1).await;
        let (ours, mut theirs) = tokio::io::duplex(4096);
        let file = "Subject: Files\r\nContent-Type: multipart/mixed; boundary=a\r\n\r\n--a\r\nContent-Type: text/plain\r\nContent-Disposition: attachment; filename=notes.txt\r\n\r\nhello\r\n--a--\r\n";
        let reply = format!("* OK ready\r\nA0001 OK login\r\nA0002 OK selected\r\n* 1 FETCH (UID 1 BODY[] {{{}}}\r\n{file})\r\nA0003 OK done\r\n", file.len());
        theirs.write_all(reply.as_bytes()).await.unwrap();
        let mut client = async_imap::Client::new(Box::new(ours) as Box<dyn imap::IoStream>);
        client.read_response().await.unwrap();
        let mut session = client.login("katy", "pass").await.map_err(|(error, _)| error).unwrap();
        ensure_body_and_tell(&state.db, &mut session, 1, &Files(state.files.clone())).await.unwrap();
        assert_eq!(state.files.held(), [1]);
    }

    #[tokio::test]
    async fn storing_new_headers_does_not_run_on_the_async_worker() {
        use std::sync::{Arc, Mutex};
        use std::thread::current;

        let state = mailbox(1).await;
        let (mut session, _) = server(2..=3).await;
        let threads = Arc::new(Mutex::new(Vec::new()));
        let written = threads.clone();
        state.conn().update_hook(Some(move |_, _: &str, table: &str, _| {
            if table == "messages" {
                written.lock().unwrap().push(current().id());
            }
        }));
        sync_folder(&state.db, &mut session, (1, false), 10, "INBOX", "Inbox", &Silent).await.unwrap();
        let writes = threads.lock().unwrap();
        assert!(!writes.is_empty());
        assert!(!writes.contains(&current().id()));
    }

    #[tokio::test]
    async fn small_downloads_across_folders_share_a_list_refresh() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        #[derive(Default)]
        struct Refreshes(AtomicUsize);
        impl Notifier for Refreshes {
            fn progress(&self, _: Progress) {}
            fn changed(&self, _: i64) { self.0.fetch_add(1, Ordering::Relaxed); }
        }
        let state = mailbox(2).await;
        state.conn().execute("DELETE FROM message_folders WHERE message_id=1 AND folder_id=10", []).unwrap();
        let (mut session, _) = server(1..=2).await;
        let refreshes = Refreshes::default();
        sync_bodies(&state.db, &mut session, 1, 100, 0, &refreshes).await.unwrap();
        assert_eq!(refreshes.0.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn responsiveness_folder_finishes_its_database_work_in_the_background() {
        let state = mailbox(1).await;
        let (mut session, _) = server(2..=3).await;
        let verify = crate::state::AppState::check_background_sql(&state.db);
        sync_folder(&state.db, &mut session, (1, false), 10, "INBOX", "Inbox", &Silent).await.unwrap();
        verify();
    }
}

#[cfg(test)]
mod reliability;
