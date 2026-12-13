//! Search by meaning: every message is kept as a few vectors, and a question finds those that point
//! its way. A model on this computer makes them, or a server of the user's choice.

// Nothing asks by meaning since the model searches the mail itself.
#[allow(dead_code)]
mod ask;
#[cfg(test)]
mod busy;
mod choose;
mod cut;
mod download;
mod engine;
mod index;
mod models;
mod server;
mod status;
mod text;
#[cfg(test)]
pub(crate) mod trial;
#[cfg(test)]
mod trials;
mod vector;

#[cfg(test)]
pub(crate) use ask::{look_up, near};
pub use choose::Choice;
pub(crate) use choose::{cancel_change, choose, files_agreed, off, on, remove, reset, test_server};
pub(crate) use index::work;
pub use status::{Estimate, ModelOnOffer, SavedServer, Status, Tested};
pub(crate) use status::{estimate, models, saved_server, status};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use tokio::sync::watch;

use crate::ai::{keep_secret, secret, Config};
use crate::db::{self, MeaningIndex};
use crate::error::{Error, Result};
use crate::settings;
use crate::state::AppState;
use engine::Embedder;
use models::{Model, MODELS};

/// What an index of a server has in place of a model's id.
const SERVER: &str = "server";
/// Why nothing runs while the AI features or the questions about the mail are off.
const SWITCHED_OFF: &str = "Switch on the AI features and the questions about your mail first.";
const MISSING: &str = "The model is not on this computer.";
/// How many processor cores a model may use.
const THREADS: usize = 2;
/// How long a loaded model is kept when nothing uses it.
const KEPT: Duration = Duration::from_secs(300);

/// What search by meaning holds beside the database.
pub(crate) struct Meaning {
    /// The folder of the models, known once the app has opened its data folder.
    root: OnceLock<PathBuf>,
    /// Tests keep the keys of servers here alone, never in the keyring of whoever runs them.
    keyring: OnceLock<()>,
    models: Vec<Model>,
    /// What models are downloaded with.
    client: OnceLock<reqwest::Client>,
    /// Counts the user's changes, so that the worker drops what it is doing and looks again.
    changed: watch::Sender<u64>,
    /// The user's changes are made one after another.
    changing: tokio::sync::Mutex<()>,
    now: Mutex<Now>,
    loaded: tokio::sync::Mutex<HashMap<&'static str, (Arc<Embedder>, Instant)>>,
    /// The keys of servers by address, as read from the keyring.
    keys: Mutex<HashMap<String, String>>,
    /// The first pause before a busy server is asked again.
    pause: Duration,
}

/// What the worker is at.
#[derive(Default, Clone)]
struct Now {
    trouble: Option<Trouble>,
    /// Bytes that are here, and all there will be.
    downloading: Option<(u64, u64)>,
}

/// Why indexing stands still.
#[derive(Clone, Debug, PartialEq)]
struct Trouble {
    why: String,
    /// When it goes on by itself. None when the user has to do something.
    until: Option<Instant>,
}

impl Default for Meaning {
    fn default() -> Self {
        Self {
            root: OnceLock::new(),
            keyring: OnceLock::new(),
            models: MODELS.to_vec(),
            client: OnceLock::new(),
            changed: watch::Sender::new(0),
            changing: Default::default(),
            now: Default::default(),
            loaded: Default::default(),
            keys: Default::default(),
            pause: Duration::from_secs(2),
        }
    }
}

impl Meaning {
    /// Called once, when the app's data folder is known.
    pub(crate) fn open(&self, data: &Path) {
        let _ = self.root.set(data.join("models"));
        let _ = self.keyring.set(());
    }

    fn root(&self) -> Result<&Path> {
        Ok(self.root.get().ok_or("The app's data folder is not open yet.")?)
    }

    /// The model that made an index. None for a server, and for a model that is no longer offered.
    fn model(&self, index: &MeaningIndex) -> Option<&Model> {
        self.models.iter().find(|model| model.id == index.model && model.revision == index.revision)
    }

