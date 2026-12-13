//! A question by its meaning. `look_up` makes its vector once and keeps how near each message is,
//! in memory; `near` then picks the nearest messages that the filters let through.

use std::collections::HashMap;

use rusqlite::Connection;

use super::server::{allow_question, files_allowed, Failed};
use super::text::own_passage;
use super::vector::score;
use super::{load, may_run, SERVER};
use crate::db::{self, AskFilter, MeaningIndex, Turns};
use crate::error::{Error, Result};
use crate::state::AppState;

/// How many messages are taken as near to a question.
const NEAREST: usize = 20;
/// How many vectors are compared before the database is let go of.
const PAGE: usize = 2_000;

/// The messages a question is near to.
#[derive(Default)]
pub(crate) struct Near {
    /// The nearest first.
    pub(crate) ids: Vec<i64>,
    /// The passage that is nearest, unless it stands in an attached file.
    pub(crate) passages: HashMap<i64, String>,
    /// Every message that the filters let through, the newest first.
    pub(crate) scope: Vec<i64>,
    /// Why meaning could not be used although it is on: a sentence without its full stop.
    pub(crate) failed: Option<String>,
}

/// Work out how near each message is to a question, unless that is known. `again` does it in any
/// case, since mail may have come in. What goes wrong is kept for `near` to report.
pub(crate) async fn look_up(state: &AppState, question: &str, again: bool) -> Result<()> {
    let asked = question.to_string();
    let index = state.read(move |conn| {
        let Some(index) = used(conn)? else { return Ok(None) };
        let known = db::meaning_asked(conn, &asked)?.is_some_and(|(_, made_with, failed)| made_with == index.id && failed.is_none());
        Ok((again || !known).then_some(index))
    });
    let Some(index) = index.await? else {
        return Ok(());
    };
    let (near, failed) = match compare(state, &index, question).await {
        Ok(near) => (near, None),
        Err(failed) => (Vec::new(), Some(failed.sentence().trim_end_matches('.').to_string())),
    };
    let asked = question.to_string();
    // On the connection that reads, where `near` looks for it.
    state.read(move |conn| db::set_meaning_asked(conn, &asked, index.id, failed.as_deref(), &near)).await
}

/// The index that answers, when it has vectors and may be used.
fn used(conn: &Connection) -> Result<Option<MeaningIndex>> {
    if !db::meaning_on(conn)? || !may_run(conn)? {
        return Ok(None);
    }
    let first = db::meaning_indexes(conn)?.into_iter().next();
    Ok(match first {
        Some(index) if db::meaning_any(conn, index.id)? => Some(index),
        _ => None,
    })
}

/// The best score of each message: (message, score, row of the vector).
async fn compare(state: &AppState, index: &MeaningIndex, question: &str) -> std::result::Result<Vec<(i64, f32, i64)>, Failed> {
    let alone = state.read(db::meaning_indexes).await?.len() == 1;
    let trouble = state.meaning.now().trouble.clone();
    if let Some(trouble) = trouble.filter(|trouble| alone && trouble.until.is_none()) {
        // Nothing helps until the user changes something, so nothing is sent either.
        return Err(Failed::For(trouble.why));
    }
    let asked = embed(state, index, question).await?;
    let index = index.clone();
    Ok(state.read_in_turns(move |db| score_all(db.into(), &index, &asked)).await?)
}

fn score_all(db: Turns, index: &MeaningIndex, asked: &[i8]) -> Result<Vec<(i64, f32, i64)>> {
    let files = db.turn(|conn| files_allowed(conn, index))?;
    let mut best: HashMap<i64, (f32, i64)> = HashMap::new();
    let mut after = 0;
    loop {
        let page = db.turn(|conn| db::meaning_vectors(conn, index.id, files, after, PAGE))?;
        let Some(last) = page.last() else { break };
        after = last.0;
        for (row, message, vector) in &page {
            let score = score(asked, vector)?;
            let one = best.entry(*message).or_insert((score, *row));
            if score > one.0 {
                *one = (score, *row);
            }
        }
    }
    Ok(best.into_iter().map(|(message, (score, row))| (message, score, row)).collect())
}

async fn embed(state: &AppState, index: &MeaningIndex, question: &str) -> std::result::Result<Vec<i8>, Failed> {
    let asked = question.to_string();
    if index.model == SERVER {
        let index = index.clone();
        let hidden = state.read_in_turns(move |db| Ok(Turns::from(db).turn(|conn| allow_question(conn, &index, &asked))?.hide()));
        return Ok(hidden.await?.send(state).await?.swap_remove(0));
    }
    let embedder = load(state, index).await?;
    let made = tokio::task::spawn_blocking(move || embedder.embed_query(&asked));
    made.await.map_err(Error::from)?.map_err(|_| Failed::For("The model could not read the question.".into()))
}

/// The nearest messages that a filter lets through. Nothing when `look_up` was not asked first.
pub(crate) fn near<'a>(db: impl Into<Turns<'a>>, question: &str, filter: &AskFilter) -> Result<Near> {
    let db = db.into();
    let known = db.turn(|conn| {
        let Some(index) = used(conn)? else { return Ok(None) };
        Ok(db::meaning_asked(conn, question)?.filter(|asked| asked.1 == index.id))
    })?;
    let Some((asked, _, failed)) = known else {
        return Ok(Near::default());
    };
    let scope = db::ask_newest(db, &[], filter)?;
    let mut near = Near { failed, ..Default::default() };
    let among = scope.iter().copied().collect();
    for (message, _, vector) in db.turn(|conn| db::meaning_near(conn, asked, &among, NEAREST))? {
        near.ids.push(message);
        if let Some(passage) = db.turn(|conn| own_passage(conn, message, vector))? {
            near.passages.insert(message, passage);
        }
    }
    near.scope = scope;
    Ok(near)
}
