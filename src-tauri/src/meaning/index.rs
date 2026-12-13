//! Makes the vectors in the background: the newest mail first, a few passages at a time, and goes on
//! where it was after a restart. It works on the model that was chosen last; the one before stays in
//! use until the new one is through with all mail.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use rusqlite::Connection;

use super::download::{app_client, downloaded, fetch, DAMAGED, NOT_SAVED};
use super::server::{allow_passages, files_allowed, texts_at_once, Failed};
use super::status::{status, Status};
use super::text::{pieces, For, Piece};
use super::{load, may_run, Trouble, MISSING, SERVER};
use crate::db::{self, Db, MeaningIndex, MeaningVector, Turns};
use crate::error::Result;
use crate::settings;
use crate::state::AppState;

/// How often the mail is looked at when nothing else wakes the worker.
const LOOK_AGAIN: Duration = Duration::from_secs(60);
/// How long a server or a download that failed is left alone.
const LATER: Duration = Duration::from_secs(300);
/// How often the interface is told how far it is.
const TELL_EVERY: Duration = Duration::from_secs(1);
/// With much mail the counting itself takes a while. It waits this many times as long in between.
const REST: u32 = 10;
/// How many passages a model on this computer is given at once: a second of work, about.
const LOCAL: usize = 8;
/// How many messages are looked at for one batch.
const MESSAGES: usize = 32;
/// How many waiting messages are looked up at once.
const QUEUE: usize = 1_000;

/// Passages to embed, and the messages that were looked at for them.
struct Batch {
    pieces: Vec<Piece>,
    messages: Vec<i64>,
    files: bool,
}

/// What the worker keeps between two turns.
#[derive(Default)]
struct Worker {
    /// Messages that wait, and the index and the files setting they were looked up for.
    queue: VecDeque<i64>,
    queued_for: (i64, bool),
}

/// Index for as long as the app runs. `tell` is told how far it is.
pub(crate) async fn work(state: &AppState, tell: impl Fn(Status) + Send + Sync) {
    let teller = Teller { tell, last: Default::default() };
    let mut changed = state.meaning.changed.subscribe();
    let mut worker = Worker::default();
    // The rules that held a message back may have changed since the app was last open.
    let _ = state.write_in_turns(|db| db::recheck_held_meaning(db)).await;
    // The app may have been closed while the vectors of a deleted index went.
    let _ = sweep(state).await;
    loop {
        let worked = tokio::select! {
            biased;
            _ = changed.changed() => {
                // What went wrong before the change may be right after it.
                *state.meaning.now() = Default::default();
                worker = Worker::default();
                continue;
            }
            worked = worker.turn(state, &teller) => worked,
        };
        let idle = match worked {
            Ok(worked) => !worked,
            Err(error) => {
                state.meaning.now().trouble = Some(Trouble { why: error.0, until: None });
                true
            }
        };
        if !idle {
            teller.now_and_then(state).await;
            continue;
        }
        teller.at_once(state).await;
        state.meaning.unload().await;
        let until = state.meaning.now().trouble.as_ref().and_then(|trouble| trouble.until);
        let pause = until.map_or(LOOK_AGAIN, |until| until.saturating_duration_since(Instant::now()).min(LOOK_AGAIN));
        if tokio::time::timeout(pause, changed.changed()).await.is_ok() {
            *state.meaning.now() = Default::default();
        }
        worker = Worker::default();
    }
}

struct Teller<T> {
    tell: T,
    /// When the next telling is due, and what was told last.
    last: tokio::sync::Mutex<Option<(Instant, Status)>>,
}

impl<T: Fn(Status)> Teller<T> {
    async fn now_and_then(&self, state: &AppState) {
        if self.last.lock().await.as_ref().is_none_or(|(due, _)| *due <= Instant::now()) {
            self.at_once(state).await;
        }
    }

    /// Nothing is said twice.
    async fn at_once(&self, state: &AppState) {
        let mut last = self.last.lock().await;
        let started = Instant::now();
        let Ok(now) = status(state).await else { return };
        let due = Instant::now() + TELL_EVERY.max(started.elapsed() * REST);
        if last.as_ref().is_none_or(|(_, told)| *told != now) {
            (self.tell)(now.clone());
        }
        *last = Some((due, now));
    }
}

impl Worker {
    /// One step: a download, or one batch. False when there is nothing to do for now.
    async fn turn<T: Fn(Status)>(&mut self, state: &AppState, teller: &Teller<T>) -> Result<bool> {
        let Some((index, files)) = due(state).await? else {
            return Ok(false);
        };
        if index.model != SERVER && !state.meaning.is_here(&index) {
            return download(state, &index, teller).await;
        }
        let most = if index.model == SERVER { texts_at_once(&index.address) } else { LOCAL };
        let Some(batch) = self.batch(state, &index, files, most).await? else {
            let finished = finish(state, &index).await?;
            sweep(state).await?;
            return Ok(finished);
        };
        let made = if batch.pieces.is_empty() { Ok(Vec::new()) } else { embed(state, &index, &batch).await };
        let vectors = match made {
            Ok(vectors) => vectors,
            Err(failed) => {
                let trouble = match failed {
                    Failed::Later(why) => Trouble { why: format!("{why} Indexing goes on later."), until: Some(Instant::now() + LATER) },
                    Failed::For(why) => Trouble { why, until: None },
                };
                state.meaning.now().trouble = Some(trouble);
                return Ok(false);
            }
        };
        let embedded = !vectors.is_empty();
        store(state, index, batch, vectors).await?;
        if embedded {
            state.meaning.now().trouble = None;
        }
        Ok(true)
    }

