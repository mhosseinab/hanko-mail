//! Start-up, window events and the tray: everything that makes the program a desktop application.
//! The command list stays in `lib.rs`; `builder` here holds the plugins, `setup` and the window handler.

use std::sync::atomic::Ordering::Relaxed;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::commands::messages::opened_attachments_dir;
use crate::model::Account;
use crate::outbox::outbox_worker;
use crate::state::AppState;
use crate::sync_loop::spawn_account;
use crate::{autostart, database_key, db, network, new_database_key, now, settings, store};

static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Note the moment the program started, for the start-up timing below. Called first thing in `main`.
pub fn mark_start() {
    let _ = STARTED.set(std::time::Instant::now());
}

/// The interface calls this once, right after it has drawn the first message list.
/// With `HANKOMAIL_TIMING` set it prints how long start-up took; `HANKOMAIL_TIMING=exit`
/// also quits, so a script can measure many starts in a row. Otherwise it does nothing.
#[tauri::command]
pub fn mark_ready(app: AppHandle) {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(mode) = std::env::var_os("HANKOMAIL_TIMING") else {
        return;
    };
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if let Some(started) = STARTED.get() {
        eprintln!("hankomail-ready-ms {}", started.elapsed().as_millis());
    }
    if mode == "exit" {
        app.exit(0);
    }
}

const DATABASE: &str = "hankomail.db";
/// Without a system keyring a first start opens here, on a key kept only in memory (see `open_database`).
const TEMPORARY: &str = "temporary";

/// The desktop's interface font, from the GNOME setting (also honoured by most GTK desktops).
/// The setting reads like "Segoe UI Light 11": family, optional style words, size.
pub(crate) fn desktop_font() -> (String, bool) {
    let setting = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "font-name"])
        .output()
        .ok()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .trim()
                .trim_matches('\'')
                .to_string()
        })
        .unwrap_or_default();
    parse_desktop_font(&setting)
}

fn parse_desktop_font(setting: &str) -> (String, bool) {
    const STYLES: &[&str] = &[
        "thin",
        "extra-light",
        "ultra-light",
        "light",
        "semi-light",
        "book",
        "regular",
        "normal",
        "medium",
        "semi-bold",
        "demi-bold",
        "bold",
        "extra-bold",
        "ultra-bold",
        "black",
        "heavy",
        "italic",
        "oblique",
        "condensed",
        "semi-condensed",
        "expanded",
    ];
    let mut words: Vec<&str> = setting.split_whitespace().collect();
    if words.last().is_some_and(|w| w.parse::<f32>().is_ok()) {
        words.pop();
    }
    let mut light = false;
    while let Some(last) = words.last().map(|w| w.to_lowercase()) {
        if !STYLES.contains(&last.as_str()) || words.len() == 1 {
            break;
        }
        light |= last.contains("light") || last == "thin";
        words.pop();
    }
    // Only letters, digits, spaces and hyphens: the name is put into a style rule.
    let family: String = words
        .join(" ")
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect();
    (family, light)
}

pub(crate) fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The window, showing why HankoMail could not start in place of the app.
fn show_startup_error(app: &AppHandle, reason: &str) {
    eprintln!("HankoMail could not start: {reason}");
    show_with_query(app, "startup-error", reason);
    show_window(app);
}

/// Loads the interface with what it is to know before it starts (`src/main.tsx` reads it).
fn show_with_query(app: &AppHandle, name: &str, value: &str) {
    if let Some(window) = app.get_webview_window("main") {
        if let Ok(url) = window.url() {
            let _ = window.navigate(with_query(url, name, value));
        }
    }
}

fn with_query(mut url: tauri::Url, name: &str, value: &str) -> tauri::Url {
    url.query_pairs_mut().append_pair(name, value);
    url
}

/// The icon in the system tray, with a small menu.
fn add_tray_icon(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    let open = MenuItem::with_id(app, "open", "Open HankoMail", true, None::<&str>)?;
    let sync = MenuItem::with_id(app, "sync", "Sync now", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mut tray = tauri::tray::TrayIconBuilder::with_id("main")
        .tooltip("HankoMail")
        .menu(&Menu::with_items(app, &[&open, &sync, &quit])?);
    // A plain envelope with a clear outline: the app icon's pale background turns into a white blob at tray size.
    match tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png")) {
        Ok(icon) => tray = tray.icon(icon),
        Err(_) => {
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
        }
    }
    tray.on_menu_event(|app, event| match event.id.as_ref() {
        "open" => show_window(app),
        "sync" => crate::commands::system::sync_now(app.state::<AppState>()),
        "quit" => app.exit(0),
        _ => {}
    })
    .build(app)?;
    Ok(())
}

