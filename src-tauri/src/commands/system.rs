//! The commands about the app itself: what it is, whether it is up to date, opening a link,
//! waking the sync. The update check and the usage count run from the outbox worker too.

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::error::{Error, Result};
use crate::events::Events;
use crate::state::AppState;
use crate::{app, now, settings, stats, store, updates};

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    schema_version: i64,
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
pub fn app_info(app: AppHandle, state: State<'_, AppState>) -> Result<AppInfo> {
    let (system_font, system_font_light) = app::desktop_font();
    let conn = state.conn();
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        schema_version: store::schema_version(&conn)?,
        data_dir: app
            .path()
            .app_data_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default(),
        cipher: conn
            .query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .unwrap_or_default(),
        system_font,
        system_font_light,
    })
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

/// Send today's anonymous usage request if it has not gone out yet (see stats.rs).
/// Called often; tries a few minutes after start and then at most once an hour.
pub fn count_usage(app: &AppHandle) {
    static NEXT_TRY: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    use std::sync::atomic::Ordering::Relaxed;
    if NEXT_TRY.load(Relaxed) == 0 {
        // Within the first 30 seconds: not at the very moment of starting, and not at the same second for everyone.
        let mut random = [0u8; 2];
        let _ = getrandom::fill(&mut random);
        NEXT_TRY.store(
            now() + 10 + i64::from(u16::from_le_bytes(random)) % 20,
            Relaxed,
        );
    }
    if now() < NEXT_TRY.load(Relaxed) {
        return;
    }
    NEXT_TRY.store(now() + 3600, Relaxed);
    let state = app.state::<AppState>();
    let ping = {
        let conn = state.conn();
        if !stats::enabled(&conn) {
            return;
        }
        match stats::next(
            &conn,
            chrono::Utc::now(),
            &app.package_info().version.to_string(),
        ) {
            Ok(Some(ping)) => ping,
            _ => return,
        }
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if stats::send(&ping).await.is_ok() {
            let _ = stats::record(&app.state::<AppState>().conn(), &ping, chrono::Utc::now());
        }
    });
}

/// Look for a newer version: shortly after starting, then every six hours. Off when the
/// user switched the check off, and in development builds. `now` skips the timetable.
pub fn look_for_update(app: &AppHandle, forced: bool) {
    static NEXT_TRY: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    use std::sync::atomic::Ordering::Relaxed;
    if !forced {
        if NEXT_TRY.load(Relaxed) == 0 {
            NEXT_TRY.store(now() + 45, Relaxed);
        }
        if now() < NEXT_TRY.load(Relaxed) {
            return;
        }
        let wanted = settings::update_check_on(&app.state::<AppState>().conn()).unwrap_or(true);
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

/// Download the newer version, check its signature, install it and start it.
/// Only for installations the app updates itself; apt and dnf do their own.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<()> {
    use tauri_plugin_updater::UpdaterExt;
    if updates::how(&stats::package_kind()) != "install" {
        return Err(Error(
            "This copy of HankoMail is updated by your system, not by the app.".into(),
        ));
    }
    let failed =
        |e: tauri_plugin_updater::Error| Error(format!("The update could not be installed: {e}"));
    let update = app
        .updater()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)?
        .ok_or(Error("You already have the newest version.".into()))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(failed)?;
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
