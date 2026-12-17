//! The commands that read and write a setting by its key. The interface owns some keys
//! (the engine never reads them), so these stay generic; the value check is the database's.

use tauri::{AppHandle, State};

use crate::error::{Error, Result};
use crate::events::Events;
use crate::extract::backfill;
use crate::state::AppState;
use crate::{autostart, db, settings};

#[tauri::command]
pub async fn get_setting(state: State<'_, AppState>, key: String) -> Result<Option<String>> {
    state.read(move |conn| settings::stored(conn, &key)).await
}

#[tauri::command]
pub async fn set_setting(
    app: AppHandle,
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> Result<()> {
    if !db::setting_allowed(&key, &value) {
        return Err(Error(format!("{value} is not a choice for {key}.")));
    }
    super::send_to::check_setting(&key, &value)?;
    let (changed, chosen) = (key.clone(), value.clone());
    state.write(move |conn| settings::store(conn, &changed, &chosen)).await?;
    if key == settings::CLOSE_TO_TRAY {
        state.close_to_tray.store(value != "off", std::sync::atomic::Ordering::Relaxed);
    }
    if key == "start_at_login" {
        autostart::apply(&app, value != "off");
    }
    if key.starts_with("files_older") {
        let (files, events) = (state.files.clone(), Events::new(&app));
        let telling = state.read_in_turns(move |db| {
            backfill::tell(db, &files, &events);
            Ok(())
        });
        telling.await?;
        state.wakers.lock().unwrap().values().for_each(|wake| wake.notify_one());
    }
    Ok(())
}
