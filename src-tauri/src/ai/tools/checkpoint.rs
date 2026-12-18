//! Publish progress only after the database has accepted that exact cursor.
//! The owned Pending enum is restored into the reader without replaying mail.
use super::{collect, financial, recurring, resume::Pending, Desk, Tools};
use crate::ai::resume::{Paused, Scope, CHANGED};
use crate::ai::run::{Line, Tally};
use crate::db::checkpoints;
use crate::error::{Error, Result};

#[derive(serde::Serialize)]
pub(super) enum Cursor<'a> {
    Collection(&'a collect::Progress),
    Receipts(&'a recurring::Progress),
    Report(&'a financial::Progress),
}

const FORMAT: u8 = 2;
const LOST: &str = "This progress is no longer available. Please start over.";
const SAVE_FAILED: &str = "Couldn’t save progress on this computer. Check free space and try again.";

impl Desk {
    pub(in crate::ai) async fn recover(line: &Line<'_>, old: &str, scope: &Scope) -> Result<Self> {
        let shelf = &line.state.ai_calls.paused;
        if !line.persist { return shelf.take(old, scope, line) }
        let (previous, current) = (old.to_string(), line.stop.token.clone());
        let data = line.state.write(move |conn| checkpoints::claim(conn, &previous, &current)).await?;
        let Some(data) = data else { return shelf.take(old, scope, line) };
        shelf.discard(old);
        type Snapshot = (u8, Scope, Desk, Tally, Option<Pending>);
        let (version, saved, mut desk, tally, cursor) = serde_json::from_slice::<Snapshot>(&data).map_err(|_| Error(LOST.into()))?;
        if version != FORMAT || saved != *scope { return Err(Error(CHANGED.into())) }
        if cursor.is_some() {
            desk.pending = cursor;
        } else if let Some(failed) = &mut desk.pending {
            // A refused or timed-out request should be smaller on Resume.
            // A process exit between batches has no failure and keeps its size.
            let limit = match failed {
                Pending::Collection(reader) => &mut reader.limit,
                Pending::Receipts(reader) => &mut reader.limit,
                Pending::Report(reader) => &mut reader.limit,
            };
            *limit = (*limit / 2).max(1);
        }
        desk.step.saved = Some(desk.step.read);
        line.restore(tally);
        Ok(desk)
    }
}

impl<'a> Tools<'a> {
    pub(in crate::ai) fn saving(mut self, scope: &'a Scope) -> Self {
        self.scope = self.line.persist.then_some(scope);
        self
    }

    pub(super) async fn checkpoint(&self, cursor: Option<Cursor<'_>>, read: i64) -> Result<()> {
        let Some(scope) = self.scope else { return Ok(()) };
        let token = self.line.stop.token.clone();
        let (work, preview) = {
            let mut desk = self.desk();
            if token.is_empty() || (cursor.is_none() && !desk.has_work()) { return Ok(()) }
            desk.step.read = read;
            let mut step = desk.step.clone();
            step.saved = Some(read);
            step.token = token.clone();
            let asked = &scope.asked;
            let preview = Paused { token: token.clone(), question: asked.question.clone(), earlier: asked.earlier.clone(), message_id: asked.message_id, step };
            let work = serde_json::to_vec(&(FORMAT, scope, &*desk, self.line.tally(), cursor)).map_err(|_| Error(SAVE_FAILED.into()))?;
            (work, serde_json::to_vec(&preview)?)
        };
        let stopped = self.line.stop.stop_check();
        self.line.state.write(move |conn| {
            if stopped() { return Err(Error("Stopped.".into())) }
            checkpoints::save(conn, &token, &preview, &work).map_err(|_| Error(SAVE_FAILED.into()))
        }).await?;
        self.step(|step, _| step.saved = Some(read));
        Ok(())
    }

    pub(in crate::ai) async fn save_step(&self) -> Result<()> {
        let read = self.desk().step.read;
        self.checkpoint(None, read).await
    }
}