/// Plugins, `setup` and the window handler. `lib.rs` adds the command list and runs it.
pub fn builder() -> tauri::Builder<tauri::Wry> {
    let builder = tauri::Builder::default();
    // Start at login on macOS and Windows; Linux writes its own entry (autostart.rs).
    #[cfg(not(target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        Some(vec![autostart::HIDDEN]),
    ));
    builder
        // Starting HankoMail again shows the window of the one already running.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_window(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // A start that fails (no system keyring, say) shows why in the window: an error
            // returned here would end the program before any window appeared.
            match prepare_data_dir(app).and_then(|dir| open_database(app, &dir)) {
                Ok((state, accounts, temporary)) => {
                    app.manage(state);
                    app.manage(crate::calendar::Runtime::default());
                    if temporary {
                        show_with_query(app.handle(), "temporary-session", "1");
                    }
                    show_tray_and_window(app);
                    start_background_tasks(app, accounts);
                }
                Err(e) => show_startup_error(app.handle(), &e.to_string()),
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps HankoMail in the tray, so new mail is still announced.
            let tauri::WindowEvent::CloseRequested { api, .. } = event else { return };
            let app = window.app_handle();
            // After a failed start there is no state, and closing the window quits.
            let Some(state) = app.try_state::<AppState>() else { return };
            if !state.close_to_tray.load(Relaxed) || !state.tray.load(Relaxed) {
                return;
            }
            api.prevent_close();
            let _ = window.hide();
            if !state.tray_hint_shown.swap(true, Relaxed) {
                let remembering = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = remembering.state::<AppState>().write(|conn| settings::set_tray_hint_shown(conn)).await;
                });
                let _ = app.notification().builder().title("HankoMail is still running").body("It stays in the tray to tell you about new mail. Use the tray icon to open it or quit.").show();
            }
        })
}

/// What runs when the program is about to exit.
pub fn on_run_event(app: &AppHandle, event: tauri::RunEvent) {
    // macOS: clicking the Dock icon brings back a window that was closed into the tray.
    #[cfg(target_os = "macos")]
    if let tauri::RunEvent::Reopen { has_visible_windows: false, .. } = event {
        show_window(app);
    }
    // Attachments opened during this session were written out unencrypted: remove them on the way out.
    if let tauri::RunEvent::Exit = event {
        if let Ok(opened) = opened_attachments_dir(app) {
            let _ = std::fs::remove_dir_all(opened);
        }
        // A temporary session is not kept (its key is gone anyway).
        if let Ok(dir) = app.path().app_data_dir() {
            let _ = std::fs::remove_dir_all(dir.join(TEMPORARY));
        }
    }
}

/// The data folder: make sure it exists, clear what must not survive.
fn prepare_data_dir(app: &tauri::App) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    // Attachments opened last time were written out unencrypted: remove them.
    if let Ok(opened) = opened_attachments_dir(app.handle()) {
        let _ = std::fs::remove_dir_all(opened);
    }
    let _ = std::fs::remove_dir_all(dir.join(TEMPORARY));
    Ok(dir)
}

/// Where the database is and its key; `true` for a temporary session. Without a system keyring
/// (a minimal desktop, a test sandbox) a first start gets a fresh database whose key is kept only
/// in memory: nothing is readable after the program ends. A saved database is never set aside.
fn database_and_key(
    dir: &std::path::Path,
    kept_key: Result<String, String>,
) -> Result<(std::path::PathBuf, String, bool), String> {
    let saved = dir.join(DATABASE);
    match kept_key {
        Ok(key) => Ok((saved, key, false)),
        Err(e) if !saved.exists() => {
            eprintln!("Starting a temporary session: {e}");
            let temporary = dir.join(TEMPORARY);
            std::fs::create_dir_all(&temporary).map_err(|e| e.to_string())?;
            Ok((temporary.join(DATABASE), new_database_key()?, true))
        }
        Err(e) => Err(e),
    }
}