    /// The next passages without a vector. None when no message waits.
    async fn batch(&mut self, state: &AppState, index: &MeaningIndex, files: bool, most: usize) -> Result<Option<Batch>> {
        if self.queued_for != (index.id, files) {
            self.queue.clear();
            self.queued_for = (index.id, files);
        }
        let (mut queue, index) = (std::mem::take(&mut self.queue), index.clone());
        let gathered = state.read_in_turns(move |db| Ok((gather(db.into(), &mut queue, &index, files, most)?, queue)));
        let batch;
        (batch, self.queue) = gathered.await?;
        Ok(batch)
    }
}

/// Read one message after the other until there are enough passages. Nothing is written here: what
/// is found out about a message is kept by `store`.
fn gather(db: Turns, queue: &mut VecDeque<i64>, index: &MeaningIndex, files: bool, most: usize) -> Result<Option<Batch>> {
    if queue.is_empty() {
        *queue = db::meaning_waiting(db, index.id, files, QUEUE)?.into();
    }
    if queue.is_empty() {
        return Ok(None);
    }
    let mut batch = Batch { pieces: Vec::new(), messages: Vec::new(), files };
    for _ in 0..MESSAGES {
        let Some(&message) = queue.front().filter(|_| batch.pieces.len() < most) else { break };
        let new = db.turn(|conn| {
            if !db::meaning_waits(conn, index.id, files, message)? {
                return Ok(None);
            }
            let mut new = passages(conn, index, message, files)?.unwrap_or_default();
            let stored = db::meaning_stored(conn, index.id, message)?;
            new.retain(|piece| !stored.contains(&(piece.file, piece.start as i64)));
            Ok(Some(new))
        })?;
        if let Some(new) = new {
            let room = most - batch.pieces.len();
            let rest = new.len() > room;
            batch.pieces.extend(new.into_iter().take(room));
            batch.messages.push(message);
            if rest {
                // It stays the first that waits.
                break;
            }
        }
        queue.pop_front();
    }
    Ok(Some(batch))
}

/// The passages of a message that may go into an index, None when the rules hold the message back.
fn passages(conn: &Connection, index: &MeaningIndex, message: i64, files: bool) -> Result<Option<Vec<Piece>>> {
    if index.model != SERVER {
        return pieces(conn, message, files, For::ThisComputer);
    }
    pieces(conn, message, files, For::Server(&settings::ai_never_send(conn)?))
}

/// The index to work on and whether files go into it, or None while there is nothing to do.
async fn due(state: &AppState) -> Result<Option<(MeaningIndex, bool)>> {
    // No model is chosen between reading the indexes and deleting the files that none of them uses.
    let _changing = state.meaning.changing.lock().await;
    let (indexes, next) = state.read(|conn| {
        let indexes = db::meaning_indexes(conn)?;
        let runs = db::meaning_on(conn)? && may_run(conn)?;
        let next = match indexes.last() {
            Some(index) if runs => Some((index.clone(), files_allowed(conn, index)?)),
            _ => None,
        };
        Ok((indexes, next))
    }).await?;
    state.meaning.tidy(&indexes);
    let stands_still = match &state.meaning.now().trouble {
        Some(trouble) => trouble.until.is_none_or(|until| until > Instant::now()),
        None => false,
    };
    Ok(next.filter(|_| !stands_still))
}

/// Download the model of an index, when the user has agreed to that.
async fn download<T: Fn(Status)>(state: &AppState, index: &MeaningIndex, teller: &Teller<T>) -> Result<bool> {
    let meaning = &state.meaning;
    let stop = |why: &str, until| {
        meaning.now().trouble = Some(Trouble { why: why.into(), until });
        Ok(false)
    };
    let Some(model) = meaning.model(index).filter(|_| index.may_download) else {
        return stop(MISSING, None);
    };
    if meaning.client.get().is_none() {
        let _ = meaning.client.set(app_client()?);
    }
    let client = meaning.client.get().ok_or("The download could not be started.")?;
    meaning.now().downloading = Some((0, model.size()));
    let progress = |here, all| meaning.now().downloading = Some((here, all));
    // Beside the download, which does not wait while the mail is counted.
    let telling = async {
        loop {
            teller.now_and_then(state).await;
            tokio::time::sleep(TELL_EVERY).await;
        }
    };
    let done = tokio::select! {
        done = fetch(client, model, meaning.root()?, progress) => done,
        () = telling => return Ok(false),
    };
    meaning.now().downloading = None;
    match done {
        Ok(()) => {
            meaning.now().trouble = None;
            Ok(downloaded(model, meaning.root()?))
        }
        Err(error) if error.0 == DAMAGED => {
            let id = index.id;
            state.write(move |conn| db::set_meaning_download(conn, id, false)).await?;
            stop(DAMAGED, None)
        }
        Err(error) if error.0 == NOT_SAVED => stop(NOT_SAVED, None),
        Err(_) => stop("The download was interrupted. It goes on later.", Some(Instant::now() + LATER)),
    }
}

