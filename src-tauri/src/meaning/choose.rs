//! What the user decides: which model, on or off, and what is deleted. Every change wakes the worker,
//! which drops what it is doing and looks again.

use std::time::Duration;

use rusqlite::Connection;
use serde::Deserialize;

use super::index::sweep;
use super::server::{address, test, Server};
use super::status::{status, Status, Tested};
use super::{may_run, MISSING, SERVER, SWITCHED_OFF};
use crate::db::{self, MeaningIndex, Turns};
use crate::error::Result;
use crate::settings;
use crate::state::AppState;

const CHOOSE_FIRST: &str = "Choose a model first.";
/// How long a change waits for the vectors of deleted indexes to go. The rest goes without it.
const SWEEPING: Duration = Duration::from_millis(500);

/// The model to use from now on.
#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "MeaningChoice"))]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Choice {
    Local {
        #[cfg_attr(test, ts(type = "\"basic\" | \"standard\" | \"advanced\""))]
        id: String,
    },
    Server {
        address: String,
        model: String,
        /// Null to go on with the saved one.
        key: Option<String>,
        /// The user agreed to send all mail to this address.
        agreed: bool,
    },
}

/// Use this model. The one in use until now answers until the new one is through with all mail.
pub(crate) async fn choose(state: &AppState, choice: Choice) -> Result<Status> {
    if !state.read(may_run).await? {
        return Err(SWITCHED_OFF.into());
    }
    let mut new_key = None;
    let wanted = match choice {
        Choice::Local { id } => {
            let model = state.meaning.models.iter().find(|model| model.id == id).ok_or("This model is not on offer.")?;
            MeaningIndex { model: id, revision: model.revision.into(), ..Default::default() }
        }
        Choice::Server { address: entered, model, key, agreed } => {
            let server = server(&entered, &model)?;
            if !agreed {
                return Err("This server may be used only after you agreed to it.".into());
            }
            new_key = key.map(|key| (server.address.clone(), key));
            MeaningIndex { model: SERVER.into(), agreed: server.address.clone(), address: server.address, server_model: server.model, ..Default::default() }
        }
    };
    if let Some((address, key)) = new_key {
        state.meaning.keep_key(&address, &key).await?;
    }
    change(state, move |conn| replace(conn, wanted)).await
}

fn replace(conn: &Connection, mut wanted: MeaningIndex) -> Result<()> {
    let same = |index: &MeaningIndex| {
        (&index.model, &index.revision, &index.address, &index.server_model) == (&wanted.model, &wanted.revision, &wanted.address, &wanted.server_model)
    };
    let indexes = db::meaning_indexes(conn)?;
    let kept = indexes.iter().rfind(|index| same(index)).map(|index| index.id);
    for (at, index) in indexes.iter().enumerate() {
        // The one in use stays until the new one is ready, if it ever was itself.
        let in_use = at == 0 && index.complete;
        if kept != Some(index.id) && !in_use {
            db::delete_meaning_index(conn, index.id)?;
        }
    }
    if kept.is_some() && kept == indexes.first().map(|index| index.id) {
        delete_next(conn)?;
    }
    // The dialog speaks of attached files only when the AI may read them.
    let files = wanted.model == SERVER && settings::ai_files_on(conn)?;
    match kept {
        Some(id) => {
            db::set_meaning_download(conn, id, true)?;
            db::set_meaning_files_agreed(conn, id, files)?;
        }
        None => {
            (wanted.may_download, wanted.files_agreed) = (true, files);
            db::add_meaning_index(conn, &wanted)?;
        }
    }
    db::set_meaning_on(conn, true)
}

/// Switch it on again, with the model and the vectors that are here.
pub(crate) async fn on(state: &AppState) -> Result<Status> {
    let meaning = state.meaning.clone();
    change(state, move |conn| {
        if !may_run(conn)? {
            return Err(SWITCHED_OFF.into());
        }
        let indexes = db::meaning_indexes(conn)?;
        let index = indexes.last().ok_or(CHOOSE_FIRST)?;
        if index.model != SERVER && !index.may_download && !meaning.is_here(index) {
            return Err(MISSING.into());
        }
        db::set_meaning_on(conn, true)
    })
    .await
}

/// Switch it off. The model and its vectors stay here; a change of model is given up.
pub(crate) async fn off(state: &AppState) -> Result<Status> {
    change(state, |conn| {
        delete_next(conn)?;
        for index in db::meaning_indexes(conn)? {
            db::set_meaning_download(conn, index.id, false)?;
        }
        db::set_meaning_on(conn, false)
    })
    .await
}

