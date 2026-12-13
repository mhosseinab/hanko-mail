//! Search by meaning from the choice of a model to the messages a question finds, with made-up models.

use rusqlite::Connection;

use super::download::tests::{reply, server as tls_server};
use super::index::{one_step, run_out};
use super::trial::{self, add, attach, choose_here, index, knowing, listen, local, mailbox, server, vectors};
use super::*;
use crate::db::AskFilter;

const CATS: &[(i64, &str)] = &[(1, "The kitten sleeps."), (2, "The tax is due."), (3, "A cat and tax.")];

/// What a question finds, the nearest first.
async fn found(state: &AppState, question: &str) -> Vec<i64> {
    look_up(state, question, true).await.unwrap();
    near(&state.conn(), question, &AskFilter::default()).unwrap().ids
}

fn failed(state: &AppState, question: &str) -> Option<String> {
    near(&state.conn(), question, &AskFilter::default()).unwrap().failed
}

fn run(state: &AppState, sql: &str) {
    state.conn().execute(sql, []).unwrap();
}

fn number(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn vectors_kept(state: &AppState) -> i64 {
    number(&state.conn(), "SELECT count(*) FROM meaning_vectors")
}

async fn now(state: &AppState) -> (&'static str, Option<String>) {
    let status = status(state).await.unwrap();
    (status.state, status.error)
}

/// Make the app download its models from a server of the test, which has all files of the first one
/// or, when `spoilt`, others. Returned: what was asked for. The files on disk are deleted.
async fn downloads(state: &AppState, spoilt: bool) -> Arc<Mutex<Vec<String>>> {
    let folder = state.meaning.models[0].folder(state.meaning.root().unwrap());
    let read = |name: &str| std::fs::read(folder.join(name)).unwrap();
    let (mut model, tokenizer) = (read("model.safetensors"), read("tokenizer.json"));
    if spoilt {
        *model.last_mut().unwrap() ^= 1;
    }
    let (client, heads) = tls_server(move |head| reply("200 OK", if head.contains("tokenizer.json") { &tokenizer } else { &model })).await;
    assert!(state.meaning.client.set(client).is_ok());
    std::fs::remove_dir_all(state.meaning.root().unwrap()).unwrap();
    heads
}

#[tokio::test]
async fn a_model_is_downloaded_and_then_finds_mail_that_shares_no_word() {
    let state = trial::state(mailbox(CATS), "first");
    assert_eq!(status(&state).await.unwrap().state, "off");
    let heads = downloads(&state, false).await;
    run_out(&state).await;
    assert!(heads.lock().unwrap().is_empty(), "nothing is downloaded before the user chose it");
    let chosen = choose(&state, local("basic")).await.unwrap();
    assert_eq!((chosen.state, chosen.model_here, chosen.downloaded), ("downloading", false, 0));
    assert_eq!(chosen.download_bytes, state.meaning.models[0].size());
    run_out(&state).await;
    let ready = status(&state).await.unwrap();
    assert_eq!((ready.state, ready.indexed, ready.total, ready.model.as_deref()), ("ready", 3, 3, Some("basic")));
    assert!(ready.model_here && ready.vectors_here && ready.disk_bytes > chosen.disk_bytes && ready.error.is_none());
    assert_eq!(heads.lock().unwrap().len(), 2);
    assert_eq!(found(&state, "cat").await, [1, 3, 2]);
    let near = near(&state.conn(), "cat", &AskFilter { from: "nobody".into(), ..Default::default() }).unwrap();
    assert!(near.ids.is_empty() && near.failed.is_none(), "a filter holds for meaning too");
}

#[tokio::test]
async fn a_damaged_download_is_deleted_and_started_again_only_by_the_user() {
    let state = trial::state(mailbox(CATS), "spoilt");
    let heads = downloads(&state, true).await;
    index(&state, local("basic")).await;
    let failed = status(&state).await.unwrap();
    assert_eq!((failed.state, failed.model_here, failed.vectors_here), ("failed", false, false));
    assert_eq!(failed.error.as_deref(), Some("The downloaded file was damaged, so it was deleted."));
    let asked = heads.lock().unwrap().len();
    run_out(&state).await;
    assert_eq!(on(&state).await.unwrap_err().0, "The model is not on this computer.");
    run_out(&state).await;
    assert_eq!(heads.lock().unwrap().len(), asked);
    choose(&state, local("basic")).await.unwrap();
    run_out(&state).await;
    assert!(heads.lock().unwrap().len() > asked);
}

#[tokio::test]
async fn a_model_file_that_changed_on_disk_is_deleted_and_never_opened() {
    let state = trial::state(mailbox(CATS), "changed");
    let file = state.meaning.models[0].folder(state.meaning.root().unwrap()).join("model.safetensors");
    let mut bytes = std::fs::read(&file).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    std::fs::write(&file, bytes).unwrap();
    choose(&state, local("basic")).await.unwrap();
    assert!(index::one_turn_fails(&state).await);
    assert!(!file.exists());
    assert_eq!((now(&state).await.0, vectors_kept(&state)), ("failed", 0));
}

#[tokio::test]
async fn indexing_goes_on_after_a_restart_and_embeds_nothing_twice() {
    let (address, got) = knowing().await;
    let state = trial::state(mailbox(&[]), "resumed");
    for id in 1..=150 {
        add(&state.conn(), id, &format!("Cat {id}."), 10);
    }
    choose(&state, server(&address, "k")).await.unwrap();
    assert!(one_step(&state).await);
    let half = status(&state).await.unwrap();
    assert!(half.state == "indexing" && half.indexed > 0 && half.indexed < 150, "{half:?}");
    // The newest first, and what is there answers already.
    let first = found(&state, "kitten").await;
    assert!(first.len() == 20 && first.iter().all(|id| *id > 150 - half.indexed));
    run_out(&state).await;
    assert_eq!(status(&state).await.unwrap().indexed, 150);
    let passages: Vec<String> = got.texts().into_iter().filter(|text| text.contains("Cat")).collect();
    assert_eq!(passages.len(), 150);
    assert_eq!(passages.iter().collect::<std::collections::HashSet<_>>().len(), 150);
    assert!(got.requests().iter().all(|texts| texts.len() <= 64));
}

#[tokio::test]
async fn new_mail_is_added_and_deleted_mail_and_trash_are_not_searched() {
    let state = trial::state(mailbox(CATS), "followed");
    add(&state.conn(), 5, "Cat in the trash.", 12);
    add(&state.conn(), 6, "Cat that is junk.", 13);
    add(&state.conn(), 7, "Cat, a draft.", 14);
    index(&state, local("basic")).await;
    assert_eq!(status(&state).await.unwrap().total, 3);
    add(&state.conn(), 4, "Another kitten.", 10);
    assert_eq!(now(&state).await.0, "indexing");
    run_out(&state).await;
    assert_eq!(found(&state, "cat").await, [4, 1, 3, 2]);
    run(&state, "DELETE FROM messages WHERE id = 4");
    run(&state, "UPDATE message_folders SET folder_id = 12 WHERE message_id = 1");
    assert_eq!(found(&state, "cat").await, [3, 2]);
    assert_eq!(number(&state.conn(), "SELECT count(*) FROM meaning_vectors WHERE message_id = 4"), 0);
}

#[tokio::test]
async fn a_reset_makes_the_vectors_again_without_a_download() {
    let state = trial::state(mailbox(CATS), "reset");
    index(&state, local("basic")).await;
    let before = status(&state).await.unwrap();
    let after = reset(&state).await.unwrap();
    assert_eq!((after.state, after.indexed, after.vectors_here, after.model_here), ("indexing", 0, false, true));
    assert_eq!(vectors_kept(&state), 0);
    run_out(&state).await;
    assert_eq!(status(&state).await.unwrap(), before);
    // While it is off the vectors are only deleted.
    off(&state).await.unwrap();
    reset(&state).await.unwrap();
    run_out(&state).await;
    assert_eq!((now(&state).await.0, vectors_kept(&state)), ("off", 0));
    assert_eq!(on(&state).await.unwrap().state, "indexing");
}

#[tokio::test]
async fn off_keeps_everything_and_remove_leaves_nothing() {
    let state = trial::state(mailbox(CATS), "removed");
    index(&state, local("basic")).await;
    assert_eq!(remove(&state).await.unwrap_err().0, "Switch search by meaning off first.");
    let off = off(&state).await.unwrap();
    assert_eq!((off.state, off.model_here, off.vectors_here), ("off", true, true));
    assert!(found(&state, "cat").await.is_empty(), "not used while it is off");
    assert_eq!(on(&state).await.unwrap().state, "ready");
    super::off(&state).await.unwrap();
    let removed = remove(&state).await.unwrap();
    assert_eq!((removed.state, removed.model, removed.disk_bytes, removed.vectors_here), ("off", None, 0, false));
    assert!(!state.meaning.root().unwrap().exists());
    assert_eq!(number(&state.conn(), "SELECT (SELECT count(*) FROM meaning_indexes) + (SELECT count(*) FROM meaning_vectors) + (SELECT count(*) FROM meaning_done)"), 0);
    assert_eq!(on(&state).await.unwrap_err().0, "Choose a model first.");
}

#[tokio::test]
async fn vectors_of_a_deleted_index_are_never_used_and_soon_gone() {
    // As after the app was closed between the two.
    let state = trial::state(mailbox(CATS), "leftovers");
    index(&state, local("basic")).await;
    let kept = db::meaning_indexes(&state.conn()).unwrap()[0].id;
    for index in [kept - 1, kept + 1] {
        let conn = state.conn();
        conn.execute("INSERT INTO meaning_vectors (index_id, message_id, starts, ends, vector) SELECT ?1, message_id, starts, ends, vector FROM meaning_vectors WHERE index_id = ?2", [index, kept]).unwrap();
    }
    assert_eq!(found(&state, "cat").await, [1, 3, 2]);
    run_out(&state).await;
    assert_eq!(vectors_kept(&state), 3);
    assert_eq!(found(&state, "cat").await, [1, 3, 2]);
}

#[tokio::test]
async fn the_key_of_a_server_goes_when_the_server_does() {
    let (address, _) = knowing().await;
    let state = trial::state(mailbox(CATS), "keys");
    index(&state, server(&address, "sk-secret")).await;
    let saved = saved_server(&state).await.unwrap().unwrap();
    assert_eq!((saved.address.as_str(), saved.model.as_str(), saved.has_key), (address.as_str(), "vec-1", true));
    off(&state).await.unwrap();
    remove(&state).await.unwrap();
    assert!(saved_server(&state).await.unwrap().is_none());
    assert_eq!(state.meaning.key(&address).await.unwrap(), "");
}

#[tokio::test]
async fn another_model_takes_over_only_once_it_is_through_with_all_mail() {
    let state = trial::state(mailbox(CATS), "change");
    for id in 4..=20 {
        add(&state.conn(), id, "Nothing of note.", 10);
    }
    index(&state, local("basic")).await;
    choose_here(&state, "standard").await;
    assert!(one_step(&state).await);
    let between = status(&state).await.unwrap();
    assert_eq!((between.state, between.model.as_deref(), between.next.as_deref()), ("indexing", Some("basic"), Some("standard")));
    assert!(between.indexed > 0 && between.indexed < between.total);
    assert!(vectors_kept(&state) > 20, "both have vectors");
    assert_eq!(found(&state, "cat").await[..2], [1, 3], "the old one answers, with its own vectors alone");
    run_out(&state).await;
    let after = status(&state).await.unwrap();
    assert_eq!((after.state, after.model.as_deref(), after.next), ("ready", Some("standard"), None));
    assert_eq!(vectors_kept(&state), 20);
    assert!(!state.meaning.models[0].folder(state.meaning.root().unwrap()).exists(), "the old model is deleted");
    assert_eq!(found(&state, "cat").await[..2], [1, 3]);
}

#[tokio::test]
async fn a_change_can_be_given_up_while_it_indexes_and_while_it_downloads() {
    let state = trial::state(mailbox(CATS), "given-up");
    for id in 4..=20 {
        add(&state.conn(), id, "Nothing of note.", 10);
    }
    index(&state, local("basic")).await;
    let before = status(&state).await.unwrap();
    choose_here(&state, "standard").await;
    assert!(one_step(&state).await);
    let kept = cancel_change(&state).await.unwrap();
    assert_eq!((kept.state, kept.model.as_deref(), kept.next), ("ready", Some("basic"), None));
    assert_eq!(vectors_kept(&state), 20);
    assert!(!state.meaning.models[1].folder(state.meaning.root().unwrap()).exists());
    choose(&state, local("standard")).await.unwrap();
    assert_eq!(now(&state).await.0, "downloading");
    assert_eq!(cancel_change(&state).await.unwrap().state, "ready");
    assert_eq!(status(&state).await.unwrap().model, before.model);
    // With no change under way there is nothing to give up.
    assert_eq!(cancel_change(&state).await.unwrap().state, "ready");
    assert_eq!(found(&state, "cat").await[..2], [1, 3]);
}

#[tokio::test]
async fn the_worker_tells_how_far_it_is_and_stops_a_download_that_is_given_up() {
    let state = trial::state(mailbox(CATS), "worker");
    let told = Mutex::new(Vec::new());
    // A server that takes the connection and never says a word.
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let silent = reqwest::Client::builder().resolve("huggingface.co", silent.local_addr().unwrap()).build().unwrap();
    std::fs::remove_dir_all(state.meaning.root().unwrap()).unwrap();
    assert!(state.meaning.client.set(silent).is_ok());
    let user = async {
        // It tells something once a second at most.
        tokio::time::sleep(Duration::from_millis(1_100)).await;
        choose(&state, local("basic")).await.unwrap();
        let seen = |what: &str| told.lock().unwrap().iter().any(|status: &Status| status.state == what);
        while !seen("downloading") {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let stopped = cancel_change(&state).await.unwrap();
        assert_eq!((stopped.state, stopped.model), ("off", None));
        while told.lock().unwrap().last().unwrap().state != "off" {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(!state.meaning.root().unwrap().exists());
    };
    let worker = work(&state, |status| told.lock().unwrap().push(status));
    tokio::select! {
        _ = worker => panic!("the worker ended"),
        done = tokio::time::timeout(Duration::from_secs(20), user) => done.unwrap(),
    }
}

#[tokio::test]
async fn with_the_questions_or_the_ai_off_nothing_is_downloaded_indexed_or_sent() {
    let (address, got) = knowing().await;
    let state = trial::state(mailbox(CATS), "ask-off");
    choose(&state, server(&address, "k")).await.unwrap();
    for (key, value, back) in [("ai_ask", "off", ""), ("ai_consent", "", "yes")] {
        db::set_setting(&state.conn(), key, value).unwrap();
        run_out(&state).await;
        look_up(&state, "cat", true).await.unwrap();
        let why = "Switch on the AI features and the questions about your mail first.";
        assert_eq!(now(&state).await, ("paused", Some(why.into())), "{key}");
        assert_eq!(choose(&state, local("basic")).await.unwrap_err().0, why);
        assert_eq!(on(&state).await.unwrap_err().0, why);
        db::set_setting(&state.conn(), key, back).unwrap();
    }
    assert!(got.heads().is_empty());
    run_out(&state).await;
    assert_eq!((now(&state).await.0, got.texts().len()), ("ready", 3));
}

#[tokio::test]
async fn a_server_is_sent_nothing_that_the_rules_hold_back() {
    let (address, got) = knowing().await;
    let state = trial::state(mailbox(CATS), "held");
    add(&state.conn(), 4, "The private cat.", 16);
    add(&state.conn(), 5, "Your verification code is 123456. The cat knows it.", 10);
    add(&state.conn(), 6, "The cat in the trash.", 12);
    db::set_setting(&state.conn(), "ai_never_send", r#"[{"kind":"folder","value":16}]"#).unwrap();
    assert_eq!(estimate(&state).await.unwrap().messages, 3);
    index(&state, server(&address, "k")).await;
    assert_eq!(now(&state).await.0, "ready");
    let sent = got.texts().concat();
    assert_eq!(got.texts().len(), 3, "{sent}");
    for word in ["private", "123456", "trash"] {
        assert!(!sent.contains(word), "{sent}");
    }
    // A model on this computer sends nothing anywhere, so it reads them.
    choose_here(&state, "basic").await;
    run_out(&state).await;
    assert_eq!(found(&state, "kitten").await.len(), 5);
    assert_eq!(got.texts().len(), 3);
}

#[tokio::test]
async fn files_go_to_a_server_only_when_they_may_be_read_and_the_user_agreed() {
    let (address, got) = knowing().await;
    let state = trial::state(mailbox(CATS), "files");
    attach(&state.conn(), 2, "A kitten in a file.");
    let files = |got: &trial::Got| got.texts().iter().filter(|text| text.contains("in a file")).count();
    assert_eq!(files_agreed(&state).await.unwrap_err().0, "No server is used for search by meaning.");
    // Chosen while the AI may not read files, so the dialog did not speak of them.
    index(&state, server(&address, "k")).await;
    assert!(!status(&state).await.unwrap().files_agreed);
    db::set_setting(&state.conn(), "ai_files", "on").unwrap();
    run_out(&state).await;
    assert_eq!((now(&state).await.0, files(&got)), ("ready", 0));
    assert!(files_agreed(&state).await.unwrap().files_agreed);
    run_out(&state).await;
    assert_eq!((files(&got), got.texts().len()), (1, 4), "only the file is sent, its message was");
    assert_eq!(found(&state, "cat").await[..2], [2, 1]);
    // Agreed, but the AI may no longer read them.
    db::set_setting(&state.conn(), "ai_files", "off").unwrap();
    attach(&state.conn(), 1, "A second kitten in a file.");
    run_out(&state).await;
    assert_eq!(files(&got), 1);
    assert_eq!(found(&state, "cat").await[0], 1, "what was sent of a file is not used either");
    // Choosing while it may read them agrees to both; another server is agreed to on its own.
    db::set_setting(&state.conn(), "ai_files", "on").unwrap();
    let (other, _) = knowing().await;
    assert!(!choose(&state, server(&other, "k")).await.unwrap().error.is_some());
    run_out(&state).await;
    assert!(status(&state).await.unwrap().files_agreed);
    db::set_setting(&state.conn(), "ai_files", "off").unwrap();
    index(&state, server(&address, "k")).await;
    assert!(!status(&state).await.unwrap().files_agreed);
}

#[tokio::test]
async fn a_model_on_this_computer_reads_attached_files_whatever_the_setting() {
    let state = trial::state(mailbox(CATS), "own-files");
    index(&state, local("basic")).await;
    attach(&state.conn(), 2, "A kitten in a file.");
    run_out(&state).await;
    look_up(&state, "cat", true).await.unwrap();
    let near = near(&state.conn(), "cat", &AskFilter::default()).unwrap();
    assert_eq!(near.ids[..2], [2, 1]);
    assert!(!near.passages.contains_key(&2), "the passage stands in the file, not in the message");
}

#[tokio::test]
async fn the_estimate_counts_attached_files_only_while_the_ai_may_read_them() {
    let state = trial::state(mailbox(CATS), "estimate");
    let mail = estimate(&state).await.unwrap();
    assert!(mail.messages == 3 && mail.tokens > 0);
    attach(&state.conn(), 2, &"A long list of cats. ".repeat(500));
    assert_eq!(estimate(&state).await.unwrap(), mail);
    db::set_setting(&state.conn(), "ai_files", "on").unwrap();
    let both = estimate(&state).await.unwrap();
    assert_eq!(both.messages, 3);
    assert!(both.tokens > mail.tokens + 2_500, "{both:?}");
}

#[tokio::test]
async fn a_server_that_asks_to_wait_pauses_and_one_that_refuses_stops() {
    for (answer, state_, said, asked) in [
        ("429 Too Many Requests", "paused", "127.0.0.1 asks to wait. Indexing goes on later.", "127.0.0.1 asks to wait"),
        ("401 Unauthorized", "failed", "127.0.0.1 refused the key.", "127.0.0.1 refused the key"),
        ("402 Payment Required", "failed", "", ""),
    ] {
        let (address, got) = listen(move |number, texts| if number == 0 { ("200 OK".into(), vectors(texts)) } else { (answer.into(), "sk-secret".into()) }).await;
        let state = trial::state(mailbox(CATS), "busy");
        index(&state, server(&address, "sk-secret")).await;
        add(&state.conn(), 4, "A private kitten.", 10);
        run_out(&state).await;
        let (stands, why) = now(&state).await;
        assert_eq!(stands, state_);
        let why = why.unwrap();
        assert!(said.is_empty() || why == said, "{why}");
        // The words still answer; the reason is told, without a secret.
        let sent = got.heads().len();
        assert!(found(&state, "Where is sk-mine?").await.is_empty());
        let told = failed(&state, "Where is sk-mine?").unwrap();
        assert!(asked.is_empty() || told == asked, "{told}");
        assert!(!told.contains("sk-") && !told.ends_with('.') && !why.contains("sk-"));
        // A busy server is asked the question once; one that refuses is left alone.
        assert_eq!(got.heads().len() - sent, usize::from(state_ == "paused"));
        // Anything the user does starts it again.
        assert_eq!(on(&state).await.unwrap().state, "indexing");
    }
}
