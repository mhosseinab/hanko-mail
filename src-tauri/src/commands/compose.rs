//! The commands for writing mail: drafts, sending, taking a send back and the outbox list.
//! Sending only queues the message; `outbox::outbox_worker` delivers it.

use std::time::Duration;

use tauri::{AppHandle, State};

use crate::attachments::fetch_raw;
use crate::db;
use crate::error::{Error, Result};
use crate::events::Events;
use crate::model::*;
use crate::state::AppState;
use crate::sync_loop::{wake_account, wake_later};
use crate::store::durable;
use crate::{now, parse, smtp};

/// How long after the last change a draft is uploaded to the server.
const DRAFT_UPLOAD_AFTER: i64 = 5;

/// Save a draft here at once, and on the server shortly after.
/// `message_id` is given when the draft continues one that is already on the server.
#[tauri::command]
pub async fn save_draft(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<i64>,
    account_id: i64,
    content: String,
    message_id: Option<String>,
) -> Result<i64> {
    let saving = state.write(move |conn| {
        let message_id = match message_id.filter(|m| !m.trim().is_empty()) {
            Some(existing) => existing.trim_matches(['<', '>']).to_string(),
            None => new_message_id(&db::account_identity(conn, account_id)?.0)?,
        };
        let saved = durable(conn, |conn| db::save_draft(conn, id, account_id, &content, &message_id, now()))?;
        db::queue_draft_upload(conn, account_id, saved, now() + DRAFT_UPLOAD_AFTER)?;
        Ok(saved)
    });
    let saved = saving.await?;
    wake_later(
        &app,
        vec![account_id],
        Duration::from_secs(DRAFT_UPLOAD_AFTER as u64 + 1),
    );
    Ok(saved)
}

fn new_message_id(address: &str) -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| Error(format!("No random numbers available: {e}")))?;
    Ok(format!(
        "{}@{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        address.rsplit('@').next().unwrap_or("hankomail.local")
    ))
}

#[tauri::command]
pub async fn list_drafts(state: State<'_, AppState>) -> Result<Vec<LocalDraft>> {
    state.read(db::list_drafts).await
}

/// Delete a draft here and on the server (when it is sent or discarded).
#[tauri::command]
pub async fn delete_draft(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<()> {
    if let Some(account_id) = state.write(move |conn| db::delete_draft(conn, id)).await? {
        wake_account(&state, account_id);
        Events::new(&app).mail_changed(account_id);
    }
    Ok(())
}

/// The type and bytes of a `data:image/...;base64,` URL. Only common picture types are accepted.
pub(crate) fn decode_image(data_url: &str) -> Result<(String, Vec<u8>)> {
    use base64::Engine;
    let bad = || Error("The picture must be a PNG, JPEG or GIF image.".into());
    let (kind, data) = data_url
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(";base64,"))
        .ok_or_else(bad)?;
    if !["image/png", "image/jpeg", "image/gif"].contains(&kind) {
        return Err(bad());
    }
    Ok((
        kind.to_string(),
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|_| bad())?,
    ))
}

/// Build the message and put it in the outbox. It leaves at `send_at`,
/// which is a few seconds ahead for "undo send" or later for "send later".
#[tauri::command]
pub async fn send_message(state: State<'_, AppState>, draft: OutgoingDraft, follow_up: Option<i64>) -> Result<i64> {
    let account_id = draft.account_id;
    let (address, display_name, _) = state.read(move |conn| db::account_identity(conn, account_id)).await?;
    let mut files = Vec::new();
    for path in &draft.attachments {
        let chosen = path.clone();
        if !state.read(move |conn| db::was_picked(conn, &chosen)).await? {
            return Err(Error(format!(
                "{path} was not chosen with \"Attach\". Remove it and attach it again."
            )));
        }
        let name = std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("attachment")
            .to_string();
        let data = tokio::fs::read(path)
            .await
            .map_err(|e| Error(format!("Could not read {name}: {e}")))?;
        files.push(smtp::FilePart {
            mime_type: smtp::mime_for(&name).to_string(),
            name,
            data,
        });
    }
    // Forwarding: the original's attachments are read from the stored message, not from disk.
    if let Some(forwarded) = &draft.forwarded {
        if !forwarded.indexes.is_empty() {
            let raw = fetch_raw(&state, forwarded.message_id).await?;
            for index in &forwarded.indexes {
                let (name, mime_type, data) = parse::attachment_part(&raw, *index).ok_or(Error(
                    "An attachment of the forwarded message could not be read.".into(),
                ))?;
                files.push(smtp::FilePart {
                    name,
                    mime_type,
                    data,
                });
            }
        }
    }
    let mut inline = Vec::new();
    for image in &draft.inline_images {
        let (mime_type, data) = decode_image(&image.data_url)?;
        inline.push(smtp::FilePart {
            name: image.cid.clone(),
            mime_type,
            data,
        });
    }
    let built = smtp::build(&smtp::Outgoing {
        from_name: display_name,
        from_address: address,
        to: draft.to.clone(),
        cc: draft.cc,
        bcc: draft.bcc,
        subject: draft.subject.clone(),
        html: draft.html,
        in_reply_to: draft.in_reply_to,
        references: draft.references,
        files,
        inline,
        ..Default::default()
    })?;
    let id = state.write(move |conn| queue(conn, account_id, &built, &draft.to, &draft.subject, draft.send_at, follow_up)).await?;
    state.outbox_wake.notify_one();
    Ok(id)
}

