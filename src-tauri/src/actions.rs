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
    let conn = db::lock(db);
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
        db::move_local(&conn, id, target_folder_id, None)?;
        return Ok(None);
    }
    let Some(uid) = uid else {
        return Err(Error(
            "This message is still being moved. Try again in a moment.".into(),
        ));
    };
    db::move_local(&conn, id, target_folder_id, None)?;
    let payload = json!({ "messageId": id, "srcFolderId": folder_id, "srcPath": src_path, "uid": uid, "dstPath": dst_path });
    Ok(Some(db::enqueue_op(
        &conn,
        account_id,
        "move",
        &payload,
        now + UNDO_WINDOW,
    )?))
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
    let placement =
        db::placement(&db::lock(db), id)?.ok_or(Error("This message no longer exists.".into()))?;
    let (account_id, _, src_path, role, uid) = placement;
    if role != "trash" {
        return move_to_role(db, id, "trash", now);
    }
    let conn = db::lock(db);
    db::delete_message(&conn, id)?;
    if let Some(uid) = uid {
        db::enqueue_op(
            &conn,
            account_id,
            "expunge",
            &json!({ "srcPath": src_path, "uid": uid }),
            now,
        )?;
    }
    Ok(None)
}

/// Take back a move that has not reached the server yet. False when it is too late.
pub fn undo(db: &Db, op_id: i64) -> Result<bool> {
    let conn = db::lock(db);
    let Some(op) = db::get_op(&conn, op_id)? else {
        return Ok(false);
    };
    if op.kind != "move" || !db::remove_op(&conn, op_id)? {
        return Ok(false);
    }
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
}
