//! "Send to": the preview of what would be posted, and posting it.

use tauri::State;

mod place;
use place as send_to;

use crate::error::{Error, Result};
use crate::state::AppState;

/// Exactly what would be sent to place `place` (its index in "send_to_places").
#[tauri::command]
pub async fn send_to_preview(state: State<'_, AppState>, message_id: i64, include_text: bool) -> Result<String> {
    state.read(move |conn| send_to::payload(conn, message_id, include_text)).await
}

#[tauri::command]
pub async fn send_to(state: State<'_, AppState>, message_id: i64, place: usize, include_text: bool) -> Result<()> {
    let (places, body) = state.read(move |conn| Ok((send_to::places(conn)?, send_to::payload(conn, message_id, include_text)?))).await?;
    let target = places.get(place).ok_or(Error("That place is no longer in Settings.".into()))?;
    send_to::post(&target.url, body).await
}
