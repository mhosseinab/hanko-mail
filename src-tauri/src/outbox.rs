//! The outbox worker: sends what is due, retries failures with a growing delay, and does the
//! once-a-second housekeeping that shares its loop. Its order of events is part of the contract:
//! "sent copy failed" is separate from "send failed", and "outbox changed" follows either.

use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::commands::messages::remove_old_opened_attachments;
use crate::db;
use crate::error::{Error, Result};
use crate::events::{Events, SendFailed};
use crate::sessions::{account_guard, account_secret, open_session, return_session, take_kept};
use crate::state::AppState;
use crate::{commands, now, smtp};

/// Put a copy of a sent message into the Sent folder. The connection kept from earlier
/// may have been closed by the server while idle, so a failure is tried once more on a new one.
async fn save_sent_copy(state: &AppState, account_id: i64, path: &str, raw: &[u8]) -> Result<()> {
    let check_account = account_guard(state, account_id);
    if let Some(mut session) = take_kept(state, account_id).await? {
        if session
            .append(path, Some("(\\Seen)"), None, raw)
            .await
            .is_ok()
        {
            return_session(state, account_id, session).await;
            return Ok(());
        }
    }
    check_account()?;
    let mut session = open_session(state, account_id).await?;
    session.append(path, Some("(\\Seen)"), None, raw).await?;
    return_session(state, account_id, session).await;
    Ok(())
}

/// Sends one queued message. The answer is a problem with the copy in Sent, if there
/// was one: by then the message itself has gone out.
async fn deliver(state: &AppState, item: &mut db::Queued) -> Result<Option<String>> {
    let (_, settings, secret) = account_secret(state, item.account_id).await?;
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

    // From here on the message is sent; problems below must not cause a second send.
    after_delivery(state, item, &settings).await
}

async fn after_delivery(state: &AppState, item: &mut db::Queued, settings: &crate::model::AccountSettings) -> Result<Option<String>> {
    let (account_id, recipients) = (item.account_id, item.recipients.clone());
    let remembering = state.write(move |conn| {
        for recipient in &recipients {
            let _ = db::remember_contact(conn, "", recipient, 5, now());
        }
        // People you write to may reach your inbox (Gatekeeper).
        let _ = db::allow_senders(conn, &recipients);
        Ok(())
    });
    let _ = remembering.await;
    let sent = match state.read(move |conn| db::folder_by_role(conn, account_id, "sent")).await {
        Ok(folder) => folder,
        Err(e) => return Ok(Some(e.0)),
    };
    // POP3 has no server folders: the copy is kept here.
    if let (Some((folder, _)), true) = (&sent, settings.pop3.is_some()) {
        let (folder, raw) = (*folder, std::mem::take(&mut item.raw));
        let kept = state.write_in_turns(move |db| db::store_sent_copy(db, account_id, folder, &raw, now())).await;
        return Ok(kept.err().map(|e| e.0));
    }
    // Gmail and Outlook file their own copy of sent mail; adding one would duplicate it.
    if let (Some((_, path)), true) = (sent, settings.imap.is_some() && !settings.files_sent_mail())
    {
        if let Err(e) = save_sent_copy(state, item.account_id, &path, &item.raw).await {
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

/// Sends whatever is due in the outbox, retrying failures with a growing delay.
pub async fn outbox_worker(app: AppHandle) {
    let state = app.state::<AppState>();
    loop {
        tokio::select! { _ = tokio::time::sleep(Duration::from_secs(1)) => {}, _ = state.outbox_wake.notified() => {} }
        remove_old_opened_attachments(&app);
        commands::system::look_for_update(&app, false).await;
        if let Ok(accounts) = state.write(|conn| db::wake_snoozed(conn, now())).await {
            for account in accounts {
                Events::new(&app).mail_changed(account);
            }
        }
        if let Ok(fired) = state.write(|conn| db::fire_due_follow_ups(conn, now())).await {
            announce(&app, &state, fired, "No reply yet", "A message you sent is waiting for a reply").await;
        }
        if let Ok(due) = state.write(|conn| db::announce_deadlines(conn, now(), db::notice_time)).await {
            announce(&app, &state, due, "Deadline", "A message with a deadline is due").await;
        }
        let due = match state.read(|conn| db::due_outgoing(conn, now())).await {
            Ok(due) => due,
            Err(_) => continue,
        };
        for mut item in due {
            match deliver(&state, &mut item).await {
                Ok(copy_problem) => {
                    if let Some(error) = copy_problem {
                        eprintln!("Sent, but no copy was saved in Sent: {error}");
                        Events::new(&app).sent_copy_failed(SendFailed {
                            id: item.id,
                            subject: item.subject.clone(),
                            error,
                        });
                    }
                    let _ = state.write(move |conn| db::remove_outgoing(conn, item.id)).await;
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
                    let _ = state.write(move |conn| db::fail_outgoing(conn, item.id, &error, retry_at)).await;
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
}
