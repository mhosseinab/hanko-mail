//! Follow-up reminders: "remind me if nobody replies". Set on a message waiting in the outbox
//! (from the composer) or on one already sent; the outbox worker fires them (outbox.rs).

use tauri::{AppHandle, State};

use crate::db::{self, FollowUp};
use crate::error::{Error, Result};
use crate::events::Events;
use crate::parse;
use crate::state::AppState;

/// Remind about a message still in the outbox, by the Message-ID it will be sent with.
#[tauri::command]
pub async fn follow_up_outgoing(state: State<'_, AppState>, outbox_id: i64, at: i64) -> Result<()> {
    let (account, raw) = state.read(move |conn| db::outgoing_raw(conn, outbox_id)).await?.ok_or(Error("The message has already left the outbox.".into()))?;
    let header = parse::parse_header(&raw);
    let id = header.message_id.ok_or(Error("The message has no Message-ID.".into()))?;
    state.write(move |conn| db::set_follow_up(conn, account, &id, &header.subject, Some(at))).await
}

/// Remind about a sent message, or (`at` null) stop reminding.
#[tauri::command]
pub async fn set_follow_up(app: AppHandle, state: State<'_, AppState>, id: i64, at: Option<i64>) -> Result<()> {
    let (account, message_id, subject) = state.read(move |conn| db::message_key(conn, id)).await?.ok_or(Error("This message has no Message-ID to follow up.".into()))?;
    state.write(move |conn| db::set_follow_up(conn, account, &message_id, &subject, at)).await?;
    Events::new(&app).mail_changed(account);
    Ok(())
}

#[tauri::command]
pub async fn follow_up_of(state: State<'_, AppState>, id: i64) -> Result<Option<FollowUp>> {
    state.read(move |conn| db::follow_up_of(conn, id)).await
}

/// How many sent messages are past their reminder with no reply.
#[tauri::command]
pub async fn follow_ups_waiting(state: State<'_, AppState>) -> Result<i64> {
    state.read(db::fired_follow_ups).await
}
