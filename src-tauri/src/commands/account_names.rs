//! The two names of an account: the one the app shows, and the one recipients see.

use tauri::{AppHandle, State};

use crate::db;
use crate::error::Result;
use crate::events::Events;
use crate::state::AppState;

/// Name the account in the app; a blank name goes back to its provider or address.
#[tauri::command]
pub fn rename_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<()> {
    db::rename_account(&state.conn(), id, &name)?;
    Events::new(&app).mail_changed(id);
    Ok(())
}

/// Set the name recipients see on mail sent from the account.
#[tauri::command]
pub fn set_sender_name(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<()> {
    db::set_sender_name(&state.conn(), id, &name)?;
    Events::new(&app).mail_changed(id);
    Ok(())
}
