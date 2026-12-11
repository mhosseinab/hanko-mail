//! The commands that list folders and change what the sidebar shows. What is read and written
//! lives in `db/`; waking a sync and telling the window go through the helpers named here.

use tauri::{AppHandle, State};

use crate::db;
use crate::error::Result;
use crate::events::Events;
use crate::model::Folder;
use crate::state::AppState;
use crate::sync_loop::wake_account;

#[tauri::command]
pub fn list_folders(state: State<'_, AppState>) -> Result<Vec<Folder>> {
    db::list_folders(&state.conn())
}

/// Mark every message of a folder as read; -1 means the inboxes of all accounts.
#[tauri::command]
pub fn mark_folder_read(app: AppHandle, state: State<'_, AppState>, folder_id: i64) -> Result<()> {
    let accounts = db::mark_folder_read(&state.conn(), folder_id)?;
    for account in accounts {
        wake_account(&state, account);
    }
    Events::new(&app).mail_changed(0);
    Ok(())
}

/// Show a folder under Favorites, or stop showing it there.
#[tauri::command]
pub fn set_favorite(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_id: i64,
    favorite: bool,
) -> Result<()> {
    db::set_favorite(&state.conn(), folder_id, favorite)?;
    Events::new(&app).mail_changed(0);
    Ok(())
}
