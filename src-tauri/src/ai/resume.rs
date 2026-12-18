//! A failed Ask Hanko turn can continue in this process. Keep only the work,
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

#[derive(PartialEq)]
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
pub(super) struct Shelf(Mutex<VecDeque<(String, Saved)>>);

impl Shelf {
    fn open(&self) -> std::sync::MutexGuard<'_, VecDeque<(String, Saved)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn discard(&self, token: &str) {
        self.open().retain(|(key, _)| key != token);
    }

    pub(super) fn contains(&self, token: &str) -> bool {
        self.open().iter().any(|(key, _)| key == token)
    }

    pub(super) fn save(&self, line: &Line<'_>, scope: Scope, desk: Desk) {
        let token = &line.stop.token;
        if token.is_empty() || !desk.has_work() { return }
        let mut saved = self.open();
        saved.retain(|(key, _)| key != token);
        saved.push_front((token.clone(), Saved { scope, desk, tally: line.tally() }));
        saved.truncate(4);
    }

    pub(super) fn take(&self, token: &str, scope: &Scope, line: &Line<'_>) -> Result<Desk> {
        let mut saved = self.open();
        let entry = saved.iter().position(|(key, _)| key == token).and_then(|i| saved.remove(i));
        let Some((_, previous)) = entry else {
            return Err(Error("This progress is no longer available. Please start over.".into()));
        };
        if &previous.scope != scope { return Err(Error(CHANGED.into())) }
        line.restore(previous.tally);
        Ok(previous.desk)
    }
}
