//! Deadlines on messages: set, cleared and listed. The outbox worker announces them (outbox.rs).

use tauri::{AppHandle, State};

use crate::db::{self, Deadline};
use crate::error::Result;
use crate::events::Events;
use crate::state::AppState;

/// Set the deadline of these messages, or (`at` null) clear it.
#[tauri::command]
pub async fn set_deadline(app: AppHandle, state: State<'_, AppState>, ids: Vec<i64>, at: Option<i64>) -> Result<()> {
    state.write(move |conn| db::set_deadline(conn, &ids, at)).await?;
    Events::new(&app).mail_changed(0);
    Ok(())
}

#[tauri::command]
pub async fn list_deadlines(state: State<'_, AppState>) -> Result<Vec<Deadline>> {
    state.read(db::list_deadlines).await
}
