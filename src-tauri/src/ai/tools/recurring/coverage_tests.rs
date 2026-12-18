use super::*;
use crate::ai::evaluation::{add, empty, Mail, LENA};
use crate::ai::fake_model::{line, model, Says};
use crate::ai::question::{answer, Question};
use crate::state::AppState;
use crate::sync::Silent;

fn mailbox(count: i64) -> AppState {
    let conn = empty();
    let today = Local::now().date_naive().to_string();
    for id in 1..=count {
        let body = format!("Music {id} monthly subscription paid EUR 4.00.");
        add(&conn, Mail { id, thread: "bills", day: &today, from: LENA, to: "Katy Reid", subject: "Receipt", body: &body, folder: 10 });
    }
    AppState::new(conn)
}

fn question() -> Question {
    Question { question: "How much are my monthly subscriptions?".into(), ..Question::default() }
}

#[tokio::test]
async fn verifies_every_skipped_receipt_even_when_they_span_several_batches() {
    let state = mailbox(20);
    let (server, got) = model(|n, text| match n {
        0 => Says::Calls("recurring_costs", json!({"terms":[]})),
        1 | 2 => Says::Text(json!({"rules":[]}).to_string()),
        _ => {
            let rules = objects(text).into_iter().map(|row| {
                let id = &row["id"];
                json!({"plan":format!("Music {id}"),"ids":[id],"kind":"monthly","price":1})
            }).collect::<Vec<_>>();
            Says::Text(json!({"rules":rules}).to_string())
        }
    }).await;
    let report = answer(&line(&state, &server, "q"), question(), &Silent).await.unwrap();
    assert!(report.incomplete.is_none());
    assert!(report.text.contains("EUR 80.00"));
    assert_eq!(report.sources.len(), 20);
    assert_eq!(got.texts().len(), 5);
}

#[tokio::test]
async fn an_unresolved_receipt_is_linked_for_review_and_never_added_to_the_subtotal() {
    let state = mailbox(2);
    let (server, got) = model(|n, _| match n {
        0 => Says::Calls("recurring_costs", json!({"terms":[]})),
        1 => Says::Text(json!({"rules":[{"ids":[1],"plan":"Music","kind":"monthly","price":1}],"ignore":[2]}).to_string()),
        _ => Says::Text(json!({"rules":[],"ignore":[2]}).to_string()),
    }).await;
    let report = answer(&line(&state, &server, "q"), question(), &Silent).await.unwrap();
    assert!(report.incomplete.as_deref().is_some_and(|why| why.contains("1 message")));
    assert!(report.sources.iter().any(|source| source.id == 2));
    assert!(report.text.contains("EUR 4.00") && !report.text.contains("EUR 8.00"));
    assert_eq!(got.texts().len(), 3);
}

#[tokio::test]
async fn a_status_notice_without_a_price_gets_a_constrained_retry_and_can_cancel_an_earlier_payment() {
    let state = mailbox(1);
    let today = Local::now().date_naive().to_string();
    add(&state.conn(), Mail { id: 2, thread: "bills", day: &today, from: LENA, to: "Katy Reid", subject: "Subscription", body: "Music subscription cancelled.", folder: 10 });
    let (server, got) = model(|n, _| match n {
        0 => Says::Calls("recurring_costs", json!({"terms":[]})),
        1 => Says::Text(json!({"rules":[{"ids":[1,2],"plan":"Music","kind":"monthly","price":1}]}).to_string()),
        _ => Says::Text(json!({"rules":[{"ids":[2],"plan":"Music","kind":"cancelled"}]}).to_string()),
    }).await;
    let report = answer(&line(&state, &server, "q"), question(), &Silent).await.unwrap();
    let prompts = got.texts();
    let retry = objects(&prompts[2]);
    assert_eq!(retry.len(), 1);
    assert_eq!(retry[0]["id"], 2);
    assert_eq!(retry[0].get("allowed_kinds"), Some(&json!(["cancelled","trial","copy"])));
    let requests = got.requests.lock().unwrap();
    assert_ne!(requests[1].0, requests[2].0);
    assert!(report.incomplete.is_none());
    assert!(!report.text.contains("EUR 4.00"));
}
