//! The mail-rule commands.

use tauri::State;

use crate::error::{Error, Result};
use crate::state::AppState;
use crate::{db, rules};

#[tauri::command]
pub async fn list_rules(state: State<'_, AppState>) -> Result<Vec<rules::Rule>> {
    state.read(db::list_rules).await
}

#[tauri::command]
pub async fn save_rule(state: State<'_, AppState>, rule: rules::Rule) -> Result<i64> {
    if rule.name.trim().is_empty() {
        return Err(Error("Give the rule a name.".into()));
    }
    if rule.from_contains.trim().is_empty() && rule.subject_contains.trim().is_empty() {
        return Err(Error("Add a sender or a subject to match.".into()));
    }
    state.write(move |conn| db::save_rule(conn, &rule)).await
}

#[tauri::command]
pub async fn delete_rule(state: State<'_, AppState>, id: i64) -> Result<()> {
    state.write(move |conn| db::delete_rule(conn, id)).await
}
