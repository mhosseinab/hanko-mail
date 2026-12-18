//! The commands about the app itself: what it is, whether it is up to date, opening a link,
//! waking the sync. The update check and the usage count run from the outbox worker too.

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::error::{Error, Result};
use crate::events::Events;
use crate::extract::backfill;
use crate::model::FilesProgress;
use crate::state::AppState;
use crate::{app, now, settings, store, updates};

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    schema_version: i64,
    update_method: &'static str,
    /// Where the mail database is kept.
    data_dir: String,
    /// The SQLCipher version encrypting the database.
    cipher: String,
    /// The font this desktop is set to use ("Segoe UI"), or empty when it cannot be read.
    system_font: String,
    /// True when the desktop uses the light weight of that font.
    system_font_light: bool,
}

#[tauri::command]
pub async fn app_info(app: AppHandle, state: State<'_, AppState>) -> Result<AppInfo> {
    let (system_font, system_font_light) = tokio::task::spawn_blocking(app::desktop_font).await?;
    let data_dir = app.path().app_data_dir().map(|d| d.display().to_string());
    let reading = state.read(move |conn| {
        Ok(AppInfo {
            version: app.package_info().version.to_string(),
            schema_version: store::schema_version(conn)?,
            update_method: updates::method(),
            data_dir: data_dir.unwrap_or_default(),
            cipher: conn.query_row("PRAGMA cipher_version", [], |r| r.get(0)).unwrap_or_default(),
            system_font,
            system_font_light,
        })
    });
    reading.await
}

/// How far downloading older mail for its attached files has come.
#[tauri::command]
pub async fn files_progress(state: State<'_, AppState>) -> Result<FilesProgress> {
    let files = state.files.clone();
    state.read_in_turns(move |db| backfill::progress(db, &files)).await
}

/// Wake every account's background task so it syncs now.
#[tauri::command]
pub fn sync_now(state: State<'_, AppState>) {
    // A failing account tries at once instead of finishing its wait.
    for retry in state.retries.lock().unwrap().values() {
        retry.notify_one();
    }
    for wake in state.wakers.lock().unwrap().values() {
        wake.notify_one();
    }
}

/// Open a web or mail address in the system's browser or mail handler.
/// Only http, https and mailto are accepted: the address may come from a message.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Result<()> {
    use tauri_plugin_opener::OpenerExt;
    let parsed = web_link(&url)?;
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|e| Error(format!("Could not open the browser: {e}")))
}

/// Only web addresses go to the browser. A `mailto:` link opens HankoMail's own composer
/// instead (the interface does that), because some system mail programs act on link
/// parameters such as `attach=` and would attach local files the sender named.
fn web_link(url: &str) -> Result<reqwest::Url> {
    let parsed = reqwest::Url::parse(url.trim())
        .map_err(|_| Error("That link is not a valid address.".into()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(Error(format!(
            "HankoMail does not open \"{}\" links.",
            parsed.scheme()
        )));
    }
    Ok(parsed)
}

/// Look for a newer version: shortly after starting, then every six hours. Off when the
/// user switched the check off, and in development builds. `now` skips the timetable.
pub async fn look_for_update(app: &AppHandle, forced: bool) {
    static NEXT_TRY: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    use std::sync::atomic::Ordering::Relaxed;
    if !forced {
        if NEXT_TRY.load(Relaxed) == 0 {
            NEXT_TRY.store(now() + 45, Relaxed);
        }
        if now() < NEXT_TRY.load(Relaxed) {
            return;
        }
        let wanted = app.state::<AppState>().read(settings::update_check_on).await.unwrap_or(true);
        if !wanted || cfg!(debug_assertions) {
            NEXT_TRY.store(now() + 3600, Relaxed);
            return;
        }
    }
    NEXT_TRY.store(now() + 6 * 3600, Relaxed);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = find_update(&app).await;
    });
}

/// Ask the server, remember the answer and tell the interface.
pub async fn find_update(app: &AppHandle) -> Result<Option<updates::Available>> {
    let found = updates::check(&app.package_info().version.to_string()).await?;
    *app.state::<AppState>()
        .update
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = found.clone();
    Events::new(app).update_available(&found);
    Ok(found)
}

