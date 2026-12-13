//! The commands of search by meaning, in the settings.

use tauri::State;

use crate::error::Result;
use crate::meaning::{self, Choice, Estimate, ModelOnOffer, SavedServer, Status, Tested};
use crate::state::AppState;

#[tauri::command]
pub async fn meaning_status(state: State<'_, AppState>) -> Result<Status> {
    meaning::status(&state).await
}

#[tauri::command]
pub async fn meaning_models(state: State<'_, AppState>) -> Result<Vec<ModelOnOffer>> {
    Ok(meaning::models(&state))
}

#[tauri::command]
pub async fn meaning_server(state: State<'_, AppState>) -> Result<Option<SavedServer>> {
    meaning::saved_server(&state).await
}

/// Ask a server for the vector of a made-up sentence. A null key means the saved one.
#[tauri::command]
pub async fn meaning_test_server(state: State<'_, AppState>, address: String, model: String, key: Option<String>) -> Result<Tested> {
    meaning::test_server(&state, &address, &model, key).await
}

#[tauri::command]
pub async fn meaning_server_estimate(state: State<'_, AppState>) -> Result<Estimate> {
    meaning::estimate(&state).await
}

#[tauri::command]
pub async fn meaning_choose(state: State<'_, AppState>, choice: Choice) -> Result<Status> {
    meaning::choose(&state, choice).await
}

#[tauri::command]
pub async fn meaning_on(state: State<'_, AppState>) -> Result<Status> {
    meaning::on(&state).await
}

#[tauri::command]
pub async fn meaning_off(state: State<'_, AppState>) -> Result<Status> {
    meaning::off(&state).await
}

#[tauri::command]
pub async fn meaning_reset(state: State<'_, AppState>) -> Result<Status> {
    meaning::reset(&state).await
}

#[tauri::command]
pub async fn meaning_remove(state: State<'_, AppState>) -> Result<Status> {
    meaning::remove(&state).await
}

/// Give up a change of model and keep the old one, or stop the first download.
#[tauri::command]
pub async fn meaning_cancel_download(state: State<'_, AppState>) -> Result<Status> {
    meaning::cancel_change(&state).await
}

#[tauri::command]
pub async fn meaning_files_agreed(state: State<'_, AppState>) -> Result<Status> {
    meaning::files_agreed(&state).await
}
