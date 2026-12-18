//! The state Tauri manages for every command, and the one way to the database.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use tokio::sync::Notify;

use crate::db::{self, Db};
use crate::error::Result;
use crate::extract::{child::ARGUMENT, reader::Reader};
use crate::imap::Session;
use crate::{signin, updates};

pub struct AppState {
    /// The one connection that writes. Work on it waits for whatever is being written.
    pub(crate) db: Db,
    /// A connection that only reads, so that nothing the user looks at waits for a write.
    pub(crate) reader: Db,
    /// One more that only reads, for the queries of a model, so that nothing else waits for them.
    pub(crate) asking: Db,
    /// One spare connection per account for things the user is waiting on
    /// (opening a message, changing a flag). Background sync has its own.
    pub(crate) interactive: tokio::sync::Mutex<HashMap<i64, Session>>,
    /// Wakes an account's background task out of its idle wait.
    pub(crate) wakers: Mutex<HashMap<i64, Arc<Notify>>>,
    /// Ends an account's wait after a failed sync: the user asked for another attempt, or
    /// corrected the account. Queued work, such as a saved draft, does not.
    pub(crate) retries: Mutex<HashMap<i64, Arc<Notify>>>,
    /// Stop the active mail task before its account ID can be reused.
    pub(crate) sync_stops: Mutex<HashMap<i64, tokio::sync::watch::Sender<()>>>,
    /// Wakes the outbox worker when something is queued.
    pub(crate) outbox_wake: Notify,
    /// True once the tray icon exists, so the window may hide there instead of quitting.
    pub(crate) tray: AtomicBool,
    /// Two settings the window needs while it closes, when it must not wait for the database.
    pub(crate) close_to_tray: AtomicBool,
    pub(crate) tray_hint_shown: AtomicBool,
    /// A newer version, once the daily check has found one.
    pub(crate) update: Mutex<Option<updates::Available>>,
    /// Verified update bytes stay in this process until the interface has saved all drafts.
    pub(crate) downloaded: tokio::sync::Mutex<Option<(tauri_plugin_updater::Update, Vec<u8>)>>,
    /// OAuth access tokens per account, with their expiry (Unix seconds).
    pub(crate) tokens: Mutex<HashMap<i64, (String, i64)>>,
    /// Microsoft Graph access tokens per Outlook account, for its categories.
    pub(crate) graph_tokens: Mutex<HashMap<i64, (String, i64)>>,
    /// Which browser sign-in a renewal or a sync attempt started under.
    pub(crate) sign_in_generations: Mutex<HashMap<i64, u64>>,
    /// The browser sign-in currently owned by an account dialog.
    pub(crate) sign_ins: signin::SignIns,
    /// One renewal at a time per account, so a rotated refresh token is never used twice.
    /// Held across the network request; other accounts renew meanwhile.
    pub(crate) renewals: crate::sessions::Renewals,
    /// Held briefly while credentials are written, and while an account and its token are
    /// deleted, so a renewal or sign-in cannot put back the credential of a removed account.
    pub(crate) credentials: tokio::sync::Mutex<()>,
    /// The requests to a model that can still be stopped.
    pub(crate) ai_calls: crate::ai::Calls,
    /// Reads the attached files of mail.
    pub(crate) files: Arc<Reader>,
    /// Concurrent page requests share one download. Closing the viewer invalidates it.
    pub(crate) opening: Mutex<HashMap<(i64, usize), Arc<tokio::sync::Mutex<()>>>>,
    /// The attached files in the viewer, by their message and their place there. They are only
    /// ever in memory, so that each page does not download the file again.
    pub(crate) viewing: Mutex<HashMap<(i64, usize), Arc<Vec<u8>>>>,
}

impl AppState {
    /// One connection for everything, as a database in memory needs.
    #[cfg(test)]
    pub(crate) fn new(conn: Connection) -> Self {
        let db = Arc::new(Mutex::new(conn));
        Self::over(db.clone(), db)
    }

    pub(crate) fn with_reader(writer: Connection, reader: Connection) -> Self {
        Self::over(Arc::new(Mutex::new(writer)), Arc::new(Mutex::new(reader)))
    }

    fn over(db: Db, reader: Db) -> Self {
        let renewals = crate::sessions::Renewals::default();
        Self {
            db,
            asking: reader.clone(),
            reader,
            interactive: Default::default(),
            wakers: Default::default(),
            retries: Default::default(),
            sync_stops: Default::default(),
            outbox_wake: Notify::new(),
            tray: Default::default(),
            close_to_tray: AtomicBool::new(true),
            tray_hint_shown: Default::default(),
            update: Default::default(),
            downloaded: Default::default(),
            tokens: Default::default(),
            graph_tokens: Default::default(),
            sign_in_generations: Default::default(),
            sign_ins: Default::default(),
            renewals: renewals.clone(),
            credentials: Default::default(),
            ai_calls: Default::default(),
            // Without a path every start fails, and the files stay unread.
            files: Arc::new(Reader::with_renewals(std::env::current_exe().unwrap_or_default(), &[ARGUMENT], renewals)),
            opening: Default::default(),
            viewing: Default::default(),
        }
    }

