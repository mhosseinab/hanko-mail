//! The outbox worker: sends what is due, retries failures with a growing delay, and does the
//! once-a-second housekeeping that shares its loop. Its order of events is part of the contract:
//! "sent copy failed" is separate from "send failed", and "outbox changed" follows either.

use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::commands::messages::remove_old_opened_attachments;
use crate::db;
use crate::error::{Error, Result};
use crate::events::{Events, SendFailed};
use crate::model::AccountSettings;
use crate::sessions::{account_secret, open_session, return_session, take_kept, AccountOwner};
use crate::state::AppState;
use crate::{commands, now, smtp};

/// Put a copy of a sent message into the Sent folder. The connection kept from earlier
/// may have been closed by the server while idle, so a failure is tried once more on a new one.
async fn save_sent_copy(state: &AppState, owner: &AccountOwner, path: &str, raw: &[u8]) -> Result<()> {
    owner.check()?;
    let account_id = owner.id;
    if let Some(mut session) = take_kept(state, account_id).await? {
        owner.check()?;
        if session
            .append(path, Some("(\\Seen)"), None, raw)
            .await
            .is_ok()
        {
            return_session(state, account_id, session).await;
            return Ok(());
        }
    }
    owner.check()?;
    let mut session = open_session(state, account_id).await?;
    owner.check()?;
    session.append(path, Some("(\\Seen)"), None, raw).await?;
    return_session(state, account_id, session).await;
    Ok(())
}

/// Capture each owner before removal can recycle an ID, including mail waiting behind a slow send.
async fn due_deliveries(state: &AppState) -> Result<Vec<(AccountOwner, db::Queued)>> {
    let _reading = state.credentials.lock().await;
    let due = state.read(|conn| db::due_outgoing(conn, now())).await?;
    Ok(due.into_iter().map(|item| (AccountOwner::new(&state.renewals, item.account_id), item)).collect())
}

/// Sends one queued message. The answer is a problem with the copy in Sent, if there
/// was one: by then the message itself has gone out.
async fn deliver(state: &AppState, item: &mut db::Queued, owner: &AccountOwner) -> Result<Option<String>> {
    owner.check()?;
    let (_, settings, secret) = account_secret(state, owner.id).await?;
    owner.check()?;
    let smtp_settings = settings
        .smtp
        .clone()
        .ok_or(Error("This account has no outgoing (SMTP) server.".into()))?;
    smtp::send(
        &smtp_settings,
        &secret,
        &item.mail_from,
        &item.recipients,
        &item.raw,
    )
    .await?;

    // After acceptance, even a crash during filing must not resubmit to SMTP.
    let id = item.id;
    if let Err(e) = state.write(move |conn| db::awaiting_filing(conn,id,now()+60)).await {
        return Ok(Some(e.0));
    }
    after_delivery_for(state, item, &settings, owner).await
}

async fn after_delivery_for(
    state: &AppState, item: &mut db::Queued, settings: &AccountSettings, owner: &AccountOwner,
) -> Result<Option<String>> {
    let (account_id, recipients) = (item.account_id, item.recipients.clone());
    let original = owner.clone();
    let sent = state.write(move |conn| {
        original.check()?;
        for recipient in &recipients {
            let _ = db::remember_contact(conn, "", recipient, 5, now());
        }
        // People you write to may reach your inbox (Gatekeeper).
        let _ = db::allow_senders(conn, &recipients);
        db::folder_by_role(conn, account_id, "sent")
    }).await;
    let sent = match sent {
        Ok(folder) => folder,
        Err(e) => return Ok(Some(e.0)),
    };
    if sent.is_none() && !settings.files_sent_mail() {
        return Ok(Some("No Sent folder is available yet.".into()));
    }
    // POP3 has no server folders: the copy is kept here.
    if let (Some((folder, _)), true) = (&sent, settings.pop3.is_some()) {
        let (folder, raw) = (*folder, std::mem::take(&mut item.raw));
        let original = owner.clone();
        let kept = state.write_in_turns(move |db| {
            db::store_sent_copy_if_current(db, account_id, folder, &raw, now(), || original.check())
        }).await;
        return Ok(kept.err().map(|e| e.0));
    }
    // Gmail and Outlook file their own copy of sent mail; adding one would duplicate it.
    if let (Some((_, path)), true) = (sent, settings.imap.is_some() && !settings.files_sent_mail())
    {
        if let Err(e) = save_sent_copy(state, owner, &path, &item.raw).await {
            return Ok(Some(e.0));
        }
    }
    Ok(None)
}

/// Notices for follow-up reminders and deadlines, as the notification settings allow: the
/// subject when details may show, otherwise `plain`.
async fn announce(app: &AppHandle, state: &AppState, fired: Vec<(i64, String)>, title: &str, plain: &str) {
    if fired.is_empty() { return; }
    let (on, details) = state.read(|conn| Ok((crate::settings::notifications_on(conn)?, crate::settings::notify_details_on(conn)?))).await.unwrap_or((false, false));
    for (account, subject) in fired {
        if on {
            Events::new(app).reminder(title, if details { &subject } else { plain });
        }
        Events::new(app).mail_changed(account);
    }
}

