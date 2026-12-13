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
pub async fn send_message(state: State<'_, AppState>, draft: OutgoingDraft) -> Result<i64> {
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
    let queueing = state.write(move |conn| {
        db::queue_outgoing(conn, account_id, &built.raw, &built.mail_from, &built.recipients, &draft.to, &draft.subject, draft.send_at)
    });
    let id = queueing.await?;
    state.outbox_wake.notify_one();
    Ok(id)
}

/// Take a message back out of the outbox. False when it has already been sent.
#[tauri::command]
pub async fn cancel_send(state: State<'_, AppState>, id: i64) -> Result<bool> {
    state.write(move |conn| db::remove_outgoing(conn, id)).await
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
    use super::decode_image;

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
