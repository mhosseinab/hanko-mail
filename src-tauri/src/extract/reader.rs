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

/// What the files in the queue may take together.
const ROOM: usize = 64 * 1024 * 1024;
/// Files from before their text was read that are looked at in one go.
const CLASSIFIED: u32 = 25;
/// How long others have the database after that.
const PAUSE: Duration = Duration::from_millis(5);

/// How many messages are looked up together.
pub(super) const TOGETHER: usize = 100;

struct Job {
    file: AttachedFile,
    bytes: Vec<u8>,
    _room: OwnedSemaphorePermit,
}

pub struct Reader {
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
        let (queue, jobs) = mpsc::unbounded_channel();
        Reader {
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
        let waiting = db::waiting_files(&db::lock(db), message_id)?;
        if waiting.is_empty() {
            return Ok(());
        }
        let mut found = parse::attached_files(raw, |place, meta| waiting.iter().any(|file| file.matches(place, meta)));
        for file in waiting {
            let Some(at) = found.iter().position(|(place, _)| *place == file.position) else {
                // This is not the message whose files are listed here: there is nothing to read.
                db::save_file_text(db, &file, &FileText::empty(Status::Broken))?;
                continue;
            };
            let (_, bytes) = found.swap_remove(at);
            let Ok(room) = self.room.clone().try_acquire_many_owned(bytes.len().min(ROOM) as u32) else {
                continue;
            };
            self.held.send_modify(|held| held.push(message_id));
            let _ = self.queue.send(Job { file, bytes, _room: room });
        }
        Ok(())
    }

    /// Reads what is put into the queue, for as long as the app runs.
    pub async fn run(&self, db: Db) {
        let Some(mut jobs) = self.jobs.lock().unwrap().take() else {
            return;
        };
        while let Some(Job { file, bytes, _room }) = jobs.recv().await {
            let read = self.in_child(file.name.clone(), file.mime_type.clone(), bytes).await;
            let (stored, message_id) = (db.clone(), file.message_id);
            let store = move || match read {
                Some(text) => db::save_file_text(&stored, &file, &text).is_err(),
                None => {
                    let _ = db::forget_try(&db::lock(&stored), message_id);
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
    pub async fn show(&self, name: String, mime: String, bytes: Vec<u8>) -> Result<FileText> {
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
    pub async fn read_kept(&self, db: &Db, account_id: i64) -> Result<()> {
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
            let Some(raw) = db::pop3_original(db, id)? else {
                continue;
            };
            self.offer(db, id, &raw)?;
        }
    }

    /// Says what is known of the files stored by an earlier version.
    pub async fn classify(&self, db: &Db) -> Result<()> {
        while db::classify_files(&mut db::lock(db), CLASSIFIED)? > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::turns_of_another;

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
}