/// Queue a message and, in the same write, the "remind me if no reply" set on it: the worker may
/// send it the moment it is queued.
fn queue(conn: &mut rusqlite::Connection, account: i64, built: &smtp::Built, to: &str, subject: &str, send_at: i64, follow_up: Option<i64>) -> Result<i64> {
    let id = db::queue_outgoing(conn, account, &built.raw, &built.mail_from, &built.recipients, to, subject, send_at)?;
    if let (Some(at), Some(message_id)) = (follow_up, parse::parse_header(&built.raw).message_id) {
        db::set_follow_up(conn, account, &message_id, subject, Some(at))?;
    }
    Ok(id)
}

/// Take a message back out of the outbox, with its reminder. False when it has already been sent.
#[tauri::command]
pub async fn cancel_send(state: State<'_, AppState>, id: i64) -> Result<bool> {
    state.write(move |conn| db::take_back_outgoing(conn, id)).await
}

/// Send a queued or failed message now (E9). False when it has already left.
#[tauri::command]
pub async fn send_now(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<bool> {
    let queued = state.write(move |conn| db::send_outgoing_now(conn, id, now())).await?;
    if queued {
        state.outbox_wake.notify_one();
        Events::new(&app).outbox_changed(id);
    }
    Ok(queued)
}

#[tauri::command]
pub async fn list_outbox(state: State<'_, AppState>) -> Result<Vec<OutboxItem>> {
    state.read(db::list_outbox).await
}

#[cfg(test)]
mod tests {
    use super::{decode_image, queue};

    #[test]
    fn a_reminder_is_stored_with_the_message_it_follows() {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap')", []).unwrap();
        let built = crate::smtp::Built { raw: b"Message-ID: <q1@work.example>\r\nSubject: Sign-off\r\n\r\nHi".to_vec(), mail_from: "ann@work.example".into(), recipients: vec!["ben@x.example".into()] };
        let id = queue(&mut conn, 1, &built, "ben@x.example", "Sign-off", 0, Some(500)).unwrap();
        // The message may leave at once: the reminder must not depend on it still being queued.
        crate::db::remove_outgoing(&conn, id).unwrap();
        assert_eq!(conn.query_row("SELECT message_id, due_at FROM follow_ups", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).unwrap(), ("q1@work.example".into(), 500));
    }

    #[test]
    fn a_picture_url_gives_its_type_and_bytes() {
        let (kind, bytes) = decode_image("data:image/png;base64,aGVsbG8=").unwrap();
        assert_eq!(
            (kind.as_str(), bytes.as_slice()),
            ("image/png", &b"hello"[..])
        );
        assert_eq!(
            decode_image("data:image/jpeg;base64,aGk=").unwrap().0,
            "image/jpeg"
        );
        assert_eq!(
            decode_image("data:image/gif;base64,aGk=").unwrap().0,
            "image/gif"
        );
        // Nothing to decode is still a picture of no bytes.
        assert_eq!(decode_image("data:image/png;base64,").unwrap().1, b"");
    }

    #[test]
    fn only_png_jpeg_and_gif_pictures_are_accepted() {
        let message = "The picture must be a PNG, JPEG or GIF image.";
        for bad in [
            "data:image/svg+xml;base64,aGk=",
            "data:image/webp;base64,aGk=",
            "data:text/html;base64,aGk=",
            "data:IMAGE/PNG;base64,aGk=",
            "data:image/png,aGk=",
            "data:image/png;charset=x;base64,aGk=",
            "image/png;base64,aGk=",
            "https://example.com/a.png",
            "aGk=",
            "",
            // Not valid base64: bad characters, and the wrong padding.
            "data:image/png;base64,!!!!",
            "data:image/png;base64,aGk",
            "data:image/png;base64,aGk=\n",
        ] {
            let error = decode_image(bad).unwrap_err();
            assert_eq!(error.0, message, "{bad:?}");
        }
    }
}
