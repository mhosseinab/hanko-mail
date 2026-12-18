//! Every event the engine sends to the interface. Names and payloads are part of the
//! boundary (`tests/contract/events.txt`), so each has one method and no other file names one.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::ai::{Live, Review, Step, SuggestionsProgress};
use crate::model::{CalendarAccount, FilesProgress, Progress};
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

pub struct Events(AppHandle);

impl Events {
    pub fn new(app: &AppHandle) -> Self {
        Self(app.clone())
    }

    pub fn sync_progress(&self, mut progress: Progress) {
        // Failures already carry the generation that opened the connection.
        if progress.sign_in_generation.is_none() {
            progress.sign_in_generation = Some(self.0.state::<AppState>().sign_in_generation(progress.account_id));
        }
        // A closed window is not an error: nobody is listening, and the next start re-reads.
        let _ = self.0.emit("sync-progress", progress);
    }

    pub fn mail_changed(&self, account_id: i64) {
        let _ = self.0.emit("mail-changed", account_id);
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

    /// The account's calendars or their instances changed.
    pub fn calendar_changed(&self, account_id: i64) {
        let _ = self.0.emit("calendar-changed", account_id);
    }

    /// How the account's calendars last synced, after every refresh.
    pub fn calendar_status(&self, account: &CalendarAccount) {
        let _ = self.0.emit("calendar-status", account);
    }

    /// A calendar reminder: a notice from the system, not an event for the interface. The
    /// reminder task picked what it says (`calendar/reminders.rs`).
    /// A follow-up reminder fired (nobody replied in time), or a deadline's day came.
    pub fn reminder(&self, title: &str, body: &str) {
        let _ = self.0.notification().builder().title(title).body(body).show();
    }

    pub fn calendar_reminder(&self, title: &str, body: &str) {
        let _ = self.0.notification().builder().title(title).body(body).show();
    }

    pub fn ai_step(&self, step: Step) {
        let _ = self.0.emit("ai-step", step);
    }

    pub fn ai_review(&self, review: Review) {
        let _ = self.0.emit("ai-review", review);
    }

    pub fn ai_live(&self, live: Live) {
        let _ = self.0.emit("ai-live", live);
    }

    /// How far Auto-Drafts has come with the suggested replies for new mail.
    pub fn suggestions_progress(&self, progress: SuggestionsProgress) {
        let _ = self.0.emit("suggestions-progress", progress);
    }

    pub fn files_progress(&self, progress: FilesProgress) {
        let _ = self.0.emit("files-progress", progress);
    }

    pub fn update_progress(&self, percent: u8) {
        let _ = self.0.emit("update-progress", percent);
    }

    pub fn update_available(&self, found: &Option<updates::Available>) {
        let _ = self.0.emit("update-available", found);
    }
}

impl Events {
    /// A click on the notice opens `open`, on every system: the notification plugin reports
    /// clicks only on phones, so notify-rust shows the notice and waits for the click.
    fn announce(&self, title: String, body: String, open: i64) {
        let app = self.0.clone();
        #[cfg(not(target_os = "linux"))]
        let id = app.config().identifier.clone();
        std::thread::spawn(move || {
            // macOS and Windows show the notice as the app their identifier names.
            #[cfg(target_os = "macos")]
            let _ = notify_rust::set_application(&id);
            let mut notice = notify_rust::Notification::new();
            notice.appname("HankoMail").summary(&title).body(&body);
            // Linux reports a click on the notice only when it offers the "default" action.
            #[cfg(target_os = "linux")]
            notice.action("default", "Open");
            #[cfg(target_os = "windows")]
            notice.app_id(&id);
            if let Ok(handle) = notice.show() {
                let _ = handle.wait_for_response(|response: &notify_rust::NotificationResponse| {
                    if matches!(response, notify_rust::NotificationResponse::Default) {
                        crate::app::show_window(&app);
                        Events(app.clone()).notice_opened(open);
                    }
                });
            }
        });
    }

    fn notice_opened(&self, id: i64) {
        let _ = self.0.emit("notice-opened", id);
    }
}

impl sync::Notifier for Events {
    fn progress(&self, progress: Progress) {
        self.sync_progress(progress);
    }
    fn changed(&self, account_id: i64) {
        self.mail_changed(account_id);
    }
    fn file_reader(&self) -> Option<std::sync::Arc<crate::extract::reader::Reader>> {
        Some(self.0.state::<AppState>().files.clone())
    }
    fn files(&self, progress: FilesProgress) {
        self.files_progress(progress);
    }
    fn new_mail_opening(&self, account_id: i64, mail: &[(String, String)], open: i64) {
        let app = self.0.clone();
        let mail = mail.to_vec();
        tauri::async_runtime::spawn(async move {
            let notice = app.state::<AppState>().read(move |conn| {
                let name = db::list_accounts(conn)?.into_iter().find(|a| a.id == account_id)
                    .map(|a| a.name).unwrap_or_default();
                db::announcement(conn, account_id, &name, &mail)
            }).await;
            if let Ok(Some((title, body))) = notice {
                Events::new(&app).announce(title, body, open);
            }
        });
    }
}