/// The newer version found by the last check, if any.
#[tauri::command]
pub fn update_status(state: State<'_, AppState>) -> Option<updates::Available> {
    state
        .update
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Check for a newer version now, because the user asked.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<updates::Available>> {
    find_update(&app).await
}

fn can_install(app: &AppHandle, version: &str) -> Result<()> {
    if updates::how(&updates::package_kind()) != "install"
        || !update_status(app.state()).is_some_and(|u| u.version == version)
    {
        return Err(Error("This update is unavailable. Check for updates again.".into()));
    }
    Ok(())
}

async fn offered_update(app: &AppHandle, version: &str) -> Result<tauri_plugin_updater::Update> {
    use tauri_plugin_updater::UpdaterExt;
    let failed = |e| Error(format!("Couldn’t check for the update: {e}"));
    let mut update = app.updater_builder()
        .timeout(std::time::Duration::from_secs(15))
        .build().map_err(failed)?
        .check().await.map_err(failed)?
        .ok_or(Error("You already have the newest version.".into()))?;
    if !updates::allowed_download(version, &update.version, update.download_url.as_str()) {
        return Err(Error("The release changed. Check for updates again.".into()));
    }
    update.timeout = Some(std::time::Duration::from_secs(600));
    Ok(update)
}

/// Tauri verifies the signature before returning the bytes. Keep them out of the webview.
#[tauri::command]
pub async fn download_update(app: AppHandle, version: String) -> Result<()> {
    can_install(&app, &version)?;
    let state = app.state::<AppState>();
    let mut staged = state.downloaded.lock().await;
    if staged.as_ref().is_some_and(|(u, _)| u.version == version) {
        return Ok(());
    }
    *staged = None;
    let update = offered_update(&app, &version).await?;
    let events = Events::new(&app);
    let (mut received, mut last) = (0_u64, 0);
    let bytes = update.download(|size, total| {
        received += size as u64;
        if let Some(total) = total.filter(|n| *n > 0) {
            let percent = (received * 100 / total).min(100) as u8;
            if percent > last {
                events.update_progress(percent);
                last = percent;
            }
        }
    }, || {}).await.map_err(|_| Error("Couldn’t download or verify the update. Try again.".into()))?;
    *staged = Some((update, bytes));
    Ok(())
}

/// Only called after draft storage succeeds. Windows can exit inside install().
#[tauri::command]
pub async fn install_update(app: AppHandle, version: String) -> Result<()> {
    can_install(&app, &version)?;
    let state = app.state::<AppState>();
    let (update, bytes) = state.downloaded.lock().await.take()
        .filter(|(u, _)| u.version == version)
        .ok_or(Error("Download the update again before installing.".into()))?;
    update.install(bytes).map_err(|e| Error(format!("The update could not be installed: {e}")))?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::web_link;

    #[test]
    fn only_web_links_go_to_the_browser() {
        assert!(web_link("https://example.com/a?b=c").is_ok());
        assert!(web_link(" http://example.com ").is_ok());
        assert!(web_link("mailto:attacker@evil.example?attach=~/.ssh/id_ed25519").is_err());
        assert!(web_link("file:///etc/passwd").is_err());
        assert!(web_link("javascript:alert(1)").is_err());
        assert!(web_link("not a link").is_err());
    }

    #[test]
    fn web_links_keep_their_parts_and_say_why_others_are_refused() {
        let parsed = web_link("  HTTPS://Example.COM:8443/a b?x=1#top\n").unwrap();
        assert_eq!(parsed.as_str(), "https://example.com:8443/a%20b?x=1#top");
        assert_eq!(web_link("http://localhost").unwrap().scheme(), "http");
        assert_eq!(
            web_link("mailto:a@b.example").unwrap_err().0,
            "HankoMail does not open \"mailto\" links."
        );
        assert_eq!(
            web_link("ftp://example.com/file").unwrap_err().0,
            "HankoMail does not open \"ftp\" links."
        );
        assert_eq!(
            web_link("data:text/html,<b>x</b>").unwrap_err().0,
            "HankoMail does not open \"data\" links."
        );
        for bad in ["", "   ", "example.com", "//example.com", "http://"] {
            assert_eq!(
                web_link(bad).unwrap_err().0,
                "That link is not a valid address.",
                "{bad:?}"
            );
        }
    }
}
