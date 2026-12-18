//! The one reader of attached files: a queue, and a child process for each file in it. New mail
//! hands its files over and goes on; what does not fit into the queue is read another time.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{mpsc, watch, OwnedSemaphorePermit, Semaphore};

use super::child::{self, Drawn};
use super::{is_web_page, FileText, Limits, Status};
use crate::db::{self, AttachedFile, Db};
use crate::error::Result;
use crate::parse;
use crate::sessions::{AccountOwner, Renewals};

/// What the files in the queue may take together.
const ROOM: usize = 64 * 1024 * 1024;
/// Files from before their text was read that are looked at in one go.
const CLASSIFIED: u32 = 25;
/// How long others have the database after that.
const PAUSE: Duration = Duration::from_millis(5);

/// How many messages are looked up together.
pub(super) const TOGETHER: usize = 100;

struct Job {
    owner: AccountOwner,
    file: AttachedFile,
    bytes: Vec<u8>,
    _room: OwnedSemaphorePermit,
}

fn still_owned(conn: &rusqlite::Connection, owner: &AccountOwner, message_id: i64) -> Result<bool> {
    Ok(owner.check().is_ok() && db::message_account(conn, message_id)? == Some(owner.id))
}

fn store_text(db: &Db, owner: &AccountOwner, file: &AttachedFile, text: &FileText) -> Result<bool> {
    db::save_file_text_if_current(db.into(), file, text, |conn| still_owned(conn, owner, file.message_id))
}

pub struct Reader {
    renewals: Renewals,
    /// The app itself, which reads one file when it is started with these arguments.
    program: PathBuf,
    args: &'static [&'static str],
    room: Arc<Semaphore>,
    queue: mpsc::UnboundedSender<Job>,
    jobs: Mutex<Option<mpsc::UnboundedReceiver<Job>>>,
    /// The messages of the files in the queue, once for each file.
    held: watch::Sender<Vec<i64>>,
    /// The last file could not be read for a reason that is not the file's.
    failed: AtomicBool,
    /// The accounts whose older mail is being downloaded for its files.
    pub(super) fetching: Mutex<Vec<i64>>,
}

