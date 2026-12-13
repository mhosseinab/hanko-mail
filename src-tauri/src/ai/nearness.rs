//! What search by meaning adds to the messages a question finds, and what it leaves alone. The
//! made-up model knows that "kitten" means "cat", and what "tax" is, and nothing else.

use super::answer::Found;
use super::evaluation::{add, ask, mailbox, words, Mail, LENA, OMAR};
use super::prompts::{Operation, SearchPlan};
use super::select::{look_up, search};
use crate::db;
use crate::meaning::trial::{self, choose_here, index, knowing, local, server};
use crate::meaning::{choose, off};
use crate::state::AppState;

/// The usual mailbox, with a kitten from Lena in message 20 and one that may not be sent in 21.
fn mail() -> rusqlite::Connection {
    let conn = mailbox();
    for (id, from, folder) in [(20, LENA, 10), (21, LENA, 16)] {
        add(&conn, Mail { id, thread: "pet", day: "2026-11-20", from, to: "Katy Reid", subject: "News", body: "The kitten sleeps all day.", folder });
    }
    conn.execute("UPDATE messages SET unread = 0 WHERE id >= 20", []).unwrap();
    conn
}

async fn with_meaning(name: &str) -> AppState {
    let state = trial::state(mail(), name);
    index(&state, local("basic")).await;
    state
}

async fn find(state: &AppState, question: &str, plan: &SearchPlan) -> Found {
    look_up(state, question, plan, true).await.unwrap();
    search(&state.conn(), question, plan).unwrap()
}

fn ids(found: &Found) -> Vec<i64> {
    found.messages.iter().map(|message| message.id).collect()
}

fn plan(operation: Operation, list: &[&str]) -> SearchPlan {
    SearchPlan { operation, words: words(list), ..Default::default() }
}

#[tokio::test]
async fn a_question_that_shares_no_word_with_the_mail_finds_it() {
    let state = with_meaning("no-word").await;
    let question = "Where is the cat?";
    let cat = plan(Operation::Answer, &["cat"]);
    assert_eq!(search(&state.conn(), question, &cat).unwrap().total, 0, "not looked up yet");
    let found = find(&state, question, &cat).await;
    assert!(ids(&found).starts_with(&[21, 20]), "{:?}", ids(&found));
    assert_eq!((found.by_meaning, found.meaning_failed.as_deref()), (found.total, None));
    // What the rules hold back is found, counted and not read.
    assert!(found.held_back >= 1);
    let asked = ask(&state.conn(), question, &cat);
    assert_eq!(asked.sources[0].id, 20);
    assert!(asked.sources.iter().all(|source| ![9, 14, 21].contains(&source.id)));
    off(&state).await.unwrap();
    let without = find(&state, question, &cat).await;
    assert_eq!((without.total, without.by_meaning), (0, 0));
}

#[tokio::test]
async fn what_words_and_meaning_both_find_comes_first_and_counts_as_found_by_words() {
    let state = with_meaning("both").await;
    add(&state.conn(), Mail { id: 22, thread: "vet", day: "2025-01-01", from: OMAR, to: "Katy Reid", subject: "Vet", body: "The cat is well.", folder: 10 });
    add(&state.conn(), Mail { id: 23, thread: "tax", day: "2026-12-08", from: OMAR, to: "Katy Reid", subject: "Tax", body: "The tax on a catalogue.", folder: 10 });
    trial::finish(&state).await;
    let found = find(&state, "How is the cat?", &plan(Operation::Answer, &["cat"])).await;
    let order = ids(&found);
    assert_eq!(order[0], 22, "{order:?}");
    let by_words = { off(&state).await.unwrap(); find(&state, "How is the cat?", &plan(Operation::Answer, &["cat"])).await.total };
    assert!(by_words >= 1);
    assert_eq!(found.by_meaning, found.total - by_words);
}

#[tokio::test]
async fn a_list_is_the_newest_first_also_with_what_meaning_found() {
    let state = with_meaning("list").await;
    let found = find(&state, "Which mails are about the boat or a cat?", &plan(Operation::List, &["boat", "cat"])).await;
    let dates: Vec<i64> = found.messages.iter().map(|message| message.date).collect();
    assert!(dates.is_sorted_by(|a, b| a >= b));
    for id in [1, 2, 3, 6, 20] {
        assert!(ids(&found).contains(&id), "{id}");
    }
}

