//! Things the user does to messages. Each is applied to the local database at
//! once and, for IMAP accounts, queued to be replayed on the server.

use serde_json::json;

use crate::db::{self, Db};
use crate::error::{Error, Result};

/// Seconds a move waits before it is sent to the server, so it can be undone.
pub const UNDO_WINDOW: i64 = 6;

/// Move a message to another folder of its account. Returns the queued
/// operation's id when there is something to replay (and undo).
pub fn move_to_folder(db: &Db, id: i64, target_folder_id: i64, now: i64) -> Result<Option<i64>> {
    move_locked(&db::lock(db), id, target_folder_id, now)
}

fn move_locked(conn: &rusqlite::Connection, id: i64, target_folder_id: i64, now: i64) -> Result<Option<i64>> {
    let (account_id, folder_id, src_path, _, uid) =
        db::placement(&conn, id)?.ok_or(Error("This message no longer exists.".into()))?;
    if folder_id == target_folder_id {
        return Ok(None);
    }
    let (target_account, dst_path) = db::folder_path(&conn, target_folder_id)?;
    if target_account != account_id {
        return Err(Error(
            "Messages can only be moved within their own account.".into(),
        ));
    }
    // POP3 has no folders on the server: the move is all there is.
    if db::account_settings(&conn, account_id)?.1.pop3.is_some() {
        rescued_from_junk(&conn, id, folder_id, target_folder_id)?;
        db::move_local(&conn, id, target_folder_id, None)?;
        return Ok(None);
    }
    let Some(uid) = uid else {
        return Err(Error(
            "This message is still being moved. Try again in a moment.".into(),
        ));
    };
    let rescued = rescued_from_junk(&conn, id, folder_id, target_folder_id)?;
    db::move_local(&conn, id, target_folder_id, None)?;
    let payload = json!({ "messageId": id, "srcFolderId": folder_id, "srcPath": src_path, "uid": uid, "dstPath": dst_path });
    let op = db::enqueue_op(&conn, account_id, "move", &payload, now + UNDO_WINDOW)?;
    // Gmail and other servers learn it from the move itself; Outlook is told over Graph.
    if rescued && db::account_settings(&conn, account_id)?.1.provider() == Some(crate::model::Provider::Microsoft) {
        let report = json!({ "id": id, "move": op });
        db::enqueue_op(&conn, account_id, db::GRAPH_NOT_JUNK, &report, now + UNDO_WINDOW)?;
    }
    Ok(Some(op))
}

/// A move from Junk to the Inbox says the message is not junk: its sender comes off the
/// block list (a blocked domain stays blocked), so their next mail is not sent back.
fn rescued_from_junk(conn: &rusqlite::Connection, id: i64, from: i64, to: i64) -> Result<bool> {
    let role = |folder: i64| -> Result<String> {
        Ok(conn.query_row("SELECT role FROM folders WHERE id = ?1", [folder], |r| r.get(0))?)
    };
    if role(from)? != "junk" || role(to)? != "inbox" {
        return Ok(false);
    }
    let address: String = conn.query_row("SELECT from_address FROM messages WHERE id = ?1", [id], |r| r.get(0))?;
    let address = address.trim().to_lowercase();
    let entries = crate::blocked::list(conn)?;
    if entries.contains(&address) {
        let kept: Vec<String> = entries.into_iter().filter(|e| *e != address).collect();
        crate::blocked::save(conn, &kept)?;
    }
    Ok(true)
}

/// Move to the account's folder with the given role ("trash", "archive", "junk", "inbox").
pub fn move_to_role(db: &Db, id: i64, role: &str, now: i64) -> Result<Option<i64>> {
    let target = {
        let conn = db::lock(db);
        let (account_id, ..) =
            db::placement(&conn, id)?.ok_or(Error("This message no longer exists.".into()))?;
        db::folder_by_role(&conn, account_id, role)?
            .ok_or(Error(format!("This account has no {role} folder.")))?
            .0
    };
    move_to_folder(db, id, target, now)
}

/// Delete: to Deleted items, or for good when the message is already there.
pub fn delete(db: &Db, id: i64, now: i64) -> Result<Option<i64>> {
    let conn = db::lock(db);
    let Some((_,folder,_,role,_)) = db::placement(&conn,id)? else { return Err("This message no longer exists.".into()) };
    delete_checked(&conn,id,folder,role=="trash",now)
}

