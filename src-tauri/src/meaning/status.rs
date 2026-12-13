//! What the settings page shows: how far it is, the models on offer, and what a server would be sent.

use serde::Serialize;

use super::engine::slow_processor;
use super::server::{files_allowed, host};
use super::text::{pieces, tokens, For};
use super::{may_run, Meaning, MISSING, SERVER, SWITCHED_OFF};
use crate::db::{self, MeaningIndex, Turns};
use crate::error::Result;
use crate::settings;
use crate::state::AppState;

/// How many messages are counted before the database is let go of.
const PAGE: usize = 25;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "MeaningStatus"))]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[cfg_attr(test, ts(type = "\"off\" | \"downloading\" | \"indexing\" | \"paused\" | \"ready\" | \"failed\""))]
    pub state: &'static str,
    /// The model in use: its id in the list, or "server".
    pub model: Option<String>,
    pub model_here: bool,
    pub download_bytes: u64,
    pub downloaded: u64,
    /// Messages, as `total`: of the model being built, while there is one.
    pub indexed: i64,
    pub total: i64,
    pub disk_bytes: u64,
    /// Why it is paused or failed, as a sentence to show.
    pub error: Option<String>,
    /// The model being built while `model` is still in use.
    pub next: Option<String>,
    /// The host of the server in use.
    pub server: Option<String>,
    pub slow_processor: bool,
    pub vectors_here: bool,
    /// The user agreed that the server in use is also sent the text of attached files.
    pub files_agreed: bool,
}

/// A model that runs on this computer.
#[derive(Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "MeaningModel"))]
pub struct ModelOnOffer {
    #[cfg_attr(test, ts(type = "\"basic\" | \"standard\" | \"advanced\""))]
    pub id: &'static str,
    pub bytes: u64,
    #[cfg_attr(test, ts(type = "\"english\" | \"many\""))]
    pub languages: &'static str,
    pub licence: &'static str,
    pub here: bool,
    pub recommended: bool,
}

/// The server that is asked instead. Its key is saved and never returned.
#[derive(Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "MeaningSavedServer"))]
#[serde(rename_all = "camelCase")]
pub struct SavedServer {
    pub address: String,
    pub model: String,
    pub has_key: bool,
}

/// What the server would be sent.
#[derive(Debug, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "MeaningEstimate"))]
pub struct Estimate {
    pub messages: i64,
    pub tokens: i64,
}

/// What a server answered to a made-up sentence.
#[derive(Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "MeaningTested"))]
pub struct Tested {
    /// How long its vectors are.
    pub dimensions: i64,
}

pub(crate) async fn status(state: &AppState) -> Result<Status> {
    let meaning = state.meaning.clone();
    state.read_in_turns(move |db| read_status(&meaning, db.into())).await
}

fn read_status(meaning: &Meaning, db: Turns) -> Result<Status> {
    let (indexes, on, allowed) = db.turn(|conn| Ok((db::meaning_indexes(conn)?, db::meaning_on(conn)?, may_run(conn)?)))?;
    let mut now = Status { state: "off", slow_processor: slow_processor(), ..Default::default() };
    let (Some(used), Some(built)) = (indexes.first(), indexes.last()) else {
        return Ok(now);
    };
    for index in &indexes {
        now.disk_bytes += db::meaning_size(db, index.id)? as u64;
    }
    now.disk_bytes += meaning.folder_size();
    now.model = Some(used.model.clone());
    now.model_here = meaning.is_here(used);
    now.next = (used.id != built.id).then(|| built.model.clone());
    if used.model == SERVER {
        now.server = Some(host(&used.address));
        now.files_agreed = used.files_agreed;
    }
    let files;
    (now.vectors_here, files) = db.turn(|conn| Ok((db::meaning_any(conn, used.id)?, files_allowed(conn, built)?)))?;
    (now.indexed, now.total) = db::meaning_progress(db, built.id, files)?;
    if on {
        standing(meaning, &mut now, built, allowed);
    }
    Ok(now)
}

/// What the index being built is at, when search by meaning is on.
fn standing(meaning: &Meaning, status: &mut Status, built: &MeaningIndex, allowed: bool) {
    let at = meaning.now().clone();
    let left = !built.complete || status.indexed < status.total;
    let missing = built.model != SERVER && !meaning.is_here(built);
    let size = meaning.model(built).map_or(0, |model| model.size());
    if !allowed && (left || missing) {
        (status.state, status.error) = ("paused", Some(SWITCHED_OFF.into()));
    } else if let Some(trouble) = at.trouble {
        status.state = if trouble.until.is_some() { "paused" } else { "failed" };
        status.error = Some(trouble.why);
    } else if missing && !built.may_download {
        (status.state, status.error) = ("failed", Some(MISSING.into()));
    } else if missing {
        status.state = "downloading";
        (status.downloaded, status.download_bytes) = at.downloading.unwrap_or((0, size));
    } else {
        status.state = if left { "indexing" } else { "ready" };
    }
}

pub(crate) fn models(state: &AppState) -> Vec<ModelOnOffer> {
    let root = state.meaning.root.get();
    let offer = |model: &super::models::Model| ModelOnOffer {
        id: model.id,
        bytes: model.size(),
        languages: model.languages,
        licence: model.licence,
        here: root.is_some_and(|root| super::download::downloaded(model, root)),
        recommended: model.id == "standard",
    };
    state.meaning.models.iter().map(offer).collect()
}

/// The server that was chosen last, also while another model is in use.
pub(crate) async fn saved_server(state: &AppState) -> Result<Option<SavedServer>> {
    let indexes = state.read(db::meaning_indexes).await?;
    let Some(index) = indexes.into_iter().rev().find(|index| index.model == SERVER) else {
        return Ok(None);
    };
    let has_key = !state.meaning.key(&index.address).await?.is_empty();
    Ok(Some(SavedServer { address: index.address, model: index.server_model, has_key }))
}

/// What choosing a server now would send it: every message the rules let through and, when the AI may
/// read attached files, their text.
pub(crate) async fn estimate(state: &AppState) -> Result<Estimate> {
    state.read_in_turns(|db| count_for_server(db.into())).await
}

fn count_for_server(db: Turns) -> Result<Estimate> {
    let mut sum = Estimate::default();
    let mut after = Some(0);
    while let Some(last) = after {
        after = db.turn(|conn| {
            let messages = db::meaning_messages(conn, last, PAGE)?;
            let files = settings::ai_files_on(conn)?;
            let never = settings::ai_never_send(conn)?;
            for &message in &messages {
                let pieces = pieces(conn, message, files, For::Server(&never))?.unwrap_or_default();
                sum.messages += i64::from(!pieces.is_empty());
                sum.tokens += pieces.iter().map(|piece| tokens(&piece.text)).sum::<i64>();
            }
            Ok(messages.last().copied())
        })?;
    }
    Ok(sum)
}
