//! The commands that read and write a setting by its key. The interface owns some keys
//! (the engine never reads them), so these stay generic; the value check is the database's.

use tauri::{AppHandle, State};

use crate::error::{Error, Result};
use crate::state::AppState;
use crate::{autostart, db, settings};

#[tauri::command]
pub fn get_setting(state: State<'_, AppState>, key: String) -> Result<Option<String>> {
    settings::stored(&state.conn(), &key)
}

#[tauri::command]
pub fn set_setting(
    app: AppHandle,
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> Result<()> {
    if !db::setting_allowed(&key, &value) {
        return Err(Error(format!("{value} is not a choice for {key}.")));
    }
    settings::store(&state.conn(), &key, &value)?;
    if key == "start_at_login" {
        autostart::apply(&app, value != "off");
    }
    Ok(())
}
