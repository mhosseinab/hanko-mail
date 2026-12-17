//! Keeping the local database in step with an IMAP account.
//!
//! Two passes (PLAN.md 4.1): headers and flags for every message, newest first,
//! with no age limit; then bodies in the background.

use std::collections::HashMap;

use crate::arrivals::{finish_new_headers, inbox_filters, NewHeaders};
use crate::db::{self, Db, NewMessage};
use crate::error::{Error, Result};
use crate::imap::{self, Session};
use crate::model::{FilesProgress, Progress};
use crate::parse;

/// How the sync engine reports to the outside (the UI in the app, nothing in tests).
pub trait Notifier: Send + Sync {
    fn progress(&self, progress: Progress);
    /// New unread mail arrived in the inbox after the first sync: (sender, subject) each.
    fn new_mail(&self, _account_id: i64, _mail: &[(String, String)]) {}
    /// The same, with the message a click on the notice opens (the first that arrived).
    fn new_mail_opening(&self, account_id: i64, mail: &[(String, String)], _open: i64) {
        self.new_mail(account_id, mail)
    }
    /// A message came in whole, and its body is stored.
    fn downloaded(&self, _message_id: i64, _raw: &[u8]) {}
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
        phase: phase.into(),
        done,
        total,
        message: message.into(),
    });
}

