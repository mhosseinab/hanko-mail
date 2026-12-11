//! The commands of the AI features. Each one takes its inputs, calls the module that does the
//! work and reports the result; the handler list stays in `lib.rs`.

use serde::Serialize;
use tauri::State;

use super::memory::{
    change_notes, dismiss_note, keep_note, pending_notes, remember, undo_memory, Remembered,
    ABOUT_YOU,
};
use super::prompts::{prepare, Request, SearchPlan};
use super::service::{self, chat, keep_secret, secret, timed, Config, KEY_ENTRY};
use super::text::{read_rewrite, read_written};
use crate::db;
use crate::error::{Error, Result};
use crate::model::{AiRequest, ContactNotes, MessageSummary};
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
    let config = Config::load(&state.conn())?;
    Ok(Status {
        configured: config.complete(),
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

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiHidden")
)]
pub struct Hidden {
    placeholder: String,
    value: String,
}

#[tauri::command]
pub async fn ai_plan(state: State<'_, AppState>, question: String) -> Result<SearchPlan> {
    service::plan(&state, question).await
}

/// What a request would send, without sending or listing it.
#[tauri::command]
pub fn ai_preview(state: State<'_, AppState>, request: Request) -> Result<Preview> {
    let conn = state.conn();
    let prepared = prepare(&conn, &request)?;
    let hidden = prepared
        .mask
        .hidden()
        .iter()
        .map(|(placeholder, value)| Hidden {
            placeholder: placeholder.clone(),
            value: value.clone(),
        })
        .collect();
    Ok(Preview {
        host: Config::load(&conn)?.host(),
        instruction: prepared.system,
        text: prepared.user,
        hidden,
        held: prepared.held,
    })
}

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiAnswer")
)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    text: String,
    /// The subject of a new mail.
    subject: Option<String>,
    /// The entry in the list of requests.
    request_id: i64,
    /// Why nothing was sent.
    held: Option<String>,
    /// The messages an answer is drawn from; "[1]" in the text is the first of them.
    sources: Vec<MessageSummary>,
    /// What was added to the memory with this answer, so the user sees it and can take it back.
    remembered: Vec<Remembered>,
    /// What was dropped from the memory with this answer, because the user's note showed it to be no longer true.
    forgotten: Vec<Remembered>,
    /// How long the model took to answer, in milliseconds. None when nothing was sent now.
    took_ms: Option<i64>,
}

#[tauri::command]
pub fn ai_pending_notes(state: State<'_, AppState>) -> Result<Vec<Remembered>> {
    pending_notes(&state.conn())
}

#[tauri::command]
pub fn ai_keep_note(state: State<'_, AppState>, about: String, note: String) -> Result<()> {
    keep_note(&state.conn(), &about, &note)
}

#[tauri::command]
pub fn ai_dismiss_note(state: State<'_, AppState>, about: String, note: String) -> Result<()> {
    dismiss_note(&state.conn(), &about, &note)
}

#[tauri::command]
pub fn ai_undo_memory(state: State<'_, AppState>) -> Result<bool> {
    undo_memory(&state.conn())
}

