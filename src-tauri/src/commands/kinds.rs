//! Which messages are newsletters, notifications or from people (the Other tab's groups).

use tauri::State;

use crate::db::{self, MessageKind};
use crate::error::Result;
use crate::state::AppState;

#[tauri::command]
pub async fn message_kinds(state: State<'_, AppState>, ids: Vec<i64>) -> Result<Vec<MessageKind>> {
    state.read(move |conn| db::message_kinds(conn, &ids)).await
}
