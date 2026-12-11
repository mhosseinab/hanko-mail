//! The state Tauri manages for every command, and the one way to the database.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;
use tokio::sync::Notify;

use crate::db::{self, Db};
use crate::imap::Session;
use crate::{signin, updates};

pub struct AppState {
    pub(crate) db: Db,
    /// One spare connection per account for things the user is waiting on
    /// (opening a message, changing a flag). Background sync has its own.
    pub(crate) interactive: tokio::sync::Mutex<HashMap<i64, Session>>,
    /// Wakes an account's background task out of its idle wait.
    pub(crate) wakers: Mutex<HashMap<i64, Arc<Notify>>>,
    /// Ends an account's wait after a failed sync: the user asked for another attempt, or
    /// corrected the account. Queued work, such as a saved draft, does not.
    pub(crate) retries: Mutex<HashMap<i64, Arc<Notify>>>,
    /// Wakes the outbox worker when something is queued.
    pub(crate) outbox_wake: Notify,
    /// True once the tray icon exists, so the window may hide there instead of quitting.
    pub(crate) tray: std::sync::atomic::AtomicBool,
    /// A newer version, once the daily check has found one.
    pub(crate) update: Mutex<Option<updates::Available>>,
    /// OAuth access tokens per account, with their expiry (Unix seconds).
    pub(crate) tokens: Mutex<HashMap<i64, (String, i64)>>,
    /// Microsoft Graph access tokens per Outlook account, for its categories.
    pub(crate) graph_tokens: Mutex<HashMap<i64, (String, i64)>>,
    /// The browser sign-in currently owned by an account dialog.
    pub(crate) sign_ins: signin::SignIns,
    /// One renewal at a time per account, so a rotated refresh token is never used twice.
    /// Held across the network request; other accounts renew meanwhile.
    pub(crate) renewals: Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>,
    /// Held briefly while credentials are written, and while an account and its token are
    /// deleted, so a renewal or sign-in cannot put back the credential of a removed account.
    pub(crate) credentials: tokio::sync::Mutex<()>,
}

impl AppState {
    /// The database connection, locked. The same guard `db::lock` gives: hold it only as long
    /// as the query needs, and never across an `.await`.
    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        db::lock(&self.db)
    }
}