/// Delete the vectors. While it is on they are made again, with the model that is here.
pub(crate) async fn reset(state: &AppState) -> Result<Status> {
    change(state, |conn| {
        let indexes = db::meaning_indexes(conn)?;
        let used = indexes.first().ok_or(CHOOSE_FIRST)?;
        for index in &indexes {
            db::delete_meaning_index(conn, index.id)?;
        }
        db::add_meaning_index(conn, &MeaningIndex { length: None, complete: false, ..used.clone() })?;
        Ok(())
    })
    .await
}

/// Delete the vectors, the models and the keys of servers.
pub(crate) async fn remove(state: &AppState) -> Result<Status> {
    change(state, |conn| {
        if db::meaning_on(conn)? {
            return Err("Switch search by meaning off first.".into());
        }
        for index in db::meaning_indexes(conn)? {
            db::delete_meaning_index(conn, index.id)?;
        }
        Ok(())
    })
    .await
}

/// Give up a change of model at any stage and keep the old one, or stop the first download.
pub(crate) async fn cancel_change(state: &AppState) -> Result<Status> {
    let meaning = state.meaning.clone();
    change(state, move |conn| {
        let indexes = db::meaning_indexes(conn)?;
        if indexes.len() > 1 {
            return delete_next(conn);
        }
        let Some(index) = indexes.first().filter(|index| index.model != SERVER && !meaning.is_here(index)) else {
            return Ok(());
        };
        if index.complete {
            // Its vectors are good; only its model is not downloaded again.
            return db::set_meaning_download(conn, index.id, false);
        }
        db::delete_meaning_index(conn, index.id)?;
        db::set_meaning_on(conn, false)
    })
    .await
}

/// The user agreed that the server in use is also sent the text of attached files.
pub(crate) async fn files_agreed(state: &AppState) -> Result<Status> {
    change(state, |conn| {
        let indexes = db::meaning_indexes(conn)?;
        let used = indexes.first().filter(|index| index.model == SERVER);
        db::set_meaning_files_agreed(conn, used.ok_or("No server is used for search by meaning.")?.id, true)
    })
    .await
}

/// Ask a server for the vector of a made-up sentence. Nothing of the user's mail is sent, so this
/// comes before they agree.
pub(crate) async fn test_server(state: &AppState, entered: &str, model: &str, key: Option<String>) -> Result<Tested> {
    let server = server(entered, model)?;
    let key = match key {
        Some(key) => key,
        None if state.read(in_use).await?.contains(&server.address) => state.meaning.key(&server.address).await?,
        None => String::new(),
    };
    Ok(Tested { dimensions: test(&server, &key).await? })
}

fn server(entered: &str, model: &str) -> Result<Server> {
    let model = model.trim().to_string();
    if model.is_empty() {
        return Err("Enter the model's name.".into());
    }
    Ok(Server { address: address(entered)?, model })
}

fn delete_next(conn: &Connection) -> Result<()> {
    for index in db::meaning_indexes(conn)?.iter().skip(1) {
        db::delete_meaning_index(conn, index.id)?;
    }
    Ok(())
}

/// The addresses of servers that were chosen.
fn in_use(conn: &Connection) -> Result<Vec<String>> {
    Ok(db::meaning_indexes(conn)?.into_iter().filter(|index| index.model == SERVER).map(|index| index.address).collect())
}

/// Make one change as a whole, and delete the files and keys that nothing uses after it.
async fn change(state: &AppState, make: impl FnOnce(&Connection) -> Result<()> + Send + 'static) -> Result<Status> {
    let meaning = state.meaning.clone();
    let changing = meaning.changing.lock().await;
    let tidied = meaning.clone();
    let unused = state.write_in_turns(move |db| {
        let (before, now, indexes) = Turns::from(db).turn(|conn| {
            let before = in_use(conn)?;
            let tx = conn.unchecked_transaction()?;
            make(&tx)?;
            tx.commit()?;
            Ok((before, in_use(conn)?, db::meaning_indexes(conn)?))
        })?;
        tidied.tidy(&indexes);
        Ok(before.into_iter().filter(|address| !now.contains(address)).collect::<Vec<_>>())
    });
    let unused = unused.await?;
    *meaning.now() = Default::default();
    meaning.wake();
    for address in unused {
        meaning.keep_key(&address, "").await?;
    }
    drop(changing);
    if let Ok(swept) = tokio::time::timeout(SWEEPING, sweep(state)).await {
        swept?;
    }
    status(state).await
}
