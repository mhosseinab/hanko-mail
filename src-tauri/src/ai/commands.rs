//! The commands of the AI features. Each one takes its inputs, calls the module that does the
//! work and reports the result; the handler list stays in `lib.rs`.

use serde::Serialize;
use tauri::State;

use super::answer::{Answer, Found, Hidden, ReadAll};
use super::memory::{
    change_notes, dismiss_note, keep_note, pending_notes, undo_memory, Remembered, ABOUT_YOU,
};
use super::prompts::{prepare, Request, SearchPlan};
use super::read_all;
use super::run::{self, Line};
use super::select::{look_up, search};
use super::service::{self, keep_secret, secret, Config, KEY_ENTRY};
use crate::db;
use crate::error::{Error, Result};
use crate::events::{AiProgress, Events};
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

#[tauri::command]
pub async fn ai_plan(
    state: State<'_, AppState>,
    question: String,
    earlier: Option<Vec<String>>,
    token: Option<String>,
) -> Result<SearchPlan> {
    let line = Line::open(&state, state.ai_calls.start(token)).await?;
    run::plan(&line, &question, &earlier.unwrap_or_default()).await
}

/// Look for what a plan describes, on this computer. Nothing is sent, except the question to the server
/// the user chose for search by meaning.
#[tauri::command]
pub async fn ai_search(state: State<'_, AppState>, question: String, plan: SearchPlan) -> Result<Found> {
    look_up(&state, &question, &plan, true).await?;
    state.read_in_turns(move |db| search(db, &question, &plan)).await
}

/// What reading every matching message would send, without sending or listing it.
#[tauri::command]
pub async fn ai_read_all_preview(
    state: State<'_, AppState>,
    question: String,
    plan: SearchPlan,
) -> Result<ReadAll> {
    look_up(&state, &question, &plan, true).await?;
    state.read_in_turns(move |db| read_all::preview(db, &question, &plan)).await
}

/// Read exactly the messages `ids`, a few in each request, and answer from all of them.
#[tauri::command]
pub async fn ai_read_all(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    question: String,
    plan: SearchPlan,
    ids: Vec<i64>,
    token: String,
) -> Result<Answer> {
    let line = Line::open(&state, state.ai_calls.start(Some(token.clone()))).await?;
    look_up(&state, &question, &plan, false).await?;
    let events = Events::new(&app);
    let progress = |read, total| events.ai_progress(AiProgress { token: token.clone(), read, total });
    read_all::read_all(&line, &question, &plan, &ids, &progress).await
}

/// End the request that was started with this token. One that has already ended is left alone.
#[tauri::command]
pub fn ai_stop(state: State<'_, AppState>, token: String) {
    state.ai_calls.stop(&token);
}

/// `look_up` for a request that asks a question.
async fn look_up_asked(state: &AppState, request: &Request, again: bool) -> Result<()> {
    match request {
        Request::Ask { question, plan } => look_up(state, question, plan, again).await,
        _ => Ok(()),
    }
}

/// What a request would send, without sending or listing it.
#[tauri::command]
pub async fn ai_preview(state: State<'_, AppState>, request: Request) -> Result<Preview> {
    look_up_asked(&state, &request, true).await?;
    let host = state.read(Config::load).await?.host();
    let preparing = state.read_in_turns(move |db| match &request {
        Request::Ask { question, plan } => Ok(run::first(db.into(), question, plan)?.0),
        _ => prepare(&db::lock(db), &request),
    });
    let prepared = preparing.await?;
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
/// nothing is sent. `edited` is the text as the user changed it in the preview.
#[tauri::command]
pub async fn ai_run(
    state: State<'_, AppState>,
    request: Request,
    edited: Option<String>,
    token: Option<String>,
) -> Result<Answer> {
    look_up_asked(&state, &request, false).await?;
    run::run(&state, &request, edited.as_deref(), token).await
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
