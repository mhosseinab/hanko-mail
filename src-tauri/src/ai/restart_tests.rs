//! Reopen a SQLCipher-backed mailbox in a fresh AppState, with no in-memory shelf.
use crate::{state::AppState, store, sync::Silent};
use super::evaluation::{add, Mail, LENA};
use super::fake_model::{line, model, Says};
use super::question::{ask, Question};
use serde_json::json;

#[tokio::test]
async fn encrypted_progress_survives_exit_during_a_request() {
    let path = std::env::temp_dir().join(format!("hanko-resume-{}.db", std::process::id()));
    let key = "a1".repeat(32);
    let open = || AppState::new(store::open(&path, &key).unwrap());
    let state = open();
    state.conn().execute_batch("INSERT INTO accounts (id, address, display_name, kind) VALUES (1,'katy@example.com','Katy','imap');
        INSERT INTO folders (id,account_id,path,name,role) VALUES (10,1,'INBOX','Inbox','inbox');
        INSERT INTO settings (key,value) VALUES ('ai_preview','off');").unwrap();
    let today = chrono::Local::now().date_naive().to_string();
    for id in 1..=24 {
        add(&state.conn(), Mail { id, thread: "bills", day: &today, from: LENA, to: "Katy Reid", subject: "Subscription", body: "Music monthly subscription paid EUR 4.00.", folder: 10 });
    }
    let (server, got) = model(|n, text| match n {
        0 => Says::Calls("recurring_costs", json!({"terms":[]})),
        2 => Says::Nothing,
        _ => {
            let rules = super::text::objects(text).into_iter().map(|r| {
                let id = &r["id"];
                json!({"plan":format!("Music {id}"),"ids":[id],"kind":"monthly","price":1})
            }).collect::<Vec<_>>();
            Says::Text(json!({"rules":rules}).to_string())
        }
    }).await;
    let q = || Question { question: "My monthly subscriptions?".into(), ..Question::default() };
    {
        let line = line(&state, &server, "run").persisting(true);
        tokio::select! {
            _ = got.until(|g| g.texts().len() == 3) => (),
            _ = ask(&line, q(), &Silent, None) => panic!("expected an interrupted read"),
        }
    }
    drop(state);
    assert!(!store::is_plain(&path));
    let state = open();
    let paused = super::resume::list(&state).await.unwrap();
    assert_eq!(paused.len(), 1);
    assert_eq!(paused[0].step.saved, Some(16));
    let line = line(&state, &server, "next").persisting(true);
    let result = ask(&line, q(), &Silent, Some("run".into())).await.unwrap();
    assert!(result.text.contains("EUR 96.00"));
    assert_eq!(got.texts()[2], got.texts()[3]);
    assert_eq!(got.texts().len(), 4);
    assert!(super::resume::list(&state).await.unwrap().is_empty());
    drop(line);
    drop(state);
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn plan_reuses_an_identical_completed_read_but_keeps_new_questions_separate() {
    let state = AppState::new(super::evaluation::mailbox());
    let (server, got) = model(|n, _| match n {
        0 | 2 => Says::Calls("collect", json!({"query":"SELECT id FROM mail WHERE id=1","fields":[{"name":"amount","kind":"number","about":"amount"}]})),
        1 => Says::Text(json!({"rows":[{"message":1,"amount":null}]}).to_string()),
        _ => Says::Text("Done.".into()),
    }).await;
    let q = Question { question: "Amount?".into(), ..Question::default() };
    ask(&line(&state, &server, "dedup"), q, &Silent, None).await.unwrap();
    assert_eq!(got.texts().len(), 4);
}

#[tokio::test]
async fn an_explicitly_small_window_splits_a_batch_before_the_model_rejects_it() {
    let state = AppState::new(super::evaluation::empty());
    let body = "Generic message. ".repeat(100);
    for id in 1..=4 {
        add(&state.conn(), Mail { id, thread: "bills", day: "2026-07-01", from: LENA, to: "Katy Reid", subject: "Subscription", body: &body, folder: 10 });
    }
    let (server, got) = model(|n, text| match n {
        0 => Says::Calls("collect", json!({"query":"SELECT id FROM mail","fields":[{"name":"amount","kind":"number","about":"amount"}]})),
        _ if text.starts_with('{') => {
            let rows = super::text::objects(text).into_iter().map(|r| json!({"message":r["message"],"amount":null})).collect::<Vec<_>>();
            Says::Text(json!({"rows":rows}).to_string())
        }
        _ => Says::Text("Done.".into()),
    }).await;
    let mut line = line(&state, &server, "tiny");
    line.config.model = "local-4k".into();
    let q = Question { question: "How much?".into(), ..Question::default() };
    ask(&line, q, &Silent, None).await.unwrap();
    let texts = got.texts();
    let sizes = texts.iter().filter(|s| s.starts_with('{')).map(|s| s.len()).collect::<Vec<_>>();
    assert!(sizes.len() > 1 && sizes.into_iter().all(|n| n < 6144));
}

#[tokio::test]
async fn financial_restart_restores_verified_gross_and_does_not_read_the_attachment_twice() {
    let state = super::tools::financial_tests::records();
    crate::db::set_setting(&state.conn(), "ai_files", "on").unwrap();
    let (server, got) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"start":"2026-07-01","end":"2026-09-30","basis":"invoice"})),
        1 => Says::Text(json!({"rows":[{"message":4,"flow":"expense","category":"Office","date":"2026-09-30","gross":"EUR 300.00"}]}).to_string()),
        2 => Says::Fails("busy"),
        _ => Says::Text(json!({"rows":[{"message":9,"flow":"expense","category":"Office","date":"2026-09-28","gross":"EUR 40.00"}]}).to_string()),
    }).await;
    let q = || Question { question: "Q3 invoices".into(), ..Question::default() };
    assert!(ask(&line(&state, &server, "q").persisting(true), q(), &Silent, None).await.is_err());
    state.ai_calls.paused.discard("q");
    let result = ask(&line(&state, &server, "r").persisting(true), q(), &Silent, Some("q".into())).await.unwrap();
    assert!(result.text.contains("Expenses EUR 340.00"));
    assert_eq!(got.texts().len(), 4);
    assert_eq!(got.texts()[2], got.texts()[3]);
}

