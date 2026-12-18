//! The commands of the AI features. Each one takes its inputs, calls the module that does the
//! work and reports the result; the handler list stays in `lib.rs`.

use serde::Serialize;
use tauri::State;

use super::answer::{Answer, Hidden, Told};
use super::memory::{
    change_notes, dismiss_note, keep_note, pending_notes, undo_memory, Remembered, ABOUT_YOU,
};
use super::prompts::{prepare, Request};
use super::question::{self, Earlier, Question};
use super::run::{self, Line};
use super::service::{self, keep_secret, secret, Config, KEY_ENTRY};
use crate::db;
use crate::error::{Error, Result};
use crate::events::Events;
use crate::model::{AiRequest, ContactNotes};
use crate::state::AppState;

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiStatus")
)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// True once a server and a model are entered.
    configured: bool,
    host: String,
    has_key: bool,
}

#[tauri::command]
pub async fn ai_status(state: State<'_, AppState>) -> Result<Status> {
    let config = state.read(Config::load).await?;
    Ok(Status {
        configured: config.entered(),
        host: config.host(),
        has_key: secret(KEY_ENTRY).await?.is_some(),
    })
}

/// Keep the server's key in the system keyring. An empty key removes it.
#[tauri::command]
pub async fn ai_set_key(key: String) -> Result<()> {
    keep_secret(KEY_ENTRY, key).await
}

/// Whether a saved provider that is not in use has a key.
#[tauri::command]
pub async fn ai_provider_has_key(id: String) -> Result<bool> {
    Ok(secret(&service::provider_entry(&id)?).await?.is_some())
}

/// Keep the key of a saved provider that is not in use. An empty key removes it.
#[tauri::command]
pub async fn ai_set_provider_key(id: String, key: String) -> Result<()> {
    keep_secret(&service::provider_entry(&id)?, key).await
}

/// Move the key in use to the provider `from`, and the key of `to` into use.
#[tauri::command]
pub async fn ai_switch_key(from: String, to: String) -> Result<()> {
    service::switch_key(&from, &to).await
}

#[tauri::command]
pub async fn ai_test(state: State<'_, AppState>) -> Result<String> {
    service::ping(&state).await
}

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiPreview")
)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    host: String,
    /// The fixed instruction that goes with every request of this kind.
    instruction: String,
    /// The text built from mail, which the user may change before it is sent.
    text: String,
    /// What each placeholder in the text stands for. It never leaves this computer.
    hidden: Vec<Hidden>,
    /// Why nothing would be sent.
    held: Option<String>,
}

/// Tells the interface what the model does, and which request waits for the user.
fn telling<'a>(events: &'a Events) -> impl Fn(Told) + Sync + 'a {
    |told| match told {
        Told::Step(step) => events.ai_step(step),
        Told::Review(review) => events.ai_review(review),
        Told::Live(live) => events.ai_live(live),
    }
}

/// Ask a question about the mail, which the model answers with the tools. What it does is told by
/// the events "ai-step" and "ai-review"; a request that is to be looked at waits for `ai_allow`.
#[tauri::command]
pub async fn ai_ask(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    question: String,
    message_id: Option<i64>,
    earlier: Vec<Earlier>,
    token: String,
    resume: Option<String>,
    persist: Option<bool>,
) -> std::result::Result<Answer, serde_json::Value> {
    if token.is_empty() { return Err(serde_json::Value::String("A question needs a request ID.".into())) }
    let events = Events::new(&app);
    let tell = telling(&events);
    let stop = state.ai_calls.start(Some(token.clone()));
    let line = Line::open(&state, stop).await.map_err(|e| serde_json::Value::String(e.0))?.telling(&tell).persisting(persist.unwrap_or(false));
    let asked = Question { question, message_id, earlier };
    question::ask(&line, asked, &events, resume).await.map_err(|error| {
        if state.ai_calls.paused.contains(&token) {
            serde_json::json!({ "message": error.0, "resumable": true })
        } else {
            serde_json::Value::String(error.0)
        }
    })
}

/// Let the requests of a question go, up to the one with this number; without one, all of them.
#[tauri::command]
pub fn ai_allow(state: State<'_, AppState>, token: String, up_to: Option<i64>) {
    state.ai_calls.allow(&token, up_to);
}

/// Answer just the visible scan prompt. Skipping continues the report.
#[tauri::command]
pub fn ai_scan_decide(state: State<'_, AppState>, token: String, number: i64, approve: bool) {
    state.ai_calls.decide_scan(&token, number, approve);
}

/// End the request that was started with this token. Discard any saved progress too.
#[tauri::command]
pub async fn ai_stop(state: State<'_, AppState>, token: String) -> Result<()> {
    state.ai_calls.stop(&token);
    super::resume::discard(&state, token).await
}

