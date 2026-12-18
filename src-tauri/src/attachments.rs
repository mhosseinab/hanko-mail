//! Attachments: reading one from the server, saving it, and the private temporary copies that
//! are handed to another program. The file dialogs and the opener are Tauri's and live in
//! `commands/messages.rs`; what is decided here has no window in it.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use crate::db;
use crate::error::{Error, Result};
use crate::extract::{is_web_page, to_html, FileText, Status};
use crate::imap;
use crate::now;
use crate::parse;
use crate::sessions::{return_session, take_session};
use crate::state::AppState;

/// The complete original message, kept here for POP3, otherwise fetched from the server.
pub(crate) async fn fetch_raw(state: &AppState, id: i64) -> Result<Vec<u8>> {
    // A POP3 message's original is kept here: the server may no longer have it.
    if let Some(raw) = state.read_in_turns(move |db| db::pop3_original(db, id)).await? {
        return Ok(raw);
    }
    let location = state.read(move |conn| db::location(conn, id)).await?.ok_or(Error(
        "This message is still being moved. Try again in a moment.".into(),
    ))?;
    let mut session = take_session(state, location.account_id).await?;
    let selected = session.select(&location.folder_path).await?;
    if selected.uid_validity != location.validity { return Err("The mailbox changed. Sync again.".into()); }
    let fetched = imap::fetch(&mut session, &location.uid.to_string(), "(UID BODY.PEEK[])").await?;
    let raw = fetched.iter().find(|f| f.uid == Some(location.uid)).and_then(|f| f.body()).map(<[u8]>::to_vec);
    return_session(state, location.account_id, session).await;
    raw.ok_or(Error("This message is no longer on the server.".into()))
}

/// On Linux the file dialogs go through the XDG desktop portal, with zenity as the dialog
/// library's fallback. With neither, a dialog would silently not open: say what is missing.
pub fn check_file_dialog() -> Result<()> {
    #[cfg(target_os = "linux")]
    if !portal_file_chooser() && !zenity_installed() {
        return Err(Error(
            "No file dialog is available. Install xdg-desktop-portal and a portal for your desktop, such as xdg-desktop-portal-gtk, then try again.".into(),
        ));
    }
    Ok(())
}

/// Whether the desktop portal offers a file chooser. Asking starts the portal if it is not running.
#[cfg(target_os = "linux")]
fn portal_file_chooser() -> bool {
    let Ok(bus) = zbus::blocking::Connection::session() else {
        return false;
    };
    bus.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &("org.freedesktop.portal.FileChooser", "version"),
    )
    .is_ok()
}

#[cfg(target_os = "linux")]
fn zenity_installed() -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("zenity").is_file()))
}

/// File types HankoMail hands to another program: documents, pictures, sound, video
/// and archives. The name and content of an attachment are chosen by the sender, so
/// everything else (programs, scripts, web pages, installers, files without a type)
/// can only be saved, never opened from here. Old Office formats (`.doc`, `.xls`, `.ppt`)
/// can carry macros and `.rtf` is a common carrier of exploits, so they are saved first too.
const OPENABLE: &[&str] = &[
    "pdf", "txt", "csv", "tsv", "md", "log", "ics", "vcf", "eml", "epub", "docx", "xlsx", "pptx",
    "odt", "ods", "odp", "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "avif",
    "mp3", "wav", "ogg", "oga", "flac", "m4a", "opus", "mp4", "m4v", "mkv", "webm", "mov", "avi",
    "zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar",
];

fn openable(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ending)| OPENABLE.contains(&ending.to_ascii_lowercase().as_str()))
}

