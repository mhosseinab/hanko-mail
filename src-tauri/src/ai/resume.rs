//! A paused Ask Hanko turn can be restored in this process or from SQLCipher. Keep only the work,
//! never a connection, model key, image or review decision.
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use super::question::Question;
use super::run::{Line, Tally};
use super::tools::Desk;
use crate::error::{Error, Result};
use crate::guard::Never;

/// Distinguish an interrupted read from a bad tool argument the model can fix.
pub(super) const INTERRUPTED: &str = "Reading interrupted. ";
pub(super) const CHANGED: &str = "The question, available mail or AI settings changed. Please start over.";

#[derive(PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Scope {
    pub asked: Question,
    pub within: Option<Vec<i64>>,
    pub files: bool,
    pub never: Vec<Never>,
    pub server: String,
    pub model: String,
}

struct Saved {
    scope: Scope,
    desk: Desk,
    tally: Tally,
}

#[derive(Default)]
pub(super) struct Shelf(Mutex<VecDeque<(String, Option<Saved>)>>);

impl Shelf {
    fn open(&self) -> std::sync::MutexGuard<'_, VecDeque<(String, Option<Saved>)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn discard(&self, token: &str) {
        self.open().retain(|(key, _)| key != token);
    }

    pub(super) fn clear(&self) {
        self.open().clear();
    }

    pub(super) fn contains(&self, token: &str) -> bool {
        self.open().iter().any(|(key, _)| key == token)
    }

    pub(super) fn save(&self, line: &Line<'_>, scope: Scope, desk: Desk, durable: bool) {
        let token = &line.stop.token;
        if token.is_empty() || !desk.has_work() { return }
        let mut saved = self.open();
        let stopped = line.stop.stop_check();
        if stopped() { return }
        saved.retain(|(key, _)| key != token);
        // Durable checkpoints already have one authoritative copy. A marker
        // tells the command it should offer Resume without retaining mail twice.
        let local = (!durable).then(|| Saved { scope, desk, tally: line.tally() });
        saved.push_front((token.clone(), local));
        saved.truncate(4);
    }

    pub(super) fn take(&self, token: &str, scope: &Scope, line: &Line<'_>) -> Result<Desk> {
        let mut saved = self.open();
        let entry = saved.iter().position(|(key, _)| key == token).and_then(|i| saved.remove(i));
        let Some((_, Some(previous))) = entry else {
            return Err(Error("This progress is no longer available. Please start over.".into()));
        };
        if &previous.scope != scope { return Err(Error(CHANGED.into())) }
        line.restore(previous.tally);
        Ok(previous.desk)
    }
}

use crate::db::checkpoints;
use crate::state::AppState;
use super::{question::Earlier, Step};

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "AiPaused"))]
pub struct Paused {
    pub token: String,
    pub question: String,
    pub message_id: Option<i64>,
    pub earlier: Vec<Earlier>,
    pub step: Step,
}

pub(super) async fn list(state: &AppState) -> Result<Vec<Paused>> {
    let mut result = Vec::new();
    for (token, preview) in state.write(checkpoints::list).await? {
        if state.ai_calls.active(&token) { continue }
        if let Ok(mut paused) = serde_json::from_slice::<Paused>(&preview) {
            paused.step.token = token.clone();
            paused.token = token;
            result.push(paused);
        }
    }
    Ok(result)
}

pub(super) async fn discard(state: &AppState, token: String) -> Result<()> {
    state.write(move |conn| checkpoints::discard(conn, &token)).await
}