/// Runs work that takes the database many times on a thread made for waiting.
async fn in_turns<T: Send + 'static>(db: &Db, work: impl FnOnce(&Db) -> Result<T> + Send + 'static) -> Result<T> {
    let db = db.clone();
    tokio::task::spawn_blocking(move || work(&db)).await?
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
    let remote = remote.iter().map(|f| (f.path.as_str(), f.name.as_str(), f.role));
    let (folders, kept) = db::save_folders(&db::lock(db), account_id, remote)?;
    in_turns(db, move |db| db::keep_only_folders(db, account_id, &kept)).await?;
    notifier.changed(account_id);
    // Gmail's labels are the account's categories.
    let gmail = session.capabilities().await?.has_str("X-GM-EXT-1");

    // Inbox first, so the most useful mail appears first.
    let mut ordered = folders;
    ordered.sort_by_key(|f| !f.1.eq_ignore_ascii_case("INBOX"));
    for (folder_id, path, name) in ordered {
        sync_folder(
            db,
            session,
            (account_id, gmail),
            folder_id,
            &path,
            &name,
            notifier,
        )
        .await?;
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
        let header = parse::parse_header(f.header().unwrap_or_default());
        // A message moved here by the user is already shown; just record its new UID.
        if let Some(id) = &header.message_id {
            if db::adopt_placeholder(&tx, folder_id, id, uid)? {
                continue;
            }
        }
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
    let is_inbox = path.eq_ignore_ascii_case("INBOX");
    let filters = inbox_filters(db, is_inbox)?;

    let imported = in_turns(db, move |db| first_import_done(db, folder_id, mailbox.uid_validity)).await?;

    let remote = if mailbox.exists == 0 {
        Default::default()
    } else {
        session.uid_search("ALL").await?
    };
    let local = db::local_uids(&db::lock(db), folder_id)?;

    // Messages queued to leave this folder are no longer shown here; do not bring them back.
    let leaving = db::pending_move_uids(&db::lock(db), account_id, path)?;

    let gone: Vec<u32> = local.difference(&remote).copied().collect();
    let some_stay = local.len() > gone.len();
    forget_gone(db, account_id, folder_id, gone, notifier).await?;

    if some_stay {
        sync_known_flags(
            db,
            session,
            (account_id, gmail),
            folder_id,
            &local,
            notifier,
        )
        .await?;
    }

    // New headers, newest first, in chunks so the list fills while syncing.
    let new = new_uids_newest_first(&remote, &local, &leaving);
    let total = new.len() as u32;
    let mut done = 0;
    let mut run = NewHeaders::new((account_id, folder_id), is_inbox, imported, &filters);
    for chunk in new.chunks(HEADER_CHUNK) {
        let fetches = imap::fetch(session, &imap::uid_set(chunk), HEADER_QUERY).await?;
        store_header_chunk(db, &fetches, &mut run)?;
        done += chunk.len() as u32;
        report(notifier, account_id, "headers", done, total, name);
        notifier.changed(account_id);
    }
    db::drop_stale_placeholders(&db::lock(db), account_id, folder_id)?;
    db::set_folder_imported(&db::lock(db), folder_id)?;
    finish_new_headers(db, &filters.rules, &run, notifier)
}

async fn move_on_server(session: &mut Session, src: &str, uid: u32, dst: &str) -> Result<()> {
    session.select(src).await?;
    if session.uid_mv(uid.to_string(), dst).await.is_ok() {
        return Ok(());
    }
    // Servers without MOVE: copy, mark the original deleted, expunge.
    session.uid_copy(uid.to_string(), dst).await?;
    remove_on_server(session, src, uid).await
}

pub async fn remove_on_server(session: &mut Session, folder: &str, uid: u32) -> Result<()> {
    use futures::TryStreamExt;
    store_flag(session, folder, uid, "\\Deleted", true).await?;
    if let Ok(stream) = session.uid_expunge(uid.to_string()).await {
        let _: Vec<_> = stream.try_collect().await?;
        return Ok(());
    }
    let _: Vec<_> = session.expunge().await?.try_collect().await?;
    Ok(())
}

/// Mark every unread message of a folder as read on the server.
async fn mark_all_read(session: &mut Session, folder: &str) -> Result<()> {
    use futures::TryStreamExt;
    session.select(folder).await?;
    let mut unread: Vec<u32> = session.uid_search("UNSEEN").await?.into_iter().collect();
    unread.sort_unstable();
    for chunk in unread.chunks(500) {
        let _: Vec<_> = session
            .uid_store(imap::uid_set(chunk), "+FLAGS.SILENT (\\Seen)")
            .await?
            .try_collect()
            .await?;
    }
    Ok(())
}

/// Replay queued operations (moves, permanent deletes, flag changes) on the server.
/// Returns how many were carried out.
pub async fn run_ops(db: &Db, session: &mut Session, account_id: i64) -> Result<u32> {
    let ops = db::due_ops(&db::lock(db), account_id, chrono::Utc::now().timestamp())?;
    let mut ran = 0;
    for op in ops {
        let text = |key: &str| op.payload[key].as_str().unwrap_or_default().to_string();
        let uid = op.payload["uid"].as_u64().unwrap_or(0) as u32;
        let result = match op.kind.as_str() {
            "move" => move_on_server(session, &text("srcPath"), uid, &text("dstPath")).await,
            "expunge" => remove_on_server(session, &text("srcPath"), uid).await,
            "flag" => {
                store_flag(
                    session,
                    &text("srcPath"),
                    uid,
                    &text("flag"),
                    op.payload["on"].as_bool().unwrap_or(false),
                )
                .await
            }
            db::GMAIL_LABELS => {
                let id = op.payload["id"].as_i64().unwrap_or(0);
                crate::labels::push(db, session, &text("srcPath"), uid, id).await
            }
            // Sent over Microsoft Graph, not this connection (graph.rs).
            db::GRAPH_CATEGORIES => continue,
            "mark-read" => mark_all_read(session, &text("srcPath")).await,
            "draft-upload" => {
                crate::drafts::upload(db, session, op.payload["draftId"].as_i64().unwrap_or(0))
                    .await
            }
            "draft-delete" => {
                crate::drafts::remove_copies(
                    session,
                    &text("dstPath"),
                    &text("messageIdHeader"),
                    false,
                )
                .await
            }
            _ => Ok(()),
        };
        let conn = db::lock(db);
        match result {
            Ok(()) => {
                db::remove_op(&conn, op.id)?;
                if op.kind == "move" {
                    db::forget_in_all_mail(&conn, op.payload["messageId"].as_i64().unwrap_or(0))?;
                }
                ran += 1;
            }
            // After repeated failures give up, so one bad operation cannot block the rest forever.
            Err(_) if op.attempts >= 5 => {
                db::remove_op(&conn, op.id)?;
            }
            Err(e) => db::fail_op(&conn, op.id, &e.0)?,
        }
    }
    Ok(ran)
}

/// Download and store the bodies of the given (message id, uid) pairs in one folder.
pub async fn fetch_bodies(
    db: &Db,
    session: &mut Session,
    folder_path: &str,
    items: &[(i64, u32)],
    notifier: &dyn Notifier,
) -> Result<()> {
    session.select(folder_path).await?;
    let uids: Vec<u32> = items.iter().map(|i| i.1).collect();
    let fetches = imap::fetch(session, &imap::uid_set(&uids), "(UID BODY.PEEK[])").await?;
    let bodies: HashMap<u32, parse::Body> = fetches
        .iter()
        .filter_map(|f| Some((f.uid?, parse::parse_body(f.body()?))))
        .collect();
    for (id, uid) in items {
        // A message the server no longer returns still gets an empty body, so it is not retried forever.
        let empty = parse::Body::default();
        db::save_body(&mut db::lock(db), *id, bodies.get(uid).unwrap_or(&empty))?;
    }
    for (id, uid) in items {
        if let Some(raw) = fetches.iter().find(|f| f.uid == Some(*uid)).and_then(|f| f.body()) {
            notifier.downloaded(*id, raw);
        }
    }
    Ok(())
}

/// Make sure one message's body is stored, fetching it if needed.
pub async fn ensure_body(db: &Db, session: &mut Session, message_id: i64) -> Result<()> {
    ensure_body_and_tell(db, session, message_id, &Silent).await
}

pub async fn ensure_body_and_tell(db: &Db, session: &mut Session, message_id: i64, notifier: &dyn Notifier) -> Result<()> {
    let location = {
        let conn = db::lock(db);
        if db::has_body(&conn, message_id)? {
            return Ok(());
        }
        db::location(&conn, message_id)?
            .ok_or(Error("This message is no longer on the server.".into()))?
    };
    fetch_bodies(
        db,
        session,
        &location.folder_path,
        &[(message_id, location.uid)],
        notifier,
    )
    .await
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
    for chunk in missing.chunks(BODY_CHUNK) {
        let mut by_folder: HashMap<&str, Vec<(i64, u32)>> = HashMap::new();
        for (id, path, uid) in chunk {
            by_folder
                .entry(path.as_str())
                .or_default()
                .push((*id, *uid));
        }
        for (path, items) in by_folder {
            fetch_bodies(db, session, path, &items, notifier).await?;
        }
        have += chunk.len() as u32;
        report(notifier, account_id, "bodies", have, all, "");
        notifier.changed(account_id);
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