/// Send a request to the model and list it. A request the rules hold back is listed too, and
/// nothing is sent. `edited` is the text as the user changed it in the preview.
#[tauri::command]
pub async fn ai_run(
    state: State<'_, AppState>,
    request: Request,
    edited: Option<String>,
) -> Result<Answer> {
    let now = crate::now();
    let (config, prepared) = {
        let conn = state.conn();
        let mut prepared = prepare(&conn, &request)?;
        if let Some(reason) = &prepared.held {
            let listed = AiRequest {
                kind: prepared.kind.into(),
                subject: prepared.subject.clone(),
                result: "held".into(),
                reason: reason.clone(),
                ..Default::default()
            };
            let request_id = db::log_ai_request(&conn, now, &listed, "")?;
            return Ok(Answer {
                text: String::new(),
                subject: None,
                request_id,
                held: Some(reason.clone()),
                sources: Vec::new(),
                remembered: Vec::new(),
                forgotten: Vec::new(),
                took_ms: None,
            });
        }
        if let Some(edited) = &edited {
            if edited.trim().is_empty() {
                return Err(Error("There is no text left to send.".into()));
            }
            prepared.replace_text(edited);
        }
        (Config::load(&conn)?, prepared)
    };
    if !config.complete() {
        return Err(Error(
            "Switch the AI features on and choose a model in Settings, AI first.".into(),
        ));
    }
    let (answer, took_ms) = timed(chat(
        &config,
        config.key().await?.as_deref(),
        &prepared.system,
        &prepared.user,
    ))
    .await?;
    let conn = state.conn();
    // A written mail is taken apart before the placeholders are put back, so a name with a quote in it cannot break the JSON.
    let (subject, text, (remembered, forgotten)) = match &prepared.written {
        Some(written) => {
            let (subject, text, notes, forget) = read_written(&answer);
            let shown = |notes: Vec<(String, String)>| {
                notes
                    .into_iter()
                    .map(|(about, note)| (about, prepared.mask.show(&note)))
                    .collect()
            };
            (
                subject.map(|s| prepared.mask.show(&s)),
                prepared.mask.show(&text),
                remember(&conn, written, shown(notes), shown(forget))?,
            )
        }
        None if prepared.kind == "rewrite" => (
            None,
            prepared.mask.show(&read_rewrite(&answer)),
            (Vec::new(), Vec::new()),
        ),
        None => (None, prepared.mask.show(&answer), (Vec::new(), Vec::new())),
    };
    let listed = AiRequest {
        kind: prepared.kind.into(),
        subject: prepared.subject.clone(),
        host: config.host(),
        result: "sent".into(),
        took_ms: Some(took_ms),
        model: config.listed_model(),
        ..Default::default()
    };
    let request_id = db::log_ai_request(&conn, now, &listed, &prepared.sent_text())?;
    if let Some(message) = prepared.summary_of {
        db::save_ai_summary(&conn, message, &text, request_id)?;
    }
    Ok(Answer {
        text,
        subject,
        request_id,
        held: None,
        sources: prepared.sources,
        remembered,
        forgotten,
        took_ms: Some(took_ms),
    })
}

/// The summary already made for a message, so opening it again sends nothing.
#[tauri::command]
pub fn ai_summary(state: State<'_, AppState>, message_id: i64) -> Result<Option<Answer>> {
    Ok(
        db::ai_summary(&state.conn(), message_id)?.map(|(text, request_id)| Answer {
            text,
            subject: None,
            request_id,
            held: None,
            sources: Vec::new(),
            remembered: Vec::new(),
            forgotten: Vec::new(),
            took_ms: None,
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
pub fn ai_requests(state: State<'_, AppState>, limit: u32) -> Result<Requests> {
    let conn = state.conn();
    let (sent, held) = db::ai_request_counts(&conn)?;
    Ok(Requests {
        sent,
        held,
        list: db::ai_requests(&conn, limit.min(500))?,
    })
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
pub fn set_contact_notes(
    state: State<'_, AppState>,
    address: String,
    notes: Vec<String>,
) -> Result<()> {
    if !address.contains('@') && address != ABOUT_YOU {
        return Err(Error("Choose a contact by their address.".into()));
    }
    change_notes(&state.conn(), &address, &notes)
}

/// Everything in the memory: each address with its notes, and the user's own under `ABOUT_YOU`.
#[tauri::command]
pub fn contacts_with_notes(state: State<'_, AppState>) -> Result<Vec<ContactNotes>> {
    db::contacts_with_notes(&state.conn())
}

/// One request with the text of it that left this computer (without the app's fixed instruction).
#[tauri::command]
pub fn ai_request(state: State<'_, AppState>, id: i64) -> Result<Option<Sent>> {
    Ok(db::ai_request_text(&state.conn(), id)?.map(|(request, text)| Sent { request, text }))
}
