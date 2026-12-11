//! The signature and contact-suggestion commands.

use tauri::State;

use crate::commands::compose::decode_image;
use crate::error::{Error, Result};
use crate::model::*;
use crate::state::AppState;
use crate::{db, parse, smtp};

#[tauri::command]
pub fn list_signatures(state: State<'_, AppState>) -> Result<Vec<Signature>> {
    db::list_signatures(&state.conn())
}

#[tauri::command]
pub fn save_signature(state: State<'_, AppState>, signature: Signature) -> Result<i64> {
    if signature.name.trim().is_empty() {
        return Err(Error("Give the signature a name.".into()));
    }
    let layout = if ["left", "above", "below"].contains(&signature.layout.as_str())
        && !signature.image.is_empty()
    {
        signature.layout.clone()
    } else {
        "text".into()
    };
    if !signature.image.is_empty() {
        decode_image(&signature.image)?;
        if signature.image.len() > 400_000 {
            return Err(Error(
                "The picture is too large. Choose a smaller one.".into(),
            ));
        }
    }
    let clean = Signature {
        html: parse::sanitize_html(&signature.html),
        layout,
        ..signature
    };
    db::save_signature(&state.conn(), &clean, &smtp::plain_from_html(&clean.html))
}

#[tauri::command]
pub fn delete_signature(state: State<'_, AppState>, id: i64) -> Result<()> {
    db::delete_signature(&state.conn(), id)
}

#[tauri::command]
pub fn signature_defaults(state: State<'_, AppState>) -> Result<Vec<SignatureDefaults>> {
    db::signature_defaults(&state.conn())
}

#[tauri::command]
pub fn set_signature_defaults(
    state: State<'_, AppState>,
    defaults: SignatureDefaults,
) -> Result<()> {
    db::set_signature_defaults(&state.conn(), &defaults)
}

#[tauri::command]
pub fn suggest_contacts(state: State<'_, AppState>, typed: String) -> Result<Vec<Contact>> {
    db::suggest_contacts(&state.conn(), &typed, 8)
}
