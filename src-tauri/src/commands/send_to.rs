//! "Send to": the preview of what would be posted, and posting it.

use tauri::State;

mod place;
use place as send_to;
pub use place::check_setting;

use crate::error::Result;
use crate::state::AppState;

/// Exactly what would be sent.
#[tauri::command]
pub async fn send_to_preview(state: State<'_, AppState>, message_id: i64, include_text: bool) -> Result<String> {
    state.read(move |conn| send_to::payload(conn, message_id, include_text)).await
}

/// Post what the preview showed (`shown`) to the place with address `url` in "send_to_places".
#[tauri::command]
pub async fn send_to(state: State<'_, AppState>, message_id: i64, url: String, include_text: bool, shown: String) -> Result<()> {
    let (target, body) = state.read(move |conn| send_to::ready(conn, message_id, &url, include_text, &shown)).await?;
    send_to::post(target, body).await
}