    pub(crate) fn sign_in_generation(&self, id: i64) -> u64 {
        self.sign_in_generations.lock().unwrap().get(&id).copied().unwrap_or_default()
    }

    /// Called under the credentials lock immediately after saving the browser's refresh token.
    pub(crate) fn cache_browser_sign_in(&self, id: i64, tokens: crate::oauth::Tokens) {
        let expires = crate::now() + tokens.expires_in;
        self.tokens.lock().unwrap().insert(id, (tokens.access_token, expires));
        *self.sign_in_generations.lock().unwrap().entry(id).or_default() += 1;
    }

    /// Reads for the interface, on a thread made for waiting: neither the window nor the threads
    /// that run the tasks ever wait for the database.
    pub(crate) async fn read<T: Send + 'static>(&self, work: impl FnOnce(&Connection) -> Result<T> + Send + 'static) -> Result<T> {
        self.read_in_turns(move |db| work(&db::lock(db))).await
    }

    /// Like `read`, for writing. `work` runs at a stretch: keep it short.
    pub(crate) async fn write<T: Send + 'static>(&self, work: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static) -> Result<T> {
        self.write_in_turns(move |db| work(&mut db::lock(db))).await
    }

    /// Like `read`, for work that may take long: it locks the connection for a part at a time.
    pub(crate) async fn read_in_turns<T: Send + 'static>(&self, work: impl FnOnce(&Db) -> Result<T> + Send + 'static) -> Result<T> {
        let db = self.reader.clone();
        tokio::task::spawn_blocking(move || work(&db)).await?
    }

    /// Like `write`, for work that may take long: it locks the connection for a part at a time.
    pub(crate) async fn write_in_turns<T: Send + 'static>(&self, work: impl FnOnce(&Db) -> Result<T> + Send + 'static) -> Result<T> {
        crate::sync::in_turns(&self.db, work).await
    }

    /// Watch an in-memory test connection shared by reads and writes. Verify
    /// that SQL ran, and that none ran on the calling async runtime thread.
    #[cfg(test)]
    pub(crate) fn check_background_sql(db: &Db) -> impl FnOnce() {
        let caller = std::thread::current().id();
        let ran = Arc::new(AtomicBool::new(false));
        let blocked = Arc::new(AtomicBool::new(false));
        let (seen, here) = (ran.clone(), blocked.clone());
        use std::sync::atomic::Ordering::Relaxed;
        db::lock(db).progress_handler(1, Some(move || {
            seen.store(true, Relaxed);
            if std::thread::current().id() == caller { here.store(true, Relaxed); }
            false
        }));
        move || {
            assert!(ran.load(Relaxed), "no SQL observed");
            assert!(!blocked.load(Relaxed), "SQL ran on the async worker");
        }
    }

    /// The connection that writes, locked on the calling thread. Only for tests: the app goes
    /// through the methods above, which wait on a thread made for it.
    #[cfg(test)]
    pub(crate) fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        db::lock(&self.db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reading and writing both happen on a thread made for waiting: while another thread holds
    /// the writing connection, a read answers and the one thread that runs the tasks stays free.
    #[tokio::test]
    async fn a_read_answers_while_the_writing_connection_is_held() {
        let (writer, reader) = (Connection::open_in_memory().unwrap(), Connection::open_in_memory().unwrap());
        let state = Arc::new(AppState::with_reader(writer, reader));
        let db = state.db.clone();
        let (held, holding) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let holder = std::thread::spawn(move || {
            let _conn = db::lock(&db);
            held.send(()).unwrap();
            released.recv().unwrap();
        });
        holding.recv().unwrap();

        let waiting = state.clone();
        let write = tokio::spawn(async move {
            waiting.write(|conn| Ok(conn.query_row("SELECT 2", [], |r| r.get::<_, i64>(0))?)).await
        });
        tokio::task::yield_now().await; // the write now waits for its turn, off this thread
        let read = state.read(|conn| Ok(conn.query_row("SELECT 1", [], |r| r.get::<_, i64>(0))?));
        assert_eq!(read.await.unwrap(), 1);
        assert!(!write.is_finished());

        release.send(()).unwrap();
        assert_eq!(write.await.unwrap().unwrap(), 2);
        holder.join().unwrap();
    }
}