impl Reader {
    pub fn new(program: PathBuf, args: &'static [&'static str]) -> Self {
        Self::with_renewals(program, args, Renewals::default())
    }

    pub(crate) fn with_renewals(program: PathBuf, args: &'static [&'static str], renewals: Renewals) -> Self {
        let (queue, jobs) = mpsc::unbounded_channel();
        Reader {
            renewals,
            program,
            args,
            room: Arc::new(Semaphore::new(ROOM)),
            queue,
            jobs: Mutex::new(Some(jobs)),
            held: watch::Sender::new(Vec::new()),
            failed: AtomicBool::new(false),
            fetching: Default::default(),
        }
    }

    /// Puts the files of a message that are still to be read into the queue, as far as they fit.
    pub fn offer(&self, db: &Db, message_id: i64, raw: &[u8]) -> Result<()> {
        self.offer_for(db, message_id, raw, None)
    }

    pub(crate) fn offer_for(&self, db: &Db, message_id: i64, raw: &[u8], original: Option<&AccountOwner>) -> Result<()> {
        let (waiting, owner) = {
            let conn = db::lock(db);
            let waiting = db::waiting_files(&conn, message_id)?;
            if waiting.is_empty() { return Ok(()) }
            let Some(id) = db::message_account(&conn, message_id)? else { return Ok(()) };
            let owner = match original {
                Some(owner) => {
                    owner.check_account(id)?;
                    owner.clone()
                }
                None => AccountOwner::new(&self.renewals, id),
            };
            (waiting, owner)
        };
        let mut found = parse::attached_files(raw, |place, meta| waiting.iter().any(|file| file.matches(place, meta)));
        for file in waiting {
            let Some(at) = found.iter().position(|(place, _)| *place == file.position) else {
                // This is not the message whose files are listed here: there is nothing to read.
                store_text(db, &owner, &file, &FileText::empty(Status::Broken))?;
                continue;
            };
            let (_, bytes) = found.swap_remove(at);
            let Ok(room) = self.room.clone().try_acquire_many_owned(bytes.len().min(ROOM) as u32) else {
                continue;
            };
            self.held.send_modify(|held| held.push(message_id));
            let _ = self.queue.send(Job { owner: owner.clone(), file, bytes, _room: room });
        }
        Ok(())
    }

    /// Decode the MIME parts and consult the index away from the async executor.
    pub(super) async fn offer_download(self: &Arc<Self>, db: &Db, id: i64, raw: Vec<u8>, owner: Option<AccountOwner>) -> Result<()> {
        let reader = self.clone();
        crate::sync::in_turns(db, move |db| reader.offer_for(db, id, &raw, owner.as_ref())).await
    }

    /// Reads what is put into the queue, for as long as the app runs.
    pub async fn run(&self, db: Db) {
        let Some(mut jobs) = self.jobs.lock().unwrap().take() else {
            return;
        };
        while let Some(Job { owner, file, bytes, _room }) = jobs.recv().await {
            let read = self.in_child(file.name.clone(), file.mime_type.clone(), bytes).await;
            let (stored, message_id) = (db.clone(), file.message_id);
            let store = move || match read {
                Some(text) => store_text(&stored, &owner, &file, &text).is_err(),
                None => {
                    let conn = db::lock(&stored);
                    if !still_owned(&conn, &owner, message_id).unwrap_or(false) { return false }
                    let _ = db::forget_try(&conn, message_id);
                    true
                }
            };
            let failed = tokio::task::spawn_blocking(store).await.unwrap_or(true);
            self.failed.store(failed, Ordering::Relaxed);
            self.held.send_modify(|held| {
                if let Some(at) = held.iter().position(|id| *id == message_id) {
                    held.swap_remove(at);
                }
            });
        }
    }

    /// None when no child could be started.
    async fn in_child(&self, name: String, mime: String, bytes: Vec<u8>) -> Option<FileText> {
        let (program, args) = (self.program.clone(), self.args);
        let read = move || child::read_in_child(&program, args, &name, &mime, &bytes, &Limits::default());
        tokio::task::spawn_blocking(read).await.ok()?.ok()
    }

    /// A page of a PDF as a picture. It does not wait for the queue: the user is looking at it.
    pub async fn draw(&self, bytes: Arc<Vec<u8>>, page: u32, width: u32) -> Result<std::result::Result<Drawn, Status>> {
        let (program, args) = (self.program.clone(), self.args);
        let draw = move || child::draw_in_child(&program, args, &bytes, page, width, &Limits::default());
        Ok(tokio::task::spawn_blocking(draw).await??)
    }

    /// What a file says, for the viewer: the HTML of a web page, the text of any other file. Like
    /// `draw`, it does not wait for the queue.
    pub async fn show(&self, name: String, mime: String, bytes: impl Into<Arc<Vec<u8>>>) -> Result<FileText> {
        let bytes = bytes.into();
        let (program, args) = (self.program.clone(), self.args);
        let show = move || match is_web_page(&name, &mime) {
            true => child::clean_in_child(&program, args, &bytes, &Limits::default()),
            false => child::read_in_child(&program, args, &name, &mime, &bytes, &Limits::default()),
        };
        Ok(tokio::task::spawn_blocking(show).await??)
    }

    /// The messages whose files are in the queue or being read.
    pub fn held(&self) -> Vec<i64> {
        self.held.borrow().clone()
    }

    /// A report only needs the pages of the message it requested.
    pub(super) async fn wait_for_message(&self, id: i64) {
        let _ = self.held.subscribe().wait_for(|held| !held.contains(&id)).await;
    }

    /// Waits until the queue is empty.
    pub async fn quiet(&self) {
        let _ = self.held.subscribe().wait_for(Vec::is_empty).await;
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    /// Tries whether files can be read at all, after that failed.
    pub async fn starts(&self) -> bool {
        let starts = self.in_child("a.txt".into(), "text/plain".into(), b"a".to_vec()).await.is_some();
        self.failed.store(!starts, Ordering::Relaxed);
        starts
    }

    /// Reads the files of mail whose original is kept here, newest first.
    pub async fn read_kept(self: &Arc<Self>, db: &Db, account_id: i64) -> Result<()> {
        if self.failed() && !self.starts().await {
            return Ok(());
        }
        let mut next = Vec::new();
        loop {
            self.quiet().await;
            if self.failed() {
                return Ok(());
            }
            if next.is_empty() {
                let db = db.clone();
                next = tokio::task::spawn_blocking(move || db::kept_files_to_read(&db, account_id, &[], TOGETHER)).await??;
                next.reverse();
            }
            let Some(id) = next.pop() else {
                return Ok(());
            };
            let reader = self.clone();
            crate::sync::in_turns(db, move |db| {
                if let Some(raw) = db::pop3_original(db, id)? {
                    reader.offer(db, id, &raw)?;
                }
                Ok(())
            }).await?;
        }
    }

    /// Says what is known of the files stored by an earlier version.
    pub async fn classify(&self, db: &Db) -> Result<()> {
        loop {
            let writer = db.clone();
            let count = tokio::task::spawn_blocking(move || db::classify_files(&mut db::lock(&writer), CLASSIFIED)).await??;
            if count == 0 { break }
            tokio::time::sleep(PAUSE).await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::turns_of_another;

    const RAW: &[u8] = b"Content-Type: multipart/mixed; boundary=a\r\n\r\n--a\r\nContent-Type: text/plain\r\nContent-Disposition: attachment; filename=notes.txt\r\n\r\nfirst\r\n--a--\r\n";

    async fn replace_before_indexing(
        program: &str, args: &'static [&'static str],
    ) -> (crate::state::AppState, tokio::task::JoinHandle<()>) {
        let mut state = crate::state::AppState::new(crate::store::open_in_memory().unwrap());
        let reader = Arc::get_mut(&mut state.files).unwrap();
        reader.program = program.into();
        reader.args = args;
        let add = |address: &str| {
            let mut conn = state.conn();
            let id = db::insert_account(&conn, address, "", "imap", &Default::default()).unwrap();
            assert_eq!(id, 1);
            conn.execute("INSERT INTO messages (account_id, date) VALUES (1, 0)", []).unwrap();
            db::save_body(&mut conn, 1, &parse::parse_body(RAW)).unwrap();
            assert_eq!(db::waiting_files(&conn, 1).unwrap()[0].id, 1);
        };
        add("old@example.test");
        state.files.offer(&state.db, 1, RAW).unwrap();
        assert_eq!(state.files.held(), [1]);
        db::delete_account(&state.conn(), 1).unwrap();
        crate::sessions::retire_account(&state, &crate::calendar::Runtime::default(), 1).await;
        add("replacement@example.test");
        db::count_try(&state.conn(), 1).unwrap();

        let (reader, db) = (state.files.clone(), state.db.clone());
        let worker = tokio::spawn(async move { reader.run(db).await });
        state.files.quiet().await;
        (state, worker)
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn queued_attachment_text_cannot_reach_a_replacement_mailbox() {
        let (state, worker) = replace_before_indexing("/bin/echo", &[r#"{"status":"read","parts":[{"page":null,"text":"notes"}]}"#]).await;
        let rows = || state.conn().query_row("SELECT count(*) FROM file_text", [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(rows(), 0, "queued text was stored in the replacement account");
        assert_eq!(db::waiting_files(&state.conn(), 1).unwrap().len(), 1);
        state.files.offer(&state.db, 1, RAW).unwrap();
        state.files.quiet().await;
        worker.abort();
        assert_eq!(rows(), 1, "the replacement account can index its own file");
    }

    #[tokio::test]
    async fn queued_attachment_failure_cannot_change_replacement_retries() {
        let (state, worker) = replace_before_indexing("/no/such/reader", &[]).await;
        worker.abort();
        let tries: i64 = state.conn().query_row("SELECT text_tries FROM attachments WHERE id=1", [], |r| r.get(0)).unwrap();
        assert_eq!(tries, 1);
    }

    #[test]
    fn looking_at_the_files_of_an_older_version_leaves_the_database_to_others_in_between() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch("INSERT INTO accounts (id, address, kind) VALUES (1, 'a@example.com', 'imap');
            INSERT INTO messages (id, account_id, date) VALUES (1, 1, 1);
            WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
            INSERT INTO attachments (message_id, name, mime_type, size) SELECT 1, i || '.txt', 'text/plain', 5 FROM n;").unwrap();
        let db: Db = Arc::new(Mutex::new(conn));
        let reader = Reader::new("none".into(), &[]);
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let (done, others) = turns_of_another(&db, || runtime.block_on(reader.classify(&db)));
        done.unwrap();
        assert!(others >= 20, "{others}");
        let left: i64 = db::lock(&db).query_row("SELECT count(*) FROM attachments WHERE text_status IS NULL", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
    }

    #[tokio::test]
    async fn responsiveness_report_does_not_wait_for_unrelated_files() {
        let state = crate::state::AppState::new(crate::store::open_in_memory().unwrap());
        state.files.held.send_replace(vec![7, 7, 8]);
        let mut report = std::pin::pin!(crate::extract::backfill::for_report(&state, 7));
        assert!(futures::poll!(&mut report).is_pending());
        state.files.held.send_replace(vec![7, 8]);
        assert!(futures::poll!(&mut report).is_pending());
        state.files.held.send_replace(vec![8]);
        assert!(matches!(futures::poll!(&mut report), std::task::Poll::Ready(Ok(true))));
    }
}
