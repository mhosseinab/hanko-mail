//! The commands that change mail: flags, moves, deletes, snooze, blocking and labels. Each
//! writes to the database first, queues what the server must replay, wakes the account's
//! session, and only then tells the window. The order matters: the window re-reads on the
//! event, and the wake must already be scheduled.

use std::time::Duration;

use tauri::{AppHandle, State};

use crate::db::{self, Db};
use crate::error::{Error, Result};
use crate::events::Events;
use crate::sessions::{account_guard, return_session, take_session};
use crate::state::AppState;
use crate::sync_loop::{wake_account, wake_later};
use crate::{actions, blocked, model, now, settings, sync};

/// Block the sender of a message (or everyone at their domain): their inbox mail
/// moves to Junk now, and new mail from them goes there as it arrives.
/// Returns ids that `undo_moves` accepts for a few seconds (for the moves, not the block).
#[tauri::command]
pub async fn block_sender(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    whole_domain: bool,
) -> Result<Vec<i64>> {
    let (accounts, ops) = state.write_in_turns(move |db| block_and_move(db, id, whole_domain)).await?;
    Events::new(&app).mail_changed(0);
    wake_after_undo(&app, accounts);
    Ok(ops)
}

/// When the moves can no longer be undone, the servers are told of them.
fn wake_after_undo(app: &AppHandle, accounts: Vec<i64>) {
    wake_later(app, accounts, Duration::from_secs(actions::UNDO_WINDOW as u64 + 1));
}

/// The accounts with mail of the sender, and what undoes each move.
fn block_and_move(db: &Db, id: i64, whole_domain: bool) -> Result<(Vec<i64>, Vec<i64>)> {
    let ids = {
        let conn = db::lock(db);
        let address: String = conn.query_row(
            "SELECT from_address FROM messages WHERE id = ?1",
            [id],
            |r| r.get(0),
        )?;
        let entry = blocked::entry_for(&address, whole_domain)
            .ok_or(Error("This message has no sender address to block.".into()))?;
        let mut entries = blocked::list(&conn)?;
        if !entries.contains(&entry) {
            entries.push(entry.clone());
            blocked::save(&conn, &entries)?;
        }
        blocked::inbox_messages(&conn, &entry)?
    };
    let accounts = accounts_of(db, &ids);
    let mut ops = Vec::new();
    for id in &ids {
        // An account without a Junk folder keeps the message where it is.
        ops.extend(
            actions::move_to_role(db, *id, "junk", now())
                .ok()
                .flatten(),
        );
    }
    Ok((accounts, ops))
}

/// Change read, flagged or pinned. Applied locally first, then sent to the server.
#[tauri::command]
pub async fn set_flags(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    unread: Option<bool>,
    flagged: Option<bool>,
    pinned: Option<bool>,
) -> Result<()> {
    let location = state
        .write(move |conn| {
            db::set_local_flags(conn, id, unread, flagged, pinned)?;
            db::location(conn, id)
        })
        .await?;
    // A message that is still being moved has no server copy to update yet, but lists still need refreshing.
    let Some(location) = location else {
        Events::new(&app).mail_changed(0);
        return Ok(());
    };
    Events::new(&app).mail_changed(location.account_id);
    if unread.is_none() && flagged.is_none() {
        return Ok(()); // pinning is local only
    }
    send_flags_at(&state, location.account_id, location.folder_path, location.uid, location.validity, unread, flagged).await
}

/// A failed login can mean the account was removed while connecting. Only queue
/// offline changes for the original account.
#[cfg(test)]
async fn send_flags(state: &AppState, account_id: i64, path: String, uid: u32, unread: Option<bool>, flagged: Option<bool>) -> Result<()> {
    send_flags_at(state,account_id,path,uid,None,unread,flagged).await
}

async fn send_flags_at(
    state: &AppState, account_id: i64, path: String, uid: u32, validity: Option<u32>, unread: Option<bool>, flagged: Option<bool>,
) -> Result<()> {
    let check_account = account_guard(state, account_id);
    let mut changes = Vec::new();
    if let Some(unread) = unread {
        changes.push(("\\Seen", !unread));
    }
    if let Some(flagged) = flagged {
        changes.push(("\\Flagged", flagged));
    }
    let mut session = take_session(state, account_id).await.ok();
    check_account()?;
    for (flag, on) in changes {
        let sent = match session.as_mut() {
            Some(s) => sync::store_flag_checked(s, &path, uid, validity, flag, on)
                .await
                .is_ok(),
            None => false,
        };
        if !sent {
            session = None;
            let _saving = state.credentials.lock().await;
            check_account()?;
            let payload = serde_json::json!({ "srcPath": path, "uid": uid, "uidValidity": validity, "flag": flag, "on": on });
            state.write(move |conn| db::enqueue_op(conn, account_id, "flag", &payload, 0)).await?;
        }
    }
    if let Some(session) = session {
        let _saving = state.credentials.lock().await;
        check_account()?;
        return_session(state, account_id, session).await;
    }
    Ok(())
}

