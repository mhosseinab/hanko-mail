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
pub async fn list_folders(state: State<'_, AppState>) -> Result<Vec<Folder>> {
    state.read(db::list_folders).await
}

/// Mark every message of a folder as read; -1 means the inboxes of all accounts.
#[tauri::command]
pub async fn mark_folder_read(app: AppHandle, state: State<'_, AppState>, folder_id: i64) -> Result<()> {
    let accounts = state.write(move |conn| db::mark_folder_read(conn, folder_id)).await?;
    for account in accounts {
        wake_account(&state, account);
    }
    Events::new(&app).mail_changed(0);
    Ok(())
}

/// Show a folder under Favorites, or stop showing it there.
#[tauri::command]
pub async fn set_favorite(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_id: i64,
    favorite: bool,
) -> Result<()> {
    state.write(move |conn| db::set_favorite(conn, folder_id, favorite)).await?;
    Events::new(&app).mail_changed(0);
    Ok(())
}