#[tauri::command]
pub async fn ai_paused(state: State<'_, AppState>) -> Result<Vec<super::resume::Paused>> {
    super::resume::list(&state).await
}

/// What a request would send, without sending or listing it.
#[tauri::command]
pub async fn ai_preview(state: State<'_, AppState>, request: Request) -> Result<Preview> {
    let host = state.read(Config::load).await?.host();
    let prepared = state.read(move |conn| prepare(conn, &request)).await?;
    Ok(Preview {
        host,
        instruction: prepared.system,
        text: prepared.user,
        hidden: Hidden::list(&prepared.mask),
        held: prepared.held,
    })
}

#[tauri::command]
pub async fn ai_pending_notes(state: State<'_, AppState>) -> Result<Vec<Remembered>> {
    state.read(pending_notes).await
}

#[tauri::command]
pub async fn ai_keep_note(state: State<'_, AppState>, about: String, note: String) -> Result<()> {
    state.write(move |conn| keep_note(conn, &about, &note)).await
}

#[tauri::command]
pub async fn ai_dismiss_note(state: State<'_, AppState>, about: String, note: String) -> Result<()> {
    state.write(move |conn| dismiss_note(conn, &about, &note)).await
}

#[tauri::command]
pub async fn ai_undo_memory(state: State<'_, AppState>) -> Result<bool> {
    state.write(|conn| undo_memory(conn)).await
}

/// Send a request to the model and list it. A request the rules hold back is listed too, and
/// nothing is sent. `edited` is the text as the user changed it in the preview. A reply that looks
/// facts up tells what it does as a question does, and its later requests wait for `ai_allow` too.
#[tauri::command]
pub async fn ai_run(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    request: Request,
    edited: Option<String>,
    token: Option<String>,
) -> Result<Answer> {
    run::run(&state, &request, edited.as_deref(), token, &telling(&Events::new(&app))).await
}

/// The summary already made for a message, so opening it again sends nothing.
#[tauri::command]
pub async fn ai_summary(state: State<'_, AppState>, message_id: i64) -> Result<Option<Answer>> {
    Ok(
        state.read(move |conn| db::ai_summary(conn, message_id)).await?.map(|(text, request_id)| Answer {
            text,
            request_id,
            ..Default::default()
        }),
    )
}

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiRequests")
)]
#[serde(rename_all = "camelCase")]
pub struct Requests {
    sent: i64,
    held: i64,
    list: Vec<AiRequest>,
}

/// The list of requests of the last 30 days, newest first.
#[tauri::command]
pub async fn ai_requests(state: State<'_, AppState>, limit: u32) -> Result<Requests> {
    let listing = state.read(move |conn| {
        let (sent, held) = db::ai_request_counts(conn)?;
        Ok(Requests { sent, held, list: db::ai_requests(conn, limit.min(500))? })
    });
    listing.await
}

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiSent")
)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    request: AiRequest,
    text: String,
}

/// Replace what is remembered about an address, or about the user themself (`ABOUT_YOU`); with none, it is forgotten.
#[tauri::command]
pub async fn set_contact_notes(
    state: State<'_, AppState>,
    address: String,
    notes: Vec<String>,
) -> Result<()> {
    if !address.contains('@') && address != ABOUT_YOU {
        return Err(Error("Choose a contact by their address.".into()));
    }
    state.write(move |conn| change_notes(conn, &address, &notes)).await
}

/// Everything in the memory: each address with its notes, and the user's own under `ABOUT_YOU`.
#[tauri::command]
pub async fn contacts_with_notes(state: State<'_, AppState>) -> Result<Vec<ContactNotes>> {
    state.read(db::contacts_with_notes).await
}

/// One request with the text of it that left this computer (without the app's fixed instruction).
#[tauri::command]
pub async fn ai_request(state: State<'_, AppState>, id: i64) -> Result<Option<Sent>> {
    Ok(state.read(move |conn| db::ai_request_text(conn, id)).await?.map(|(request, text)| Sent { request, text }))
}

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiSuggestion")
)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    html: String,
    request_id: i64,
}

/// The reply suggested for a message, once written (Auto-Drafts). It is kept on this computer only.
#[tauri::command]
pub async fn ai_suggestion(state: State<'_, AppState>, message_id: i64) -> Result<Option<Suggestion>> {
    let kept = state.read(move |conn| super::suggest::shown_suggestion(conn, message_id)).await?;
    Ok(kept.map(|(html, request_id)| Suggestion { html, request_id }))
}

/// Forget the reply suggested for a message.
#[tauri::command]
pub async fn discard_ai_suggestion(state: State<'_, AppState>, message_id: i64) -> Result<()> {
    state.write(move |conn| db::discard_ai_suggestion(conn, message_id)).await
}