/// Open the encrypted database and tidy what start-up owes it.
fn open_database(
    app: &tauri::App,
    dir: &std::path::Path,
) -> Result<(AppState, Vec<Account>, bool), Box<dyn std::error::Error>> {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let (database, key, temporary) = database_and_key(dir, database_key(&dir.join(DATABASE)))?;
    let conn = store::open(&database, &key)?;
    store::move_log_aside(&conn, &database, &key)?;
    // Paths of files once chosen for attaching are a history of the user's files: keep them only while needed.
    let _ = db::forget_old_picks(&conn, now());
    let accounts = db::list_accounts(&conn).map_err(|e| e.0)?;
    // Start at login unless switched off; this also follows the program when it moves.
    // A temporary session would start empty: it leaves the entry as it is.
    if !temporary {
        autostart::apply(
            app.handle(),
            settings::start_at_login_on(&conn).unwrap_or(true),
        );
    }
    let close_to_tray = settings::close_to_tray_on(&conn).unwrap_or(true);
    let tray_hint_shown = settings::tray_hint_shown(&conn).unwrap_or(false);
    let state = AppState {
        asking: std::sync::Arc::new(std::sync::Mutex::new(store::open_reader(&database, &key)?)),
        ..AppState::with_reader(conn, store::open_reader(&database, &key)?)
    };
    state.close_to_tray.store(close_to_tray, Relaxed);
    state.tray_hint_shown.store(tray_hint_shown, Relaxed);
    Ok((state, accounts, temporary))
}

fn show_tray_and_window(app: &tauri::App) {
    match add_tray_icon(app) {
        Ok(()) => app
            .state::<AppState>()
            .tray
            .store(true, std::sync::atomic::Ordering::Relaxed),
        Err(e) => eprintln!("No tray icon: {e}"), // the app works without one; closing the window then quits
    }
    // Started at login: stay in the tray. Without a tray there would be no way back, so show the window.
    let hidden = std::env::args().any(|arg| arg == autostart::HIDDEN)
        && app
            .state::<AppState>()
            .tray
            .load(std::sync::atomic::Ordering::Relaxed);
    if !hidden {
        show_window(app.handle());
    }
}

fn start_background_tasks(app: &tauri::App, accounts: Vec<Account>) {
    tauri::async_runtime::spawn(outbox_worker(app.handle().clone()));
    // After sleep or a network change, connections opened before fail and are made again.
    network::watch();
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(network::settle(move || {
        let handle = handle.clone();
        // The spare connections would fail on their next use; open fresh ones then.
        tauri::async_runtime::spawn(async move {
            handle.state::<AppState>().interactive.lock().await.clear()
        });
    }));
    let files = app.state::<AppState>().files.clone();
    let db = app.state::<AppState>().db.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = files.classify(&db).await {
            eprintln!("The attached files of older mail could not be looked at: {}", e.0);
        }
        files.run(db).await;
    });
    // Auto-Drafts: suggested replies for new mail, one at a time.
    let suggesting = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let events = crate::events::Events::new(&suggesting);
        crate::ai::suggest_forever(&suggesting.state::<AppState>(), &|p| events.suggestions_progress(p)).await
    });
    for account in accounts {
        spawn_account(app.handle().clone(), account.id);
    }
    spawn_calendars(app);
}

/// Calendar: a task per account that has it switched on, and the reminders.
fn spawn_calendars(app: &tauri::App) {
    crate::calendar::task::spawn_all(app.handle());
    crate::calendar::task::spawn_reminders(app.handle());
}

#[cfg(test)]
mod tests {
    use super::{database_and_key, parse_desktop_font, with_query, DATABASE, TEMPORARY};