async fn file_delivered(state: &AppState, item: &mut db::Queued, owner: &AccountOwner) -> Result<Option<String>> {
    let account = item.account_id;
    match state.read(move |conn| db::account_settings(conn,account)).await {
        Ok((_,settings)) => after_delivery_for(state,item,&settings,owner).await,
        Err(e) => Ok(Some(e.0)),
    }
}

async fn housekeeping(app: &AppHandle, state: &AppState) {
    remove_old_opened_attachments(app);
    commands::system::look_for_update(app, false).await;
    if let Ok(accounts) = state.write(|conn| db::wake_snoozed(conn, now())).await {
        for account in accounts {
            Events::new(app).mail_changed(account);
        }
    }
    if let Ok(fired) = state.write(|conn| db::fire_due_follow_ups(conn, now())).await {
        announce(app, state, fired, "No reply yet", "A message you sent is waiting for a reply").await;
    }
    if let Ok(due) = state.write(|conn| db::announce_deadlines(conn, now(), db::notice_time)).await {
        announce(app, state, due, "Deadline", "A message with a deadline is due").await;
    }
}

/// Record how a claimed delivery ended. The claim stays until this write lands, so a briefly
/// busy database is retried rather than leaving the message marked as sending.
async fn settle(state: &AppState, id: i64, write: impl Fn(&mut rusqlite::Connection) -> Result<()> + Clone + Send + 'static) {
    for attempt in 1..=8u64 {
        if state.write(write.clone()).await.is_ok() { return; }
        tokio::time::sleep(Duration::from_millis(100 * attempt)).await;
    }
    eprintln!("Could not record the outcome of outgoing message {id}");
}