/// Write `data` to `path` readable by this user only, from the first byte: the folders
/// are created private and the file is created private, not changed afterwards. The
/// copy is not encrypted. (On Windows the cache folder is already private to the user.)
fn write_private(
    dir: &std::path::Path,
    path: &std::path::Path,
    data: &[u8],
) -> std::io::Result<()> {
    use std::io::Write;
    let mut folders = std::fs::DirBuilder::new();
    folders.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        folders.mode(0o700);
        folders.create(dir)?;
        // Folders made earlier, or by an older version, are made private too.
        for folder in [dir.parent(), Some(dir)].into_iter().flatten() {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    #[cfg(not(unix))]
    folders.create(dir)?;
    // Opened before, and perhaps still open: Windows does not let a file in use be written again.
    if std::fs::read(path).is_ok_and(|there| there == data) {
        return Ok(());
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    // A file that was already there keeps its old mode when opened: set it before writing.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(data)
}

/// How long an opened attachment stays in the temporary folder.
const OPENED_FOR: Duration = Duration::from_secs(30 * 60);

/// Remove opened attachments that have been lying around for a while.
/// Called often; looks at the folder about once a minute.
pub fn remove_old_opened(opened: Result<std::path::PathBuf>) {
    static LAST: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    if now() - LAST.load(std::sync::atomic::Ordering::Relaxed) < 60 {
        return;
    }
    LAST.store(now(), std::sync::atomic::Ordering::Relaxed);
    tokio::task::spawn_blocking(move || clean_opened(opened));
}

fn clean_opened(opened: Result<std::path::PathBuf>) {
    let Ok(entries) = opened.and_then(|dir| Ok(std::fs::read_dir(dir)?)) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age > OPENED_FOR);
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// One attachment of a message (by its position): the one the viewer holds, or else fetched from the server.
pub async fn read_attachment(state: &AppState, id: i64, index: usize) -> Result<Arc<Vec<u8>>> {
    let kept = state.viewing.lock().unwrap().get(&(id, index)).cloned();
    if let Some(bytes) = kept {
        return Ok(bytes);
    }
    let raw = fetch_raw(state, id).await?;
    tokio::task::spawn_blocking(move || parse::attachment_bytes(&raw, index)).await?
        .map(Arc::new).ok_or(Error("That attachment could not be read.".into()))
}

type Opening = Arc<tokio::sync::Mutex<()>>;

fn opening(state: &AppState, id: i64, index: usize) -> Opening {
    state.opening.lock().unwrap().entry((id, index)).or_default().clone()
}

/// An earlier download must not put bytes back after a close or reopen.
fn keep(state: &AppState, key: (i64, usize), loading: &Opening, bytes: Arc<Vec<u8>>) -> Result<()> {
    let active = state.opening.lock().unwrap();
    if !active.get(&key).is_some_and(|current| Arc::ptr_eq(current, loading)) {
        return Err(Error("The attachment was closed.".into()));
    }
    state.viewing.lock().unwrap().insert(key, bytes);
    Ok(())
}

async fn page_bytes(state: &AppState, id: i64, index: usize) -> Result<Arc<Vec<u8>>> {
    let loading = opening(state, id, index);
    let _turn = loading.lock().await;
    let bytes = read_attachment(state, id, index).await?;
    keep(state, (id, index), &loading, bytes.clone())?;
    Ok(bytes)
}

/// A page of an attached PDF, for the viewer.
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
pub struct AttachmentPage {
    /// How many pages the file has.
    pub pages: u32,
    /// A PNG in Base64. Empty when this page cannot be drawn.
    pub picture: String,
}

/// Draws one page (counted from 1), about `width` pixels wide. Nothing of it is written to disk.
pub async fn page(state: &AppState, id: i64, index: usize, page: u32, width: u32) -> Result<AttachmentPage> {
    use base64::Engine;
    let bytes = page_bytes(state, id, index).await?;
    let drawn = state.files.draw(bytes, page, width).await?.map_err(|status| {
        Error(match status {
            Status::Locked => "This PDF needs a password. Open it in the default app to enter it.".into(),
            Status::TooLarge => "This PDF is too large to show here. Open it in the default app, or save it.".into(),
            _ => "This PDF could not be shown. Open it in the default app, or save it.".to_string(),
        })
    })?;
    tokio::task::spawn_blocking(move || AttachmentPage {
        pages: drawn.pages, picture: base64::engine::general_purpose::STANDARD.encode(drawn.png),
    }).await.map_err(Into::into)
}

/// The viewer of this attachment was closed.
pub fn close(state: &AppState, id: i64, index: usize) {
    let mut active = state.opening.lock().unwrap();
    active.remove(&(id, index));
    state.viewing.lock().unwrap().remove(&(id, index));
}

/// What an attached file says, for the viewer.
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct AttachmentText {
    /// `pieces` is one cleaned web page. Otherwise it is simple HTML made from the text of the file.
    pub web_page: bool,
    pub pieces: Vec<String>,
    /// Why not all of the file is here, or empty.
    pub note: String,
    /// Whether HankoMail hands this kind of file to another program.
    pub openable: bool,
}

/// Reads a web page, a Word file or a sheet. Nothing of it is written to disk. A file that could be
/// read is kept until the viewer closes, for opening and saving it.
pub async fn text(state: &AppState, id: i64, index: usize) -> Result<AttachmentText> {
    let loading = opening(state, id, index);
    let raw = fetch_raw(state, id).await?;
    let (name, mime, bytes) = tokio::task::spawn_blocking(move || parse::attachment_part(&raw, index)).await?
        .ok_or(Error("That attachment could not be read.".into()))?;
    let bytes = Arc::new(bytes);
    let read = state.files.show(name.clone(), mime.clone(), bytes.clone()).await;
    let read = read.map_err(|_| Error("Attached files cannot be read on this computer at the moment.".into()))?;
    if matches!(read.status, Status::Read | Status::Partial) {
        keep(state, (id, index), &loading, bytes)?;
    }
    Ok(tokio::task::spawn_blocking(move || shown(&name, &mime, read)).await?)
}

fn shown(name: &str, mime: &str, read: FileText) -> AttachmentText {
    let web_page = is_web_page(name, mime);
    let texts = read.parts.into_iter().map(|part| part.text);
    let pieces: Vec<String> = if web_page { texts.collect() } else { texts.flat_map(|text| to_html(&text)).collect() };
    let note = match read.status {
        Status::Read if pieces.is_empty() => "There is no text in this file.",
        Status::Read => "",
        Status::Partial => "Only the first part of this file is shown.",
        Status::Locked => "This file needs a password, so it cannot be shown here.",
        Status::TooLarge => "This file is too large to show here.",
        Status::Scan | Status::Unsupported | Status::Broken => "This file could not be shown.",
    };
    AttachmentText { web_page, pieces, note: note.into(), openable: openable(name) }
}

/// Write an attachment where the user chose to save it.
pub async fn write_attachment(
    state: &AppState,
    id: i64,
    index: usize,
    path: &std::path::Path,
) -> Result<()> {
    let data = read_attachment(state, id, index).await?;
    tokio::fs::write(path, data.as_slice())
        .await
        .map_err(|e| Error(format!("Could not save the file: {e}")))
}

/// Write the whole message where the user chose to save it.
pub async fn write_message(state: &AppState, id: i64, path: &std::path::Path) -> Result<()> {
    let raw = fetch_raw(state, id).await?;
    tokio::fs::write(path, raw)
        .await
        .map_err(|e| Error(format!("Could not save the file: {e}")))
}

/// Write one attachment to a private temporary folder so another program can open it. Returns
/// the file's path and the name it was given. `opened` is the folder for all opened attachments.
pub async fn write_opened(
    state: &AppState,
    id: i64,
    index: usize,
    name: String,
    opened: Result<std::path::PathBuf>,
) -> Result<(std::path::PathBuf, String)> {
    let data = read_attachment(state, id, index).await?;
    write_opened_bytes(name,data,opened?.join(format!("{id}-{index}"))).await
}

pub(crate) async fn write_opened_bytes(name: String, data: Arc<Vec<u8>>, dir: std::path::PathBuf) -> Result<(std::path::PathBuf,String)> {
    // Only the file name itself: a name from a message must never choose the folder.
    let name = std::path::Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("attachment")
        .to_string();
    if !openable(&name) {
        return Err(Error(format!("For your safety HankoMail does not open this kind of file from mail. Save {name} first if you trust the sender.")));
    }
    let path = dir.join(&name);
    let target = path.clone();
    tokio::task::spawn_blocking(move || write_private(&dir, &target, &data))
        .await?
        .map_err(|e| Error(format!("Could not write the file: {e}")))?;
    Ok((path, name))
}

#[cfg(test)]
mod tests {
    use super::{write_private, OPENABLE};
    use crate::extract::Status;

    /// A folder of its own under the system's temporary one, empty and removed by the caller.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hankomail-s1-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_documents_and_media_open_from_mail() {
        for no in [
            "html",
            "htm",
            "svg",
            "desktop",
            "sh",
            "exe",
            "jar",
            "js",
            "flatpakref",
            "docm",
            "doc",
            "xls",
            "ppt",
            "rtf",
            "",
        ] {
            assert!(!OPENABLE.contains(&no), "{no}");
        }
        assert!(
            OPENABLE.contains(&"pdf") && OPENABLE.contains(&"docx") && OPENABLE.contains(&"png")
        );
    }

    #[test]
    fn opened_attachments_are_private_from_the_start() {
        let base = std::env::temp_dir().join(format!("hankomail-test-{}", std::process::id()));
        let dir = base.join("opened-attachments").join("1-0");
        let path = dir.join("letter.pdf");
        super::write_private(&dir, &path, b"secret").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"secret");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode =
                |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(&dir), 0o700);
            assert_eq!(mode(dir.parent().unwrap()), 0o700);
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn private_files_replace_older_looser_ones() {
        let base = scratch("private");
        let dir = base.join("opened").join("7-1");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.txt");
        std::fs::write(&path, b"a much longer earlier content").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for p in [&dir, dir.parent().unwrap()] {
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        write_private(&dir, &path, b"new").unwrap();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"new",
            "truncated, not overwritten in place"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode =
                |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(&dir), 0o700);
            assert_eq!(mode(dir.parent().unwrap()), 0o700);
            // Only the folder and its parent are made private, not the one above.
            assert_ne!(mode(&base), 0o700);
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_private_file_that_cannot_be_written_is_an_error() {
        let base = scratch("private-fails");
        let blocker = base.join("file");
        std::fs::write(&blocker, b"x").unwrap();
        // The folder to make is a file.
        assert!(write_private(&blocker, &blocker.join("a.txt"), b"x").is_err());
        // The file to make is a folder.
        let dir = base.join("dir");
        std::fs::create_dir_all(dir.join("inside")).unwrap();
        assert!(write_private(&dir, &dir.join("inside"), b"x").is_err());
        std::fs::remove_dir_all(base).unwrap();
    }

    const TWO_FILES: &[u8] = b"From: ann@example.com\r\nTo: me@example.com\r\nSubject: Files\r\nMIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nTwo files.\r\n\
--b\r\nContent-Type: image/png\r\nContent-Disposition: attachment; filename=a.png\r\n\r\nfirst\r\n\
--b\r\nContent-Type: application/pdf\r\nContent-Disposition: attachment; filename=notes.pdf\r\nContent-Transfer-Encoding: base64\r\n\r\nJVBERi0xLjQ=\r\n--b--\r\n";

    #[tokio::test]
    async fn the_clicked_file_is_written_for_the_program_that_opens_it() {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'me@example.com', 'Me', 'pop3');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (1, 1, 'INBOX', 'Inbox', 'inbox');",
        )
        .unwrap();
        let id = crate::db::store_pop3_download(&mut conn, 1, 1, "u1", TWO_FILES, &crate::parse::parse_header(TWO_FILES), 5).unwrap();
        let state = crate::state::AppState::new(conn);
        let base = scratch("opened");

        // The name comes from the sender: only its last part is used.
        let (path, name) = super::write_opened(&state, id, 1, "../../notes.pdf".into(), Ok(base.clone())).await.unwrap();
        assert_eq!(name, "notes.pdf");
        assert_eq!(path, base.join(format!("{id}-1")).join("notes.pdf"));
        assert_eq!(std::fs::read(&path).unwrap(), b"%PDF-1.4");

        // A kind that could run something is refused, and nothing is written.
        let refused = super::write_opened(&state, id, 0, "a.exe".into(), Ok(base.clone())).await.unwrap_err();
        assert!(refused.0.contains("does not open this kind of file"));
        assert!(!base.join(format!("{id}-0")).exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    fn two_files() -> (crate::state::AppState, i64) {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'me@example.com', 'Me', 'pop3');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (1, 1, 'INBOX', 'Inbox', 'inbox');",
        )
        .unwrap();
        let id = crate::db::store_pop3_download(&mut conn, 1, 1, "u1", TWO_FILES, &crate::parse::parse_header(TWO_FILES), 5).unwrap();
        (crate::state::AppState::new(conn), id)
    }

    /// The other program may still hold the copy: Windows then lets nobody write to it.
    #[tokio::test]
    async fn a_file_that_is_still_open_in_another_program_opens_again() {
        let (state, id) = two_files();
        let base = scratch("again");
        let (path, _) = super::write_opened(&state, id, 1, "notes.pdf".into(), Ok(base.clone())).await.unwrap();
        let mut held = std::fs::metadata(&path).unwrap().permissions();
        held.set_readonly(true);
        std::fs::set_permissions(&path, held).unwrap();
        assert_eq!(super::write_opened(&state, id, 1, "notes.pdf".into(), Ok(base.clone())).await.unwrap().0, path);

        // Some versions of Windows keep a read-only file.
        let _ = std::fs::remove_dir_all(base);
    }

    #[tokio::test]
    async fn a_file_in_the_viewer_is_read_once_and_forgotten_when_the_viewer_closes() {
        let (state, id) = two_files();
        let kept = |index| state.viewing.lock().unwrap().get(&(id, index)).cloned();

        // The program of this test draws nothing, so each page is an error. The file is kept all the same.
        assert!(super::page(&state, id, 1, 1, 600).await.is_err());
        let first = kept(1).unwrap();
        assert_eq!(first.as_slice(), b"%PDF-1.4");

        // A file that was closed while it was on its way arrives late: the one that is shown stays.
        assert!(super::page(&state, id, 0, 1, 600).await.is_err());
        assert!(super::page(&state, id, 1, 2, 600).await.is_err());
        assert!(std::sync::Arc::ptr_eq(&first, &kept(1).unwrap()), "read a second time");

        super::close(&state, id, 0);
        assert!(kept(0).is_none() && kept(1).is_some());
        super::close(&state, id, 1);
        assert!(kept(1).is_none());
    }

    /// With the message gone from here, only the file that the viewer holds can be given.
    #[tokio::test]
    async fn a_file_in_the_viewer_is_opened_and_saved_without_reading_the_message_again() {
        let (state, id) = two_files();
        assert!(super::page(&state, id, 1, 1, 600).await.is_err());
        state.write(|conn| Ok(conn.execute_batch("DELETE FROM messages;")?)).await.unwrap();

        let base = scratch("held");
        let (path, _) = super::write_opened(&state, id, 1, "notes.pdf".into(), Ok(base.join("opened"))).await.unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"%PDF-1.4");
        super::write_attachment(&state, id, 1, &base.join("saved.pdf")).await.unwrap();
        assert_eq!(std::fs::read(base.join("saved.pdf")).unwrap(), b"%PDF-1.4");

        super::close(&state, id, 1);
        assert!(super::write_attachment(&state, id, 1, &base.join("late.pdf")).await.is_err());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_viewer_gets_the_text_in_pieces_and_a_note_when_something_is_missing() {
        let part = |text: &str| crate::extract::Part { page: None, text: text.into() };
        let file = |status, parts| crate::extract::FileText { status, parts };
        let shown = |name: &str, read| super::shown(name, "", read);

        let page = shown("a.html", file(Status::Read, vec![part("<b>x</b>")]));
        assert!(page.web_page && !page.openable && page.note.is_empty());
        assert_eq!(page.pieces, ["<b>x</b>"]);

        let sheets = shown("a.XLSX", file(Status::Partial, vec![part("## A\n| 1 |"), part("## B\n| <2> |")]));
        assert!(!sheets.web_page && sheets.openable);
        assert_eq!(sheets.pieces, ["<h2>A</h2><table><tr><td>1</td></tr></table>", "<h2>B</h2><table><tr><td>&lt;2&gt;</td></tr></table>"]);
        assert_eq!(sheets.note, "Only the first part of this file is shown.");

        for (status, note) in [
            (Status::Read, "There is no text in this file."),
            (Status::Locked, "This file needs a password, so it cannot be shown here."),
            (Status::TooLarge, "This file is too large to show here."),
            (Status::Broken, "This file could not be shown."),
            (Status::Unsupported, "This file could not be shown."),
        ] {
            assert_eq!(shown("a.docm", file(status, vec![])).note, note);
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_document_in_the_viewer_is_kept_until_it_closes() {
        let (mut state, id) = two_files();
        let answer = r#"cat >/dev/null; echo '{"status":"read","parts":[{"page":null,"text":"x"}]}'"#;
        state.files = std::sync::Arc::new(crate::extract::reader::Reader::new("/bin/sh".into(), Box::leak(Box::new(["-c", answer]))));
        assert_eq!(super::text(&state, id, 1).await.unwrap().pieces.len(), 1);
        assert_eq!(state.viewing.lock().unwrap()[&(id, 1)].as_slice(), b"%PDF-1.4");
        super::close(&state, id, 1);
        assert!(state.viewing.lock().unwrap().is_empty());
    }

    /// The program of this test is no reader of files.
    #[tokio::test]
    async fn a_file_that_cannot_be_read_says_so_and_is_not_kept() {
        let (mut state, id) = two_files();
        let text = super::text(&state, id, 1).await.unwrap();
        assert_eq!((text.note.as_str(), text.pieces.len(), text.openable), ("This file could not be shown.", 0, true));
        assert_eq!(super::text(&state, id, 9).await.err().unwrap().0, "That attachment could not be read.");
        state.files = std::sync::Arc::new(crate::extract::reader::Reader::new("/no/such/program".into(), &[]));
        let error = super::text(&state, id, 1).await.err().unwrap();
        assert_eq!(error.0, "Attached files cannot be read on this computer at the moment.");
        assert!(state.viewing.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn responsiveness_closing_while_the_first_page_loads_releases_the_file() {
        let (state, id) = two_files();
        let mut loading = std::pin::pin!(super::page(&state, id, 1, 1, 600));
        assert!(futures::poll!(&mut loading).is_pending());
        super::close(&state, id, 1);
        let _ = loading.await;
        assert!(state.viewing.lock().unwrap().is_empty());
    }
}