    /// Whether the model of an index is on this computer.
    fn is_here(&self, index: &MeaningIndex) -> bool {
        let found = self.model(index).zip(self.root.get());
        found.is_some_and(|(model, root)| download::downloaded(model, root))
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn wake(&self) {
        self.changed.send_modify(|count| *count += 1);
    }

    /// The key saved for a server, or an empty one.
    async fn key(&self, address: &str) -> Result<String> {
        if let Some(key) = self.keys().get(address) {
            return Ok(key.clone());
        }
        let saved = match self.keyring.get() {
            Some(()) => secret(entry(address)).await?.unwrap_or_default(),
            None => String::new(),
        };
        self.keys().insert(address.into(), saved.clone());
        Ok(saved)
    }

    /// Save the key of a server; an empty one removes it.
    async fn keep_key(&self, address: &str, key: &str) -> Result<()> {
        let key = key.trim().to_string();
        if self.keyring.get().is_some() {
            keep_secret(entry(address), key.clone()).await?;
        }
        self.keys().insert(address.into(), key);
        Ok(())
    }

    fn keys(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.keys.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Delete the files of the models that no index uses, also those of a download that was given up.
    fn tidy(&self, indexes: &[MeaningIndex]) {
        let Some(root) = self.root.get() else { return };
        let used: Vec<PathBuf> = indexes.iter().filter_map(|index| self.model(index)).map(|model| model.folder(root)).collect();
        // What cannot be deleted now, since something still has it open, is tried again later.
        for folder in std::fs::read_dir(root).into_iter().flatten().flatten() {
            if !used.contains(&folder.path()) {
                let _ = std::fs::remove_dir_all(folder.path());
            }
        }
        if used.is_empty() {
            let _ = std::fs::remove_dir(root);
        }
    }

    /// What the files of the models take, also those of a download that is not through.
    fn folder_size(&self) -> u64 {
        let within = |folder: PathBuf| std::fs::read_dir(folder).into_iter().flatten().flatten();
        let Some(root) = self.root.get() else { return 0 };
        within(root.clone()).flat_map(|model| within(model.path())).filter_map(|file| file.metadata().ok()).map(|file| file.len()).sum()
    }

    /// Let go of the models that nothing has used for a while.
    async fn unload(&self) {
        self.loaded.lock().await.retain(|_, (_, used)| used.elapsed() < KEPT);
    }
}

/// The name a server's key has in the keyring.
fn entry(address: &str) -> String {
    format!("embedding-key {address}")
}

/// Whether anything may be downloaded, indexed or sent: the AI features and the questions about the
/// mail are on.
fn may_run(conn: &Connection) -> Result<bool> {
    Ok(Config::load(conn)?.on && settings::ai_ask_on(conn)?)
}

/// The model of an index, loaded. Its files are checked each time before they are opened: one that
/// is no longer what was downloaded is deleted, and only the user starts another download.
async fn load(state: &AppState, index: &MeaningIndex) -> Result<Arc<Embedder>> {
    let meaning = &state.meaning;
    let model = *meaning.model(index).ok_or(MISSING)?;
    let root = meaning.root()?.to_path_buf();
    let mut loaded = meaning.loaded.lock().await;
    if let Some((embedder, used)) = loaded.get_mut(model.id) {
        *used = Instant::now();
        return Ok(embedder.clone());
    }
    if !download::downloaded(&model, &root) {
        return Err(MISSING.into());
    }
    let embedder = tokio::task::spawn_blocking(move || {
        if download::delete_damaged(&model, &root)? {
            return Err(download::DAMAGED.into());
        }
        Embedder::load(&model, &root, THREADS).map_err(|_| "The model could not be opened.".into())
    })
    .await?;
    if embedder.as_ref().is_err_and(|error: &Error| error.0 == download::DAMAGED) {
        let id = index.id;
        state.write(move |conn| db::set_meaning_download(conn, id, false)).await?;
        meaning.now().trouble = Some(Trouble { why: download::DAMAGED.into(), until: None });
    }
    let embedder = Arc::new(embedder?);
    loaded.insert(model.id, (embedder.clone(), Instant::now()));
    Ok(embedder)
}