/// Validate and mutate under one writer transaction. A second delete must not
/// turn a previously reversible action into an expunge.
pub(crate) fn delete_checked(conn: &rusqlite::Connection, id: i64, folder: i64, permanent: bool, now: i64) -> Result<Option<i64>> {
    let (account_id, current, src_path, role, uid) =
        db::placement(conn, id)?.ok_or(Error("This message no longer exists.".into()))?;
    if current != folder || permanent != (role == "trash") {
        return Err("The message moved. Review the selection again.".into());
    }
    if !permanent {
        let target = db::folder_by_role(conn,account_id,"trash")?.ok_or(Error("This account has no Trash folder.".into()))?;
        return move_locked(conn,id,target.0,now);
    }
    if uid.is_none() && db::account_settings(conn,account_id)?.1.pop3.is_none() {
        return Err("Wait for the move to finish before deleting permanently.".into());
    }
    db::delete_message(conn,id)?;
    if let Some(uid) = uid {
        db::enqueue_op(conn,account_id,"expunge",&json!({"srcPath":src_path,"uid":uid}),now)?;
    }
    Ok(None)
}

/// Take back a move that has not reached the server yet. False when it is too late.
pub fn undo(db: &Db, op_id: i64) -> Result<bool> {
    let conn = db::lock(db);
    let Some(op) = db::get_op(&conn, op_id)? else {
        return Ok(false);
    };
    if op.kind != "move" || op.payload["claimed"] == 1 || !db::remove_op(&conn, op_id)? {
        return Ok(false);
    }
    conn.execute(
        "DELETE FROM pending_ops WHERE kind = ?1 AND json_extract(payload, '$.move') = ?2",
        rusqlite::params![db::GRAPH_NOT_JUNK, op_id],
    )?;
    let field = |key: &str| op.payload[key].as_i64().unwrap_or(0);
    db::move_local(
        &conn,
        field("messageId"),
        field("srcFolderId"),
        Some(field("uid") as u32),
    )?;
    Ok(true)
}

/// Set a message's categories here and queue them for its server: Gmail keeps them as
/// labels, Outlook as categories (over Graph). Other servers have nowhere to keep them.
/// Returns the account to wake when something was queued.
pub fn set_categories(db: &Db, id: i64, categories: &[String]) -> Result<Option<i64>> {
    let conn = db::lock(db);
    db::set_categories(&conn, id, categories)?;
    queue_categories(&conn, id)
}

/// Only the label changed by this action belongs to its Undo.
pub fn patch_label(db: &Db, id: i64, label: &str, add: bool) -> Result<(Option<i64>,Option<Vec<String>>)> {
    let mut conn = db::lock(db);
    let tx = conn.transaction()?;
    let mut labels = db::categories_of(&tx,id)?;
    let matches = |s: &String| s.eq_ignore_ascii_case(label);
    if labels.iter().any(matches) == add { return Ok((None,None)); }
    if add { labels.push(label.to_owned()); } else { labels.retain(|s| !matches(s)); }
    db::set_categories(&tx,id,&labels)?;
    let wake = queue_categories(&tx,id)?;
    tx.commit()?;
    Ok((wake,Some(labels)))
}

/// Rename a label, here and on the servers of the messages that carry it. Returns the
/// accounts to wake.
pub fn rename_label(db: &Db, from: &str, to: &str) -> Result<Vec<i64>> {
    let conn = db::lock(db);
    let carrying = db::carrying_category(&conn, from)?;
    db::rename_label(&conn, from, to)?;
    let mut accounts = Vec::new();
    for id in carrying {
        accounts.extend(queue_categories(&conn, id)?);
    }
    accounts.sort_unstable();
    accounts.dedup();
    Ok(accounts)
}

