//! Every event the engine sends to the interface. Names and payloads are part of the
//! boundary (`tests/contract/events.txt`), so each has one method and no other file names one.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::model::{FilesProgress, Progress};
use crate::state::AppState;
use crate::{db, sync, updates};

// A message that could not be sent, or was sent but not copied to Sent. (Plain comment: a doc
// comment would change the generated TypeScript.)
#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct SendFailed {
    pub id: i64,
    pub subject: String,
    pub error: String,
}

/// How far reading every matching message has come.
#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
pub struct AiProgress {
    /// The token the reading was started with.
    pub token: String,
    pub read: i64,
    pub total: i64,
}

pub struct Events(AppHandle);

impl Events {
    pub fn new(app: &AppHandle) -> Self {
        Self(app.clone())
    }

    pub fn sync_progress(&self, progress: Progress) {
        // A closed window is not an error: nobody is listening, and the next start re-reads.
        let _ = self.0.emit("sync-progress", progress);
    }

    pub fn mail_changed(&self, account_id: i64) {
        let _ = self.0.emit("mail-changed", account_id);
    }

    pub fn meaning_progress(&self, status: crate::meaning::Status) {
        let _ = self.0.emit("meaning-progress", status);
    }

    pub fn outbox_changed(&self, id: i64) {
        let _ = self.0.emit("outbox-changed", id);
    }

    pub fn send_failed(&self, failed: SendFailed) {
        let _ = self.0.emit("send-failed", failed);
    }

    pub fn sent_copy_failed(&self, failed: SendFailed) {
        let _ = self.0.emit("sent-copy-failed", failed);
    }

    pub fn ai_progress(&self, progress: AiProgress) {
        let _ = self.0.emit("ai-progress", progress);
    }

    pub fn files_progress(&self, progress: FilesProgress) {
        let _ = self.0.emit("files-progress", progress);
    }

    pub fn update_available(&self, found: &Option<updates::Available>) {
        let _ = self.0.emit("update-available", found);
    }
}

impl sync::Notifier for Events {
    fn progress(&self, progress: Progress) {
        self.sync_progress(progress);
    }
    fn changed(&self, account_id: i64) {
        self.mail_changed(account_id);
    }
    fn downloaded(&self, message_id: i64, raw: &[u8]) {
        let state = self.0.state::<AppState>();
        // Files that could not be handed over stay unread; the mail itself is stored.
        let _ = state.files.offer(&state.db, message_id, raw);
    }
    fn files(&self, progress: FilesProgress) {
        self.files_progress(progress);
    }
    fn new_mail(&self, account_id: i64, mail: &[(String, String)]) {
        let state = self.0.state::<AppState>();
        // Two or three rows of the connection that reads, which is never held for long.
        let conn = db::lock(&state.reader);
        let name = db::list_accounts(&conn)
            .ok()
            .and_then(|list| list.into_iter().find(|a| a.id == account_id))
            .map(|a| a.name)
            .unwrap_or_default();
        let Ok(Some((title, body))) = db::announcement(&conn, account_id, &name, mail) else {
            return;
        };
        drop(conn);
        let _ = self
            .0
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show();
    }
}
