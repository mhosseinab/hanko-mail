//! Search by meaning with the two connections the app has, and while one of them is held.

use std::time::{Duration, Instant};

use super::trial::{self, index, local};
use super::*;
use crate::db::AskFilter;

const CATS: &[(i64, &str)] = &[(1, "The kitten sleeps."), (2, "The tax is due."), (3, "A cat and tax.")];

/// Keep the writing connection for a while, as a long write does.
fn hold_the_writer(state: &AppState) -> std::thread::JoinHandle<()> {
    let db = state.db.clone();
    let (held, holding) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        let _conn = db::lock(&db);
        held.send(()).unwrap();
        std::thread::sleep(Duration::from_secs(3));
    });
    holding.recv().unwrap();
    holder
}

#[tokio::test]
async fn a_question_is_looked_up_and_answered_on_the_connection_that_reads() {
    let state = trial::two_connections("reads", CATS);
    index(&state, local("basic")).await;
    look_up(&state, "cat", false).await.unwrap();
    let near = state.read_in_turns(|db| near(db, "cat", &AskFilter::default())).await.unwrap();
    assert_eq!((near.ids, near.failed), (vec![1, 3, 2], None));
}

#[tokio::test]
async fn a_question_and_the_settings_are_answered_while_something_is_written() {
    let state = trial::two_connections("written", CATS);
    index(&state, local("basic")).await;
    let holder = hold_the_writer(&state);
    let asked = Instant::now();
    look_up(&state, "cat", true).await.unwrap();
    assert_eq!(status(&state).await.unwrap().state, "ready");
    assert!(asked.elapsed() < Duration::from_secs(2), "{:?}", asked.elapsed());
    holder.join().unwrap();
}