fn queue_categories(conn: &rusqlite::Connection, id: i64) -> Result<Option<i64>> {
    let Some(location) = db::location(conn, id)? else {
        return Ok(None); // mid-move: this change stays here until the categories are set again
    };
    let (_, settings) = db::account_settings(conn, location.account_id)?;
    let (kind, payload) = if settings.provider() == Some(crate::model::Provider::Microsoft) {
        (db::GRAPH_CATEGORIES, json!({ "id": id }))
    } else if settings.is_gmail() {
        let payload = json!({ "id": id, "srcPath": location.folder_path, "uid": location.uid });
        (db::GMAIL_LABELS, payload)
    } else {
        return Ok(None);
    };
    db::enqueue_op(conn, location.account_id, kind, &payload, 0)?;
    Ok(Some(location.account_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccountSettings, ImapSettings, Provider, Security};
    use crate::parse::Header;
    use std::sync::{Arc, Mutex};

    fn account(settings: AccountSettings) -> (Db, i64) {
        let db: Db = Arc::new(Mutex::new(crate::store::open_in_memory().unwrap()));
        let conn = db::lock(&db);
        let account = db::insert_account(&conn, "k@x.test", "K", "imap", &settings).unwrap();
        let folder = db::upsert_folder(&conn, account, "INBOX", "Inbox", "inbox").unwrap();
        let header = Header::default();
        let message = db::NewMessage {
            account_id: account,
            folder_id: folder,
            uid: Some(7),
            header: &header,
            fallback_date: 0,
            size: 0,
            unread: false,
            flagged: false,
        };
        let id = db::insert_message(&conn, &message).unwrap();
        drop(conn);
        (db, id)
    }

    fn queued(db: &Db) -> Vec<(String, serde_json::Value)> {
        let conn = db::lock(db);
        db::due_ops(&conn, 1, i64::MAX)
            .unwrap()
            .into_iter()
            .map(|op| (op.kind, op.payload))
            .collect()
    }

    #[test]
    fn categories_are_queued_for_gmail_and_outlook_but_stay_local_elsewhere() {
        let gmail = AccountSettings {
            imap: Some(ImapSettings {
                host: "imap.gmail.com".into(),
                port: 993,
                security: Security::Tls,
                username: "k@x.test".into(),
                trusted_certificate: None,
            }),
            ..Default::default()
        };
        let (db, id) = account(gmail);
        assert_eq!(set_categories(&db, id, &["Work".into()]).unwrap(), Some(1));
        assert_eq!(db::categories_of(&db::lock(&db), id).unwrap(), ["Work"]);
        assert_eq!(rename_label(&db, "work", "Jobs").unwrap(), [1]);
        assert_eq!(db::categories_of(&db::lock(&db), id).unwrap(), ["Jobs"]);
        db::lock(&db)
            .execute("DELETE FROM pending_ops WHERE id > 1", [])
            .unwrap();
        let expected = json!({ "id": id, "srcPath": "INBOX", "uid": 7 });
        assert_eq!(queued(&db), [(db::GMAIL_LABELS.to_string(), expected)]);

        let outlook = AccountSettings {
            oauth: true,
            provider: Some(Provider::Microsoft),
            ..Default::default()
        };
        let (db, id) = account(outlook);
        assert_eq!(set_categories(&db, id, &[]).unwrap(), Some(1));
        assert_eq!(
            queued(&db),
            [(db::GRAPH_CATEGORIES.to_string(), json!({ "id": id }))]
        );

        let (db, id) = account(AccountSettings::default());
        assert_eq!(set_categories(&db, id, &["Work".into()]).unwrap(), None);
        assert!(queued(&db).is_empty());
        assert_eq!(db::categories_of(&db::lock(&db), id).unwrap(), ["Work"]);
    }

    /// A POP3 account with Inbox and Trash, and one downloaded message in the Inbox.
    fn pop3_message() -> (Db, i64, i64) {
        let db: Db = Arc::new(Mutex::new(crate::store::open_in_memory().unwrap()));
        let mut conn = db::lock(&db);
        let settings = AccountSettings {
            pop3: Some(ImapSettings {
                host: "pop.x.test".into(),
                port: 995,
                security: Security::Tls,
                username: "k".into(),
                trusted_certificate: None,
            }),
            ..Default::default()
        };
        let account = db::insert_account(&conn, "k@x.test", "K", "pop3", &settings).unwrap();
        let inbox = db::upsert_folder(&conn, account, "INBOX", "Inbox", "inbox").unwrap();
        let trash = db::upsert_folder(&conn, account, "Trash", "Trash", "trash").unwrap();
        let raw = b"Subject: hi\r\n\r\nbody\r\n";
        let header = crate::parse::parse_header(raw);
        let id = db::store_pop3_download(&mut conn, account, inbox, "u1", raw, &header, 0).unwrap();
        drop(conn);
        (db, id, trash)
    }

    #[test]
    fn a_pop3_message_moves_and_is_deleted_here_only() {
        let (db, id, trash) = pop3_message();
        assert_eq!(delete(&db, id, 0).unwrap(), None);
        assert_eq!(db::placement(&db::lock(&db), id).unwrap().unwrap().1, trash);
        assert!(queued(&db).is_empty());
        // Deleted for good from Trash: the server copy is left to the account's option.
        assert_eq!(delete(&db, id, 0).unwrap(), None);
        assert!(db::placement(&db::lock(&db), id).unwrap().is_none());
        assert!(queued(&db).is_empty());
    }

    #[test]
    fn gmail_archives_to_all_mail_which_is_not_listed_and_is_forgotten_once_moved() {
        let (db, id) = account(AccountSettings::default());
        let all = db::upsert_folder(&db::lock(&db), 1, "[Gmail]/Alle Nachrichten", "Alle Nachrichten", "archive").unwrap();
        db::hide_folder(&db::lock(&db), all).unwrap();
        assert!(move_to_role(&db, id, "archive", 0).unwrap().is_some());
        assert_eq!(queued(&db)[0].1["dstPath"], "[Gmail]/Alle Nachrichten");
        assert_eq!(db::placement(&db::lock(&db), id).unwrap().unwrap().1, all);
        assert!(db::list_folders(&db::lock(&db)).unwrap().iter().all(|f| f.id != all));
        // Once the server has it, nothing here shows All Mail, so the copy goes.
        db::forget_in_all_mail(&db::lock(&db), id).unwrap();
        assert!(db::placement(&db::lock(&db), id).unwrap().is_none());
    }

    /// The account's message moved to a new Junk folder, from a sender on the block list.
    fn in_junk(settings: AccountSettings) -> (Db, i64) {
        let (db, id) = account(settings);
        let conn = db::lock(&db);
        let junk = db::upsert_folder(&conn, 1, "Junk", "Junk", "junk").unwrap();
        conn.execute("UPDATE messages SET from_address = 'ann@shop.example' WHERE id = ?1", [id]).unwrap();
        conn.execute("UPDATE message_folders SET folder_id = ?1 WHERE message_id = ?2", [junk, id]).unwrap();
        crate::blocked::save(&conn, &["ann@shop.example".into(), "@other.example".into()]).unwrap();
        drop(conn);
        (db, id)
    }

    #[test]
    fn moving_mail_out_of_junk_to_the_inbox_unblocks_its_sender_and_tells_outlook_it_is_not_junk() {
        let outlook = AccountSettings { oauth: true, provider: Some(Provider::Microsoft), ..Default::default() };
        let (db, id) = in_junk(outlook);
        let op = move_to_role(&db, id, "inbox", 0).unwrap().unwrap();
        assert_eq!(crate::blocked::list(&db::lock(&db)).unwrap(), ["@other.example"]);
        let kinds: Vec<String> = queued(&db).into_iter().map(|(k, _)| k).collect();
        assert_eq!(kinds, ["move", db::GRAPH_NOT_JUNK]);
        assert_eq!(queued(&db)[1].1, json!({ "id": id, "move": op }));
        // Taken back within the undo window, Outlook hears nothing.
        assert!(undo(&db, op).unwrap());
        assert!(queued(&db).is_empty());
    }

    #[test]
    fn other_servers_learn_it_from_the_move_alone() {
        let (db, id) = in_junk(AccountSettings::default());
        move_to_role(&db, id, "inbox", 0).unwrap().unwrap();
        let kinds: Vec<String> = queued(&db).into_iter().map(|(k, _)| k).collect();
        assert_eq!(kinds, ["move"]);
        assert_eq!(crate::blocked::list(&db::lock(&db)).unwrap(), ["@other.example"]);
    }

    #[test]
    fn a_move_out_of_junk_to_another_folder_is_not_a_not_junk() {
        let (db, id) = in_junk(AccountSettings { oauth: true, provider: Some(Provider::Microsoft), ..Default::default() });
        move_to_role(&db, id, "archive", 0).ok();
        let archive = db::upsert_folder(&db::lock(&db), 1, "Archive", "Archive", "archive").unwrap();
        move_to_folder(&db, id, archive, 0).unwrap();
        let kinds: Vec<String> = queued(&db).into_iter().map(|(k, _)| k).collect();
        assert_eq!(kinds, ["move"]);
        assert_eq!(crate::blocked::list(&db::lock(&db)).unwrap().len(), 2);
    }
}
