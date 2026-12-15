//! The signature and contact-suggestion commands.

use tauri::State;

use crate::commands::compose::decode_image;
use crate::error::{Error, Result};
use crate::model::*;
use crate::state::AppState;
use crate::{db, parse, smtp};

#[tauri::command]
pub async fn list_signatures(state: State<'_, AppState>) -> Result<Vec<Signature>> {
    state.read(db::list_signatures).await
}

#[tauri::command]
pub async fn save_signature(state: State<'_, AppState>, signature: Signature) -> Result<i64> {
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
    state.write(move |conn| db::save_signature(conn, &clean, &smtp::plain_from_html(&clean.html))).await
}

#[tauri::command]
pub async fn delete_signature(state: State<'_, AppState>, id: i64) -> Result<()> {
    state.write(move |conn| db::delete_signature(conn, id)).await
}

#[tauri::command]
pub async fn signature_defaults(state: State<'_, AppState>) -> Result<Vec<SignatureDefaults>> {
    state.read(db::signature_defaults).await
}

#[tauri::command]
pub async fn set_signature_defaults(
    state: State<'_, AppState>,
    defaults: SignatureDefaults,
) -> Result<()> {
    state.write(move |conn| db::set_signature_defaults(conn, &defaults)).await
}

#[tauri::command]
pub async fn suggest_contacts(state: State<'_, AppState>, typed: String) -> Result<Vec<Contact>> {
    state.read(move |conn| db::suggest_contacts(conn, &typed, 8)).await
}
