//! The commands that read a message or list messages, save and open a message's files and act on
//! a mailing. The file dialogs and the opener belong to Tauri, so they are asked here; what is
//! decided and written lives in `attachments.rs` and `unsubscribe.rs`.

use tauri::{AppHandle, Manager, State};

use crate::attachments::{self, check_file_dialog, fetch_raw};
use crate::error::{Error, Result};
use crate::events::Events;
use crate::model::{MessageDetail, MessageSummary, SearchFilters};
use crate::sessions::{return_session, take_session, AccountOwner};
use crate::state::AppState;
use crate::{db, now, search, server_search, sync, unsubscribe};

/// Ask the user where to save a file. The dialog is shown by the engine, so the
/// interface can never name a path on its own.
async fn ask_save_path(app: &AppHandle, suggested: &str) -> Result<Option<std::path::PathBuf>> {
    use tauri_plugin_dialog::DialogExt;
    let name = std::path::Path::new(suggested)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
        .to_string();
    let app = app.clone();
    let chosen = tokio::task::spawn_blocking(move || -> Result<_> {
        check_file_dialog()?;
        Ok(app.dialog().file().set_file_name(name).blocking_save_file())
    })
    .await??;
    Ok(chosen.and_then(|path| path.into_path().ok()))
}

/// Let the user choose files to attach. Only files chosen here can be attached later.
/// Open a file the user attached to a message they are writing, to check it before sending.
/// Only files chosen in the file dialog can be opened this way.
#[tauri::command]
pub async fn open_picked_file(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<()> {
    use tauri_plugin_opener::OpenerExt;
    let chosen = path.clone();
    if let Some(token) = chosen.strip_prefix(db::STORED_FILE) {
        let key = token.split('/').next().unwrap_or_default();
        if key.len()!=32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("Invalid attachment.".into()); }
        let dir = opened_attachments_dir(&app)?.join(key);
        let file = state.read(move |conn| db::draft_file(conn,&chosen)).await?;
        let (file,_) = attachments::write_opened_bytes(file.name,file.data.into(),dir).await?;
        return app.opener().open_path(file.to_string_lossy(),None::<&str>).map_err(|e| Error(e.to_string()));
    }
    if !state.read(move |conn| db::was_picked(conn, &chosen)).await? {
        return Err(Error("Only files you attached can be opened.".into()));
    }
    if !tokio::fs::metadata(&path).await.is_ok_and(|m| m.is_file()) {
        return Err(Error(
            "That file is no longer where it was when you attached it.".into(),
        ));
    }
    app.opener()
        .open_path(&path, None::<&str>)
        .map_err(|e| Error(format!("No program on this computer opens that file: {e}")))
}