/// The vectors of a batch, from the model or the server of the index.
async fn embed(state: &AppState, index: &MeaningIndex, batch: &Batch) -> std::result::Result<Vec<Vec<i8>>, Failed> {
    if index.model == SERVER {
        let (index, pieces) = (index.clone(), batch.pieces.clone());
        let hidden = state.read_in_turns(move |db| Ok(Turns::from(db).turn(|conn| allow_passages(conn, &index, &pieces))?.hide()));
        return hidden.await?.send(state).await;
    }
    let embedder = load(state, index).await?;
    let texts: Vec<String> = batch.pieces.iter().map(|piece| piece.text.clone()).collect();
    let made = tokio::task::spawn_blocking(move || {
        embedder.embed_passages(&texts.iter().map(String::as_str).collect::<Vec<_>>())
    });
    made.await.map_err(crate::error::Error::from)?.map_err(|_| Failed::For("The model could not read a message.".into()))
}

/// Keep the vectors of the passages that are still there as they were read, and tick off the
/// messages that have them all, and those that are held back. One message at a time.
async fn store(state: &AppState, index: MeaningIndex, batch: Batch, vectors: Vec<Vec<i8>>) -> Result<()> {
    let store = move |db: &Db| {
        let mut made: HashMap<&Piece, Vec<i8>> = batch.pieces.iter().zip(vectors).collect();
        for &message in &batch.messages {
            Turns::from(db).turn(|conn| store_message(conn, &index, message, batch.files, &mut made))?;
        }
        Ok(())
    };
    state.write_in_turns(store).await
}

fn store_message(conn: &Connection, index: &MeaningIndex, message: i64, files: bool, made: &mut HashMap<&Piece, Vec<i8>>) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    // The index may be gone by now, and the message or the rules may be others.
    if !db::meaning_indexes(&tx)?.iter().any(|one| one.id == index.id) || !db::meaning_waits(&tx, index.id, files, message)? {
        return Ok(());
    }
    let Some(pieces) = passages(&tx, index, message, files)? else {
        db::meaning_done(&tx, index.id, message, files, true)?;
        return Ok(tx.commit()?);
    };
    let stored = db::meaning_stored(&tx, index.id, message)?;
    let mut all = true;
    for piece in pieces {
        if stored.contains(&(piece.file, piece.start as i64)) {
            continue;
        }
        let Some(vector) = made.remove(&piece) else {
            all = false;
            continue;
        };
        let vector = MeaningVector { message, file: piece.file, start: piece.start as i64, end: piece.end as i64, vector };
        db::add_meaning_vector(&tx, index.id, &vector)?;
    }
    if all {
        db::meaning_done(&tx, index.id, message, files, false)?;
    }
    Ok(tx.commit()?)
}

/// Every message is in the index: from now on it is the one in use, and the one before is deleted.
async fn finish(state: &AppState, index: &MeaningIndex) -> Result<bool> {
    if index.complete {
        return Ok(false);
    }
    let id = index.id;
    state.write(move |conn| {
        let tx = conn.transaction()?;
        db::complete_meaning_index(&tx, id)?;
        for old in db::meaning_indexes(&tx)?.iter().filter(|old| old.id != id) {
            db::delete_meaning_index(&tx, old.id)?;
        }
        Ok(tx.commit()?)
    }).await?;
    Ok(true)
}

/// Delete the vectors of deleted indexes, a part at a time, so that the database is not held for long.
pub(super) async fn sweep(state: &AppState) -> Result<()> {
    state.write_in_turns(|db| {
        while Turns::from(db).turn(db::sweep_meaning)? {}
        Ok(())
    }).await
}

#[cfg(test)]
fn silent() -> Teller<impl Fn(Status)> {
    Teller { tell: |_| (), last: Default::default() }
}

/// Let the worker go on until it stands still.
#[cfg(test)]
pub(super) async fn run_out(state: &AppState) {
    let mut worker = Worker::default();
    while worker.turn(state, &silent()).await.unwrap() {}
}

/// One step of a worker that has just started.
#[cfg(test)]
pub(super) async fn one_step(state: &AppState) -> bool {
    Worker::default().turn(state, &silent()).await.unwrap()
}

/// Whether the worker's first step is an error.
#[cfg(test)]
pub(super) async fn one_turn_fails(state: &AppState) -> bool {
    matches!(Worker::default().turn(state, &silent()).await, Ok(false) | Err(_))
}
