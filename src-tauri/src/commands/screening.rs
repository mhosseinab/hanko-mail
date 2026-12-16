//! Gatekeeper: screening first-time senders on and off, allowing one, and the Screener's count.

use tauri::{AppHandle, State};

use crate::db;
use crate::error::Result;
use crate::events::Events;
use crate::state::AppState;

#[tauri::command]
pub async fn set_screening(app: AppHandle, state: State<'_, AppState>, on: bool) -> Result<()> {
    state.write(move |conn| if on { db::start_screening(conn) } else { db::stop_screening(conn) }).await?;
    Events::new(&app).mail_changed(0);
    Ok(())
}

/// Let this person reach the inbox; their waiting mail moves in.
#[tauri::command]
pub async fn allow_sender(app: AppHandle, state: State<'_, AppState>, address: String) -> Result<()> {
    state.write(move |conn| db::allow_senders(conn, &[address])).await?;
    Events::new(&app).mail_changed(0);
    Ok(())
}

/// How many people wait in the Screener.
#[tauri::command]
pub async fn screened_senders(state: State<'_, AppState>) -> Result<i64> {
    state.read(db::screened_senders).await
}