#[tokio::test]
async fn a_count_the_latest_and_a_table_are_the_same_with_meaning_on_and_off() {
    let (address, got) = knowing().await;
    let state = trial::state(mail(), "same");
    index(&state, server(&address, "k")).await;
    let asked = got.heads().len();
    let of_lena = |operation| SearchPlan { from: "Lena".into(), ..plan(operation, &["cat"]) };
    let mut all = Vec::new();
    for operation in [Operation::Count, Operation::Latest, Operation::Extract] {
        all.extend([plan(operation, &["cat"]), plan(operation, &["price", "boat"]), plan(operation, &[]), of_lena(operation)]);
    }
    let question = "How much is the cat, the boat and the tax?";
    // Even when the same question was looked up before, for an answer.
    look_up(&state, question, &plan(Operation::Answer, &["cat"]), true).await.unwrap();
    let mut on = Vec::new();
    for plan in &all {
        on.push(find(&state, question, plan).await);
    }
    assert_eq!(got.heads().len(), asked + 1, "only the answer asked for a vector");
    off(&state).await.unwrap();
    for (plan, on) in all.iter().zip(on) {
        let without = find(&state, question, plan).await;
        assert_eq!((ids(&on), on.total, on.by_meaning), (ids(&without), without.total, 0), "{plan:?}");
        assert_eq!((on.held_back, on.loosened, on.plan), (without.held_back, without.loosened, without.plan));
    }
}

#[tokio::test]
async fn the_filters_hold_for_meaning_too_and_are_dropped_only_when_neither_finds_anything() {
    let state = with_meaning("filters").await;
    let cat = || plan(Operation::Answer, &["cat"]);
    let from_lena = find(&state, "Where is the cat?", &SearchPlan { from: "Lena".into(), ..cat() }).await;
    assert!(from_lena.loosened.is_empty() && from_lena.plan.from == "Lena");
    assert!(from_lena.messages.iter().all(|message| message.from_name == LENA.0));
    assert!(ids(&from_lena).starts_with(&[21, 20]));
    let in_days = SearchPlan { after: "2026-11-20".into(), before: "2026-11-20".into(), to: "Katy".into(), ..cat() };
    let found = find(&state, "Where is the cat?", &in_days).await;
    assert_eq!((ids(&found), found.loosened), (vec![21, 20], vec![]));
    // Nothing is inside the filter, so it is dropped, and meaning joins the wider search.
    let nobody = find(&state, "Where is the cat?", &SearchPlan { from: "Nobody".into(), ..cat() }).await;
    assert_eq!(nobody.loosened, ["from"]);
    assert!(ids(&nobody).starts_with(&[21, 20]));
    let unread = find(&state, "Where is the cat?", &SearchPlan { unread: true, ..cat() }).await;
    assert!(ids(&unread).iter().all(|id| [8, 10, 13].contains(id)));
}

#[tokio::test]
async fn a_conversation_stays_as_it_is() {
    let state = with_meaning("conversation").await;
    let found = find(&state, "Where is the cat?", &SearchPlan { message_id: Some(3), ..plan(Operation::Answer, &["cat"]) }).await;
    assert_eq!((ids(&found), found.by_meaning), (vec![3, 2, 1], 0));
}

#[tokio::test]
async fn the_part_of_a_long_message_that_was_near_is_what_is_read() {
    let state = trial::state(mailbox(), "passage");
    let filler = |n: i64| (0..n).map(|i| format!("Line {i} of the minutes speaks of nothing in particular.\n")).collect::<String>();
    let body = format!("{}\nThe kitten sleeps beside the boiler.\n\n{}", filler(150), filler(150));
    add(&state.conn(), Mail { id: 20, thread: "long", day: "2026-11-20", from: LENA, to: "Katy Reid", subject: "Minutes", body: &body, folder: 10 });
    index(&state, local("basic")).await;
    let (question, cat) = ("Where is the cat?", plan(Operation::Answer, &["cat"]));
    find(&state, question, &cat).await;
    let asked = ask(&state.conn(), question, &cat);
    assert_eq!(asked.sources[0].id, 20);
    assert!(asked.user.contains("beside the boiler"), "{}", asked.user);
}

#[tokio::test]
async fn what_is_ready_answers_while_the_first_preparation_runs() {
    let state = trial::state(mail(), "part");
    choose(&state, local("basic")).await.unwrap();
    trial::step(&state).await;
    let found = find(&state, "Where is the cat?", &plan(Operation::Answer, &["cat"])).await;
    assert!(found.by_meaning > 0 && found.by_meaning < 12, "{}", found.by_meaning);
    assert!(found.meaning_failed.is_none());
}

#[tokio::test]
async fn when_meaning_fails_the_words_answer_and_the_reason_is_told() {
    let (address, _) = trial::listen(|number, texts| {
        if number == 0 { ("200 OK".into(), trial::vectors(texts)) } else { ("500 Broken".into(), format!("sk-secret {texts:?}")) }
    })
    .await;
    let state = trial::state(mail(), "broken");
    index(&state, server(&address, "sk-secret")).await;
    let found = find(&state, "What is the price of Omar's boat?", &plan(Operation::Answer, &["price", "boat"])).await;
    assert!(ids(&found).contains(&3));
    assert_eq!((found.by_meaning, found.meaning_failed.as_deref()), (0, Some("127.0.0.1 has a problem")));
    // A new answer of the server's replaces what went wrong.
    choose_here(&state, "basic").await;
    trial::finish(&state).await;
    assert!(find(&state, "What is the price of Omar's boat?", &plan(Operation::Answer, &["price", "boat"])).await.meaning_failed.is_none());
    assert_eq!(db::ai_requests(&state.conn(), 9).unwrap().len(), 1, "one line for the server and the day");
}