    #[test]
    fn a_failed_start_hands_the_interface_its_reason() {
        let reason = "could not use the system keyring: no secret service & no dbus?";
        let url = with_query("tauri://localhost/".parse().unwrap(), "startup-error", reason);
        assert_eq!(url.path(), "/");
        let pairs: Vec<_> = url.query_pairs().collect();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].0, "startup-error");
        assert_eq!(pairs[0].1, reason);
    }

    /// An empty folder of the test's own.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hankomail-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn without_a_keyring_a_first_start_is_a_temporary_session() {
        let dir = folder("first");
        let (path, key, temporary) =
            database_and_key(dir.as_path(), Err("no secret service".into())).unwrap();
        assert!(temporary);
        assert_eq!(path, dir.as_path().join(TEMPORARY).join(DATABASE));
        assert!(dir.as_path().join(TEMPORARY).is_dir());
        assert_eq!(key.len(), 64);
        assert!(key.chars().all(|c| c.is_ascii_hexdigit()));
        // Each temporary session has a key of its own.
        let (_, again, _) = database_and_key(dir.as_path(), Err("no secret service".into())).unwrap();
        assert_ne!(key, again);
    }

    #[test]
    fn without_a_keyring_a_saved_database_is_not_set_aside() {
        let dir = folder("saved");
        std::fs::write(dir.as_path().join(DATABASE), b"saved").unwrap();
        let err = database_and_key(dir.as_path(), Err("no secret service".into())).unwrap_err();
        assert_eq!(err, "no secret service");
        assert!(!dir.as_path().join(TEMPORARY).exists());
    }

    #[test]
    fn with_a_keyring_the_saved_database_opens() {
        let dir = folder("keyring");
        let (path, key, temporary) = database_and_key(dir.as_path(), Ok("k".into())).unwrap();
        assert_eq!((path, key.as_str(), temporary), (dir.as_path().join(DATABASE), "k", false));
    }

    #[test]
    fn reads_the_family_and_weight_of_the_desktop_font() {
        assert_eq!(
            parse_desktop_font("Segoe UI Light 11"),
            ("Segoe UI".to_string(), true)
        );
        assert_eq!(
            parse_desktop_font("Ubuntu 11"),
            ("Ubuntu".to_string(), false)
        );
        assert_eq!(
            parse_desktop_font("Noto Sans Semi-Bold Italic 10.5"),
            ("Noto Sans".to_string(), false)
        );
        assert_eq!(
            parse_desktop_font("Cantarell"),
            ("Cantarell".to_string(), false)
        );
        assert_eq!(parse_desktop_font(""), (String::new(), false));
    }

    #[test]
    fn a_font_setting_without_a_style_or_a_size_is_the_family() {
        let font = |s: &str| parse_desktop_font(s);
        assert_eq!(font("Sans 10"), ("Sans".to_string(), false));
        assert_eq!(font("Inter Thin 12"), ("Inter".to_string(), true));
        assert_eq!(font("Roboto Light Italic 11"), ("Roboto".to_string(), true));
        assert_eq!(
            font("Fira Sans Extra-Light 9"),
            ("Fira Sans".to_string(), true)
        );
        assert_eq!(
            font("Open Sans Semi-Light 11"),
            ("Open Sans".to_string(), true)
        );
        assert_eq!(font("Sans Bold"), ("Sans".to_string(), false));
        assert_eq!(font("  Noto   Sans  "), ("Noto Sans".to_string(), false));
        // A single word is the family even when it is also a style name.
        assert_eq!(font("Light"), ("Light".to_string(), false));
        assert_eq!(font("Bold 12"), ("Bold".to_string(), false));
        // Style words are not matched in capitals when they are the family; elsewhere they are.
        assert_eq!(font("Sans LIGHT 10"), ("Sans".to_string(), true));
        // Only the size is taken off the end; a number inside the name stays.
        assert_eq!(
            font("Source Code 3 Pro 10"),
            ("Source Code 3 Pro".to_string(), false)
        );
        assert_eq!(font("11"), (String::new(), false));
        // The name ends up in a style rule: anything but letters, digits, spaces and hyphens goes.
        assert_eq!(
            font("My'Font;}{ Sans-Serif 11"),
            ("MyFont Sans-Serif".to_string(), false)
        );
        assert_eq!(
            font("Noto Sans CJK 日本 10"),
            ("Noto Sans CJK 日本".to_string(), false)
        );
    }

    #[test]
    fn a_font_named_like_a_number_loses_its_name() {
        // The size is whatever parses as a float, so words Rust reads as numbers are taken for it.
        assert_eq!(parse_desktop_font("Sans inf"), ("Sans".to_string(), false));
        assert_eq!(parse_desktop_font("Infinity"), (String::new(), false));
        assert_eq!(parse_desktop_font("NaN"), (String::new(), false));
    }
}