/// Sends whatever is due in the outbox, retrying failures with a growing delay.
pub async fn outbox_worker(app: AppHandle) {
    let state = app.state::<AppState>();
    loop {
        tokio::select! { _ = tokio::time::sleep(Duration::from_secs(1)) => {}, _ = state.outbox_wake.notified() => {} }
        housekeeping(&app, &state).await;
        let Ok(due) = due_deliveries(&state).await else { continue };
        for (owner, mut item) in due {
            let id = item.id;
            let Ok(Some(filing)) = state.write(move |conn| db::claim_outgoing(conn,id)).await else { continue };
            let result = if filing {
                file_delivered(&state, &mut item, &owner).await
            } else {
                deliver(&state, &mut item, &owner).await
            };
            // Keep the outbox row and its notifications together with the original account.
            let _finishing = state.credentials.lock().await;
            if owner.check().is_err() { continue; }
            match result {
                Ok(copy_problem) => {
                    if let Some(error) = copy_problem {
                        let retry = now()+300;
                        settle(&state, id, move |conn| db::awaiting_filing(conn,id,retry)).await;
                        if filing { continue; }
                        eprintln!("Sent, but no copy was saved in Sent: {error}");
                        Events::new(&app).sent_copy_failed(SendFailed {
                            id: item.id,
                            subject: item.subject.clone(),
                            error,
                        });
                    } else {
                        settle(&state, id, move |conn| db::remove_outgoing(conn,id).map(|_| ())).await;
                    }
                    Events::new(&app).outbox_changed(item.id);
                    if let Some(wake) = state.wakers.lock().unwrap().get(&item.account_id) {
                        wake.notify_one(); // pick up the copy in Sent
                    }
                }
                Err(e) => {
                    eprintln!(
                        "Could not send a message (attempt {}): {}",
                        item.attempts + 1,
                        e.0
                    );
                    let retry_at = now() + 60 * (item.attempts + 1).min(30);
                    let error = e.0.clone();
                    settle(&state, id, move |conn| db::fail_outgoing(conn,id,&error,retry_at)).await;
                    Events::new(&app).send_failed(SendFailed {
                        id: item.id,
                        subject: item.subject.clone(),
                        error: e.0,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn after_delivery(state: &AppState, item: &mut db::Queued, settings: &AccountSettings) -> Result<Option<String>> {
        let owner = AccountOwner::new(&state.renewals, item.account_id);
        after_delivery_for(state, item, settings, &owner).await
    }

    #[tokio::test]
    async fn a_broken_sent_folder_must_not_retry_smtp() {
        let state = AppState::new(crate::store::open_in_memory().unwrap());
        state.conn().execute("ALTER TABLE folders RENAME TO unavailable", []).unwrap();
        let mut item = db::Queued {
            id: 1, account_id: 1, raw: Vec::new(), mail_from: String::new(),
            recipients: Vec::new(), to_list: String::new(), subject: String::new(), attempts: 0,
        };
        let outcome = after_delivery(&state, &mut item, &Default::default()).await;
        assert!(matches!(outcome, Ok(Some(_))), "copy failure was treated as a send failure");
    }

    async fn replaced_while_sending(settings: &AccountSettings) -> (AppState, AccountOwner, db::Queued) {
        let state = AppState::new(crate::store::open_in_memory().unwrap());
        let kind = settings.stored_kind();
        let id = db::insert_account(&state.conn(), "old@example.test", "", kind, settings).unwrap();
        db::upsert_folder(&state.conn(), id, "Sent", "Sent", "sent").unwrap();
        let raw = b"Subject: Old\r\n\r\nHello";
        db::queue_outgoing(&state.conn(), id, raw, "old@example.test", &[], "", "Old", 0).unwrap();
        let (owner, item) = due_deliveries(&state).await.unwrap().pop().unwrap();

        // The account changes while SMTP is delivering the old message.
        db::delete_account(&state.conn(), id).unwrap();
        crate::sessions::retire_account(&state, &crate::calendar::Runtime::default(), id).await;
        assert_eq!(db::insert_account(&state.conn(), "new@example.test", "", kind, settings).unwrap(), id);
        db::upsert_folder(&state.conn(), id, "Sent", "Sent", "sent").unwrap();
        (state, owner, item)
    }

    #[tokio::test]
    async fn a_sent_copy_cannot_land_in_a_replacement_account() {
        use crate::model::{Security, ServerSettings};
        let settings = AccountSettings {
            pop3: Some(ServerSettings {
                host: "pop.example.test".into(), port: 995, security: Security::Tls,
                username: "sam".into(), trusted_certificate: None,
            }),
            ..Default::default()
        };
        let (state, owner, mut item) = replaced_while_sending(&settings).await;
        after_delivery_for(&state, &mut item, &settings, &owner).await.unwrap();
        let copies: i64 = state.conn().query_row("SELECT count(*) FROM messages", [], |row| row.get(0)).unwrap();
        assert_eq!(copies, 0, "the replacement account received the old message");
    }

    #[tokio::test]
    async fn a_sent_copy_cannot_append_to_a_replacement_session() {
        let (state, owner, item) = replaced_while_sending(&AccountSettings::default()).await;
        let (session, heard) = crate::server_search::tests::server(1..=1).await;
        state.interactive.lock().await.insert(owner.id, session);

        let result = save_sent_copy(&state, &owner, "Sent", &item.raw).await;
        assert!(!heard.lock().unwrap().iter().any(|cmd| cmd.starts_with("APPEND")));
        assert!(result.is_err());
        assert!(state.interactive.lock().await.contains_key(&owner.id));
    }
}

#[cfg(test)]
#[tokio::test]
async fn reliability_sent_copy_without_destination_needs_filing() {
    let state = AppState::new(crate::store::open_in_memory().unwrap());
    state.conn().execute("INSERT INTO accounts(id,address,kind) VALUES(1,'a@example.test','imap')", []).unwrap();
    db::queue_outgoing(&state.conn(),1,b"sent","a@example.test",&[],"","",0).unwrap();
    let (owner, mut item) = due_deliveries(&state).await.unwrap().pop().unwrap();
    assert!(after_delivery_for(&state,&mut item,&Default::default(),&owner).await.unwrap().is_some());
}

#[cfg(test)]
#[tokio::test]
async fn delivery_sent_message_is_removed_after_a_brief_write_failure() {
    let state = AppState::new(crate::store::open_in_memory().unwrap());
    state.conn().execute("INSERT INTO accounts(id,address,kind) VALUES(1,'a@example.test','imap')", []).unwrap();
    db::queue_outgoing(&state.conn(),1,b"sent","a@example.test",&[],"","",0).unwrap();
    let id: i64 = state.conn().query_row("SELECT id FROM outbox", [], |r| r.get(0)).unwrap();
    assert_eq!(db::claim_outgoing(&state.conn(),id).unwrap(), Some(false));
    state.conn().execute("ALTER TABLE outbox RENAME TO outbox_away", []).unwrap();
    let back = async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        state.conn().execute("ALTER TABLE outbox_away RENAME TO outbox", []).unwrap();
    };
    tokio::join!(settle(&state, id, move |conn| db::remove_outgoing(conn,id).map(|_| ())), back);
    let left: i64 = state.conn().query_row("SELECT count(*) FROM outbox", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0, "a sent message stayed marked as sending");
}

#[cfg(test)]
#[tokio::test]
async fn delivery_failed_send_is_released_after_a_brief_write_failure() {
    let state = AppState::new(crate::store::open_in_memory().unwrap());
    state.conn().execute("INSERT INTO accounts(id,address,kind) VALUES(1,'a@example.test','imap')", []).unwrap();
    db::queue_outgoing(&state.conn(),1,b"sent","a@example.test",&[],"","",0).unwrap();
    let id: i64 = state.conn().query_row("SELECT id FROM outbox", [], |r| r.get(0)).unwrap();
    db::claim_outgoing(&state.conn(),id).unwrap();
    state.conn().execute("ALTER TABLE outbox RENAME TO outbox_away", []).unwrap();
    let back = async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        state.conn().execute("ALTER TABLE outbox_away RENAME TO outbox", []).unwrap();
    };
    tokio::join!(settle(&state, id, move |conn| db::fail_outgoing(conn,id,"refused",0)), back);
    let delivery: String = state.conn().query_row("SELECT delivery FROM outbox", [], |r| r.get(0)).unwrap();
    assert_eq!(delivery, "queued", "a failed send stayed marked as sending");
}
