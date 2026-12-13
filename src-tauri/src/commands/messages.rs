//! The commands that read a message or list messages, save and open a message's files and act on
//! a mailing. The file dialogs and the opener belong to Tauri, so they are asked here; what is
//! decided and written lives in `attachments.rs` and `unsubscribe.rs`.

use tauri::{AppHandle, Manager, State};

use crate::attachments::{self, check_file_dialog, fetch_raw};
use crate::error::{Error, Result};
use crate::events::Events;
use crate::model::{MessageDetail, MessageSummary, SearchFilters};
use crate::sessions::{return_session, take_session};
use crate::state::AppState;
use crate::{db, now, search, sync, unsubscribe};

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
    if !state.read(move |conn| db::was_picked(conn, &chosen)).await? {
        return Err(Error("Only files you attached can be opened.".into()));
    }
    if !std::path::Path::new(&path).is_file() {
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
) -> Result<Vec<MessageSummary>> {
    state.read(move |conn| db::list_ordered(conn,
        folder_id,
        focused,
        only.as_deref(),
        sort.unwrap_or_default(),
        by.unwrap_or_default(),
        limit.min(500),
        offset,
        now(),
    )).await
}

/// Every message id of a folder under a filter, for "Select all" beyond the loaded page.
#[tauri::command]
pub async fn list_message_ids(
    state: State<'_, AppState>,
    folder_id: i64,
    focused: Option<bool>,
    only: Option<String>,
) -> Result<Vec<i64>> {
    state.read(move |conn| db::list_ids(conn, folder_id, focused, only.as_deref(), now())).await
}

#[tauri::command]
pub async fn list_pinned(
    state: State<'_, AppState>,
    folder_id: i64,
    focused: Option<bool>,
) -> Result<Vec<MessageSummary>> {
    state.read(move |conn| db::list_pinned(conn, folder_id, focused)).await
}

#[tauri::command]
pub async fn search_messages(
    state: State<'_, AppState>,
    query: String,
    filters: SearchFilters,
) -> Result<Vec<MessageSummary>> {
    state.read(move |conn| db::search(conn, &query, &filters, chrono::Utc::now(), 300)).await
}

/// A message with its body. Fetches the body from the server the first time.
#[tauri::command]
pub async fn get_message(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<MessageDetail> {
    // Only a message whose text is not downloaded yet needs the server; everything else opens from disk.
    let missing = state.read(move |conn| if db::has_body(conn, id)? { Ok(None) } else { db::location(conn, id) });
    if let Some(location) = missing.await? {
        let mut session = take_session(&state, location.account_id).await?;
        sync::ensure_body_and_tell(&state.db, &mut session, id, &Events::new(&app)).await?;
        return_session(&state, location.account_id, session).await;
    }
    state.read(move |conn| db::message_detail(conn, id)).await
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
    if words.is_empty() {
        return Ok(0);
    }
    if !words.iter().all(|w| w.is_ascii()) {
        return Err(Error(
            "Server search only supports plain English letters and digits for now.".into(),
        ));
    }
    let criteria = words
        .iter()
        .map(|w| format!("TEXT \"{}\"", w.replace(['\\', '"'], "")))
        .collect::<Vec<_>>()
        .join(" ");
    let accounts: Vec<i64> = state.read(db::list_accounts).await?
        .into_iter()
        .filter(|a| account_id.is_none_or(|id| id == a.id))
        // A POP3 server cannot search; all of its mail is downloaded already.
        .filter(|a| a.kind != "pop3")
        .map(|a| a.id)
        .collect();
    let mut fetched = 0;
    for account in accounts {
        let mut session = take_session(&state, account).await?;
        let folders = state.read(move |conn| db::account_folders(conn, account)).await?;
        for (folder_id, path) in folders {
            if session.select(&path).await.is_err() {
                continue;
            }
            let hits: Vec<u32> = session.uid_search(&criteria).await?.into_iter().collect();
            let missing = state.read(move |conn| db::without_body(conn, folder_id, &hits)).await?;
            for chunk in missing.chunks(20).take(10) {
                sync::fetch_bodies(&state.db, &mut session, &path, chunk, &Events::new(&app)).await?;
                fetched += chunk.len() as u32;
            }
        }
        return_session(&state, account, session).await;
        Events::new(&app).mail_changed(account);
    }
    Ok(fetched)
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