#[tokio::test]
async fn a_restored_collection_keeps_its_verified_table_after_the_model_fails() {
    let state = AppState::new(super::evaluation::mailbox());
    let (server, got) = model(|n, _| match n {
        0 => Says::Calls("collect", json!({"query":"SELECT id FROM mail WHERE id=3","fields":[{"name":"amount","kind":"number","about":"amount"}]})),
        1 => Says::Text(json!({"rows":[{"message":3,"amount":45}]}).to_string()),
        2 => Says::Fails("busy"),
        3 => Says::Calls("sql", json!({"query":"SELECT sum(amount) FROM collected_1"})),
        _ => Says::Text("The total is 45 francs.".into()),
    }).await;
    let q = || Question { question: "Amount?".into(), ..Question::default() };
    assert!(ask(&line(&state, &server, "first").persisting(true), q(), &Silent, None).await.is_err());
    state.ai_calls.paused.discard("first");
    let answer = ask(&line(&state, &server, "again").persisting(true), q(), &Silent, Some("first".into())).await.unwrap();
    assert!(answer.unproven.is_empty() && answer.incomplete.is_none());
    assert_eq!(got.texts().len(),5);
    assert!(got.texts()[3].contains("collected_1"));
}

#[test]
fn removing_an_account_discards_its_recoverable_work() {
    let mut conn = super::evaluation::empty();
    crate::db::checkpoints::save(&mut conn, "run", &[], &[]).unwrap();
    crate::db::delete_account(&conn, 1).unwrap();
    assert!(crate::db::checkpoints::list(&mut conn).unwrap().is_empty());
}

#[tokio::test]
async fn learns_a_smaller_window_from_the_server_across_attempts() {
    let state = AppState::new(super::evaluation::empty());
    let (server, _) = model(|_, _| Says::Refuses("This model's maximum context length is 4096 tokens. You requested 6500 tokens.")).await;
    let first = line(&state, &server, "small");
    let _ = ask(&first, Question { question: "Amount?".into(), ..Question::default() }, &Silent, None).await;
    let next = line(&state, &server, "later");
    next.restore(first.tally());
    assert!(next.input_budget("") < 6144);
}

#[tokio::test]
async fn resuming_a_failed_request_reduces_the_batch_instead_of_repeating_it() {
    let state = AppState::new(super::evaluation::empty());
    let today = chrono::Local::now().date_naive().to_string();
    for id in 1..=32 {
        add(&state.conn(), Mail { id, thread: "bills", day: &today, from: LENA, to: "Katy Reid", subject: "Subscription", body: "Music monthly subscription paid EUR 4.00.", folder: 10 });
    }
    let (server, got) = model(|n, text| match n {
        0 => Says::Calls("recurring_costs", json!({"terms":[]})),
        2 => Says::Fails("busy"),
        _ => {
            let rules = super::text::objects(text).into_iter().map(|r| {
                let id = &r["id"];
                json!({"plan":format!("Music {id}"),"ids":[id],"kind":"monthly","price":1})
            }).collect::<Vec<_>>();
            Says::Text(json!({"rules":rules}).to_string())
        }
    }).await;
    let q = || Question { question: "Monthly subscriptions?".into(), ..Question::default() };
    assert!(ask(&line(&state, &server, "q").persisting(true), q(), &Silent, None).await.is_err());
    let result = ask(&line(&state, &server, "r").persisting(true), q(), &Silent, Some("q".into())).await.unwrap();
    let prompts = got.texts();
    assert!(prompts[3].len() < prompts[2].len());
    assert!(result.text.contains("EUR 128.00"));
}