/// Change read or flagged on several messages at once (a bulk action), one after another.
#[tauri::command]
pub async fn set_flags_many(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<i64>,
    unread: Option<bool>,
    flagged: Option<bool>,
) -> Result<()> {
    for id in ids {
        set_flags(app.clone(), state.clone(), id, unread, flagged, None).await?;
    }
    Ok(())
}

// ---------- moving, deleting, conversations ----------

pub fn accounts_of(db: &Db, ids: &[i64]) -> Vec<i64> {
    let conn = db::lock(db);
    let mut out: Vec<i64> = ids
        .iter()
        .filter_map(|id| db::placement(&conn, *id).ok().flatten().map(|p| p.0))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Move messages to a folder (by id) or to a role such as "archive".
/// Returns ids that `undo_moves` accepts for a few seconds.
#[tauri::command]
pub async fn move_messages(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<i64>,
    folder_id: Option<i64>,
    role: Option<String>,
) -> Result<Vec<i64>> {
    let moved = state.write_in_turns(move |db| {
        let accounts = accounts_of(db, &ids);
        let mut ops = Vec::new();
        for id in &ids {
            let op = match (folder_id, &role) {
                (Some(folder), _) => actions::move_to_folder(db, *id, folder, now())?,
                (None, Some(role)) => actions::move_to_role(db, *id, role, now())?,
                (None, None) => return Err(Error("No destination folder given.".into())),
            };
            ops.extend(op);
        }
        Ok((accounts, ops))
    });
    let (accounts, ops) = moved.await?;
    report_moves(&app, accounts);
    Ok(ops)
}

fn report_moves(app: &AppHandle, accounts: Vec<i64>) {
    for account in &accounts {
        Events::new(app).mail_changed(*account);
    }
    wake_after_undo(app, accounts);
}

/// Delete messages: to Deleted items, or permanently when already there.
#[tauri::command]
pub async fn delete_messages(
    app: AppHandle,
    state: State<'_, AppState>,
    targets: Vec<(i64,i64,bool)>,
) -> Result<Vec<i64>> {
    let (accounts, ops) = state.write(move |conn| {
        let tx = conn.transaction()?;
        let mut accounts = std::collections::BTreeSet::new();
        let mut ops = Vec::new();
        for (id,folder,permanent) in targets {
            accounts.insert(db::folder_path(&tx,folder)?.0);
            ops.extend(actions::delete_checked(&tx,id,folder,permanent,now())?);
        }
        tx.commit()?;
        Ok((accounts.into_iter().collect(), ops))
    }).await?;
    report_moves(&app, accounts);
    Ok(ops)
}

/// Undo moves that have not been sent to the server yet. Returns how many were undone.
#[tauri::command]
pub async fn undo_moves(app: AppHandle, state: State<'_, AppState>, ops: Vec<i64>) -> Result<u32> {
    let undoing = state.write_in_turns(move |db| {
        let mut undone = 0;
        for op in ops {
            if actions::undo(db, op)? {
                undone += 1;
            }
        }
        Ok(undone)
    });
    let undone = undoing.await?;
    Events::new(&app).mail_changed(0);
    Ok(undone)
}

#[tauri::command]
pub async fn set_categories(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    categories: Vec<String>,
    patch: Option<(String,bool)>,
) -> Result<Option<Vec<String>>> {
    let (account,changed) = state.write_in_turns(move |db| match patch {
        Some((label,add)) => actions::patch_label(db,id,&label,add),
        None => Ok((actions::set_categories(db,id,&categories)?,None)),
    }).await?;
    if let Some(account_id) = account { wake_account(&state, account_id); }
    Events::new(&app).mail_changed(0);
    Ok(changed)
}

#[tauri::command]
pub async fn list_labels(state: State<'_, AppState>) -> Result<Vec<model::Label>> {
    state.read(db::list_labels).await
}

#[tauri::command]
pub async fn create_label(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    colour: String,
) -> Result<model::Label> {
    let label = state.write(move |conn| db::create_label(conn, &name, &colour)).await?;
    Events::new(&app).mail_changed(0);
    Ok(label)
}

#[tauri::command]
pub async fn rename_label(
    app: AppHandle,
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> Result<()> {
    for account_id in state.write_in_turns(move |db| actions::rename_label(db, &from, &to)).await? {
        wake_account(&state, account_id);
    }
    Events::new(&app).mail_changed(0);
    Ok(())
}

#[tauri::command]
pub async fn set_label_colour(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    colour: String,
) -> Result<()> {
    state.write(move |conn| db::set_label_colour(conn, &name, &colour)).await?;
    Events::new(&app).mail_changed(0);
    Ok(())
}

/// Hide a message until `until` (Unix seconds); None brings it back now.
#[tauri::command]
pub async fn snooze(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    until: Option<i64>,
) -> Result<()> {
    state.write(move |conn| db::set_snooze(conn, id, until)).await?;
    Events::new(&app).mail_changed(0);
    Ok(())
}

/// Read a sender's current IDs. The UI can only delete the confirmed subset.
#[tauri::command]
pub async fn sweep(state: State<'_, AppState>, id: i64) -> Result<Vec<i64>> {
    state.read(move |conn| db::same_sender_in_folder(conn,id)).await
}

/// Read placement and labels without downloading bodies, including unloaded rows.
#[tauri::command]
pub async fn message_metadata(state: State<'_, AppState>, ids: Vec<i64>, sender: Option<i64>) -> Result<Vec<(i64,i64,bool,Vec<String>)>> {
    state.read(move |conn| {
        let ids = if let Some(id) = sender { db::same_sender_in_folder(conn,id)? } else { ids };
        ids.into_iter().map(|id| {
            let (_,folder,_,role,_) = db::placement(conn,id)?.ok_or(Error("A message moved. Review the selection again.".into()))?;
            Ok((id,folder,role=="trash",db::categories_of(conn,id)?))
        }).collect()
    }).await
}

/// Always show this sender in Focused (or Other), now and for future mail.
#[tauri::command]
pub async fn set_sender_focus(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    focused: bool,
) -> Result<()> {
    let setting = state.write(move |conn| {
        let address = db::set_sender_focus(conn, id, focused)?;
        let mut overrides = settings::focus_overrides(conn)?;
        overrides.insert(address.to_lowercase(), focused);
        settings::set_focus_overrides(conn, &overrides)
    });
    setting.await?;
    Events::new(&app).mail_changed(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::accounts_of;

    #[tokio::test]
    async fn offline_flags_are_not_queued_for_a_reused_account_id() {
        use super::{db, send_flags, AppState};
        let state = AppState::new(crate::store::open_in_memory().unwrap());
        let settings = crate::model::AccountSettings {
            oauth: true, provider: Some(crate::model::Provider::Microsoft), ..Default::default()
        };
        let add = |address| db::insert_account(&state.conn(), address, "Sam", settings.stored_kind(), &settings).unwrap();
        let id = add("old@example.test");
        let held = state.interactive.lock().await;
        let sending = send_flags(&state, id, "INBOX".into(), 42, Some(false), None);
        tokio::pin!(sending);
        tokio::select! {
            biased;
            _ = &mut sending => panic!("the session was still held"),
            _ = tokio::task::yield_now() => {}
        }
        db::delete_account(&state.conn(), id).unwrap();
        state.renewals.lock().unwrap().remove(&id);
        assert_eq!(add("new@example.test"), id);
        state.tokens.lock().unwrap().insert(id, ("new".into(), crate::now() + 3600));
        drop(held);
        assert!(sending.await.is_err());
        assert!(db::due_ops(&state.conn(), id, crate::now()).unwrap().is_empty());
    }

    #[test]
    fn flag_and_move_commands_report_the_message_account_and_a_pending_move_reports_zero() {
        use crate::db;
        use crate::model::AccountSettings;
        use crate::parse::Header;
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings::default();
        let first = db::insert_account(&conn, "a@example.test", "A", "imap", &settings).unwrap();
        let second = db::insert_account(&conn, "b@example.test", "B", "imap", &settings).unwrap();
        let header = Header::default();
        let add = |account_id: i64, uid: Option<u32>| {
            let folder = db::upsert_folder(&conn, account_id, "INBOX", "Inbox", "inbox").unwrap();
            db::insert_message(
                &conn,
                &db::NewMessage {
                    account_id,
                    folder_id: folder,
                    uid,
                    header: &header,
                    fallback_date: 0,
                    size: 1,
                    unread: true,
                    flagged: false,
                },
            )
            .unwrap()
        };
        let on_server = add(second, Some(1));
        let in_first = add(first, Some(1));
        let still_moving = add(first, None);
        // set_flags reports the account of the message's server copy...
        db::set_local_flags(&conn, on_server, Some(false), None, None).unwrap();
        let located = db::location(&conn, on_server).unwrap().unwrap();
        assert_eq!(located.account_id, second);
        // ...and 0 (every account) while the message is still being moved.
        db::set_local_flags(&conn, still_moving, Some(false), None, None).unwrap();
        assert!(db::location(&conn, still_moving).unwrap().is_none());
        // move_messages and delete_messages report each account once, in order.
        let shared: db::Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        assert_eq!(
            accounts_of(&shared, &[on_server, in_first, on_server]),
            vec![first, second]
        );
    }
}