#[tauri::command]
pub async fn pick_attachments(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<String>> {
    use tauri_plugin_dialog::DialogExt;
    let picked = tokio::task::spawn_blocking(move || -> Result<_> {
        check_file_dialog()?;
        Ok(app.dialog().file().blocking_pick_files())
    })
    .await??
    .unwrap_or_default();
    let paths: Vec<String> = picked
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let remembering = state.write(move |conn| {
        for path in &paths {
            db::remember_picked(conn, path)?;
        }
        Ok(paths)
    });
    remembering.await
}

/// Save one attachment (by its position in the message) where the user chooses. False when cancelled.
#[tauri::command]
pub async fn save_attachment(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    index: usize,
    name: String,
) -> Result<bool> {
    let Some(path) = ask_save_path(&app, &name).await? else {
        return Ok(false);
    };
    attachments::write_attachment(&state, id, index, &path).await?;
    Ok(true)
}

/// Save the whole message as an .eml file where the user chooses. False when cancelled.
#[tauri::command]
pub async fn save_message(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<bool> {
    let Some(path) = ask_save_path(&app, &name).await? else {
        return Ok(false);
    };
    attachments::write_message(&state, id, &path).await?;
    Ok(true)
}

pub fn opened_attachments_dir(app: &AppHandle) -> Result<std::path::PathBuf> {
    Ok(app
        .path()
        .app_cache_dir()
        .map_err(|e| Error(e.to_string()))?
        .join("opened-attachments"))
}

/// Remove opened attachments that have been lying around for a while.
/// Called often; looks at the folder about once a minute.
pub fn remove_old_opened_attachments(app: &AppHandle) {
    attachments::remove_old_opened(opened_attachments_dir(app));
}

/// Open one attachment in the program this computer uses for its type.
/// The file is written to a private temporary folder that is emptied when HankoMail starts.
#[tauri::command]
pub async fn open_attachment(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    index: usize,
    name: String,
) -> Result<()> {
    use tauri_plugin_opener::OpenerExt;
    let (path, name) =
        attachments::write_opened(&state, id, index, name, opened_attachments_dir(&app)).await?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| Error(format!("No program on this computer opens {name}: {e}")))?;
    Ok(())
}

/// Draw a page of an attached PDF for the viewer in the window.
#[tauri::command]
pub async fn attachment_page(
    state: State<'_, AppState>,
    id: i64,
    index: usize,
    page: u32,
    width: u32,
) -> Result<attachments::AttachmentPage> {
    attachments::page(&state, id, index, page, width).await
}

/// Read an attached web page, Word file or sheet for the viewer in the window.
#[tauri::command]
pub async fn attachment_text(state: State<'_, AppState>, id: i64, index: usize) -> Result<attachments::AttachmentText> {
    attachments::text(&state, id, index).await
}

/// Forget the attachment that was shown in the viewer.
#[tauri::command]
pub fn close_attachment(state: State<'_, AppState>, id: i64, index: usize) {
    attachments::close(&state, id, index);
}

/// Ask a mailing's sender to stop writing. Returns what was done:
/// "posted" (request sent directly), "mailed" (unsubscribe mail queued) or "opened" (web page opened).
#[tauri::command]
pub async fn unsubscribe(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<String> {
    use tauri_plugin_opener::OpenerExt;
    let (account_id, confirmed, options) = state.read(move |conn| db::unsubscribe_info(conn, id)).await?;
    match (options.kind(confirmed), options.https, options.mailto) {
        (Some("one-click"), Some(url), _) => unsubscribe::by_link(url).await,
        (Some("mail"), _, Some(mailto)) => unsubscribe::by_mail(&state, account_id, mailto).await,
        (Some("link"), Some(url), _) => {
            app.opener()
                .open_url(url, None::<&str>)
                .map_err(|e| Error(format!("Could not open the browser: {e}")))?;
            Ok("opened".into())
        }
        _ => Err(Error(
            "This message does not say how to unsubscribe.".into(),
        )),
    }
}

#[tauri::command]
pub async fn list_messages(
    state: State<'_, AppState>,
    folder_id: i64,
    focused: Option<bool>,
    limit: u32,
    offset: u32,
    only: Option<String>,
    sort: Option<db::Sort>,
    by: Option<db::SortBy>,
    peek: Option<bool>,
) -> Result<(i64,Vec<MessageSummary>)> {
    state.read(move |conn| snapshot(conn, |conn| db::list_ordered(conn,
        folder_id,
        focused,
        only.as_deref(),
        sort.unwrap_or_default(),
        by.unwrap_or_default(),
        limit.min(500) + u32::from(peek.unwrap_or_default()),
        offset,
        now(),
    ))).await
}

// The interface always uses this same reader. Its data_version changes when the
// writer commits, including reorderings that leave the boundary UID unchanged.
fn snapshot(conn: &rusqlite::Connection, read: impl FnOnce(&rusqlite::Connection) -> Result<Vec<MessageSummary>>)
    -> Result<(i64,Vec<MessageSummary>)> {
    let tx = conn.unchecked_transaction()?;
    let revision = tx.query_row("PRAGMA data_version",[],|row| row.get(0))?;
    let rows = read(&tx)?;
    tx.commit()?;
    Ok((revision,rows))
}

/// Every message id of a folder under a filter, for "Select all" beyond the loaded page; with
/// `sender`, only that sender's, for a sender group's actions (frame 7c).
#[tauri::command]
pub async fn list_message_ids(
    state: State<'_, AppState>,
    folder_id: i64,
    focused: Option<bool>,
    only: Option<String>,
    sender: Option<String>,
) -> Result<Vec<i64>> {
    state.read(move |conn| match sender {
        Some(sender) => db::sender_ids(conn, folder_id, focused, only.as_deref(), &sender, now()),
        None => db::list_ids(conn, folder_id, focused, only.as_deref(), now()),
    }).await
}

#[tauri::command]
pub async fn list_pinned(
    state: State<'_, AppState>,
    folder_id: i64,
    focused: Option<bool>,
    only: Option<String>,
) -> Result<Vec<MessageSummary>> {
    state.read(move |conn| db::filtered_pins(conn, folder_id, focused, only.as_deref())).await
}

#[tauri::command]
pub async fn search_messages(
    state: State<'_, AppState>,
    query: String,
    filters: SearchFilters,
    offset: Option<u32>,
) -> Result<(i64,Vec<MessageSummary>)> {
    state.read(move |conn| snapshot(conn, |conn| db::search_page(conn, &query, &filters, offset.unwrap_or_default()))).await
}

/// A message with its body. Fetches the body from the server the first time.
#[tauri::command]
pub async fn get_message(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<MessageDetail> {
    load_message(&state, id, &Events::new(&app)).await
}

pub(crate) async fn load_message(state: &AppState, id: i64, notifier: &dyn sync::Notifier) -> Result<MessageDetail> {
    // Only a message whose text is not downloaded yet needs the server; everything else opens from disk.
    let renewals = state.renewals.clone();
    let missing = state.read(move |conn| {
        if db::has_body(conn, id)? { return Ok(None) }
        Ok(db::location(conn, id)?.map(|loc| AccountOwner::new(&renewals, loc.account_id)))
    }).await?;
    let Some(owner) = missing else { return state.read(move |conn| db::message_detail(conn, id)).await };
    let mut session = take_session(state, owner.id).await?;
    sync::ensure_body_for(&state.db, &mut session, id, notifier, Some(&owner)).await?;
    return_session(state, owner.id, session).await;
    state.read(move |conn| {
        let detail = db::message_detail(conn, id)?;
        owner.check_account(detail.summary.account_id)?;
        Ok(detail)
    }).await
}

#[tauri::command]
pub async fn thread_messages(state: State<'_, AppState>, id: i64) -> Result<Vec<MessageSummary>> {
    state.read(move |conn| db::thread_messages(conn, id)).await
}

/// Ask the mail servers to search message text that is not downloaded yet,
/// and download what they find. Returns how many messages were fetched.
#[tauri::command]
pub async fn search_server(
    app: AppHandle,
    state: State<'_, AppState>,
    query: String,
    account_id: Option<i64>,
) -> Result<u32> {
    let words = search::parse(&query).words;
    let found = server_search::search(&state, &words, account_id, &Events::new(&app)).await?;
    match found.failed.into_iter().next() {
        Some(why) => Err(Error(why)),
        None => Ok(found.fetched),
    }
}

/// The complete message as it arrived, headers included, for technical inspection.
/// Very long messages are cut; "Save as file" gives all of it.
#[tauri::command]
pub async fn message_source(state: State<'_, AppState>, id: i64) -> Result<String> {
    const LIMIT: usize = 1_000_000;
    let raw = fetch_raw(&state, id).await?;
    let mut text = String::from_utf8_lossy(&raw[..raw.len().min(LIMIT)]).into_owned();
    if raw.len() > LIMIT {
        text.push_str("\n\n[The message is longer than this. Save it as a file to see all of it.]");
    }
    Ok(text)
}
