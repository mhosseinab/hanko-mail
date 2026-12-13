//! The questions Ask Hanko has to answer to the point, on a mailbox full of mail that looks nearly
//! right: which message goes to the model first, and whether the figures asked for go with it.

use rusqlite::Connection;

use super::answer::Answer;
use super::evaluation::{add, ask, attach, empty, words, Mail, KATY, LENA, OMAR};
use super::fake_model::{line, model, Got, Says};
use super::prompts::{Operation, Prepared, SearchPlan};
use super::run;
use super::select::search;
use crate::db;
use crate::state::AppState;

/// The mail with the finance report of the third quarter of 2026, and the one of the year before.
const REPORT: i64 = 500;
const LAST_YEAR: i64 = 400;
const FIND: &str = "find the Q3 finance report";
pub(super) const REVENUE: &str = "what was revenue in the Q3 finance report";

pub(super) fn mail(conn: &Connection, id: i64, day: &str, from: (&str, &str), subject: &str, body: &str) {
    add(conn, Mail { id, thread: &format!("t{id}"), day, from, to: "Katy Reid", subject, body, folder: 10 });
}

/// The report is in a file of four long pages, with the revenue on the last one.
fn report(conn: &Connection, id: i64, name: &str, year: &str, revenue: &str) {
    let page = |text: &str| format!("{text}\n{}", "Costs by department are in the table. ".repeat(50));
    attach(conn, id, name, Some(1), &page(&format!("Finance report, third quarter of {year}")));
    attach(conn, id, name, Some(2), &page("Headcount"));
    attach(conn, id, name, Some(3), &page("Cash"));
    attach(conn, id, name, Some(4), &format!("Results\nRevenue came to {revenue}."));
}

pub(super) fn mailbox(files: bool) -> Connection {
    let conn = empty();
    // Mail with one of the words, over and over, and newer than the report.
    for n in 0..40 {
        let day = format!("2026-12-{:02}", 1 + n % 10);
        mail(&conn, 1 + n, &day, OMAR, "Report report", "The report. A report on the report of finance.");
        mail(&conn, 101 + n, &day, LENA, "Finance", "Finance and revenue, revenue, revenue.");
    }
    // Answers about the report, which name it and do not hold it.
    for n in 0..12 {
        mail(&conn, 201 + n, "2026-11-20", OMAR, "Re: Q3 finance report", "Thanks for the Q3 finance report!");
    }
    mail(&conn, 301, "2026-07-10", LENA, "Q2 finance report", "The Q2 finance report is attached.");
    attach(&conn, 301, "Q2-finance-report.pdf", Some(1), "Finance report, second quarter of 2026. Revenue came to 1,111,000 francs.");
    mail(&conn, 302, "2026-10-02", LENA, "Q3 travel report", "The travel report of Q3 is attached.");
    attach(&conn, 302, "Q3-travel-report.pdf", Some(1), "Travel report, Q3 2026. Travel came to 2,222 francs.");
    mail(&conn, LAST_YEAR, "2025-10-14", LENA, "Q3 finance report", "The Q3 finance report is attached. The plan for 2026 follows.");
    report(&conn, LAST_YEAR, "Q3-finance-report.pdf", "2025", "3,333,000 francs");
    mail(&conn, REPORT, "2026-10-14", LENA, "Q3 finance report", "The Q3 finance report is attached.");
    report(&conn, REPORT, "Q3-2026-finance-report.pdf", "2026", "4,250,000 francs");
    mail(&conn, 501, "2026-12-11", KATY, "Did you find it?", "Did you find the Q3 finance report? I still look for the revenue.");
    if files {
        db::set_setting(&conn, "ai_files", "on").unwrap();
    }
    conn
}

/// The plans that models make of the same question: with the quarter or without it among the
/// words, as the days it lasted, in synonyms, or with nothing at all.
fn plans(operation: Operation) -> Vec<SearchPlan> {
    let plan = |list: &[&str], after: &str, before: &str| SearchPlan { operation, words: words(list), after: after.into(), before: before.into(), ..Default::default() };
    vec![
        plan(&["Q3", "finance", "report"], "", ""),
        plan(&["finance", "report", "revenue", "Finanzbericht", "Umsatz"], "", ""),
        plan(&["finance", "report"], "2026-07-01", "2026-09-30"),
        plan(&["Q3 finance report"], "", ""),
        plan(&[], "", ""),
        plan(&[], "2026-07-01", "2026-09-30"),
    ]
}

fn asked(conn: &Connection, question: &str, plan: &SearchPlan) -> Prepared {
    ask(conn, question, plan)
}

#[test]
fn the_figure_on_the_last_page_of_the_report_goes_to_the_model_first() {
    let conn = mailbox(true);
    for question in [FIND, REVENUE, "Q3 finance report", "what was the turnover in the Q3 finance report", "what was revenue in Q3?", "What does the finance report of the third quarter say about revenue?"] {
        for plan in plans(Operation::Answer) {
            let asked = asked(&conn, question, &plan);
            assert_eq!(asked.sources[0].id, REPORT, "{question} {plan:?}");
            let first = asked.user.split("\n\n---\n\n").next().unwrap();
            assert!(first.contains("Revenue came to 4,250,000 francs"), "{question} {plan:?}: {first}");
            assert_eq!((asked.sources[0].file.as_deref(), asked.sources.len()), (Some("Q3-2026-finance-report.pdf"), 6));
        }
    }
}

#[test]
fn another_year_that_is_named_is_the_one_that_is_found() {
    let conn = mailbox(true);
    for question in ["what was revenue in the Q3 2025 finance report", "revenue in the finance report Q3'25", "Umsatz im Finance Report, 3. Quartal 2025"] {
        let plan = SearchPlan { words: words(&["finance", "report", "revenue"]), after: "2025-07-01".into(), before: "2025-09-30".into(), ..Default::default() };
        let asked = asked(&conn, question, &plan);
        assert_eq!(asked.sources[0].id, LAST_YEAR, "{question}");
        assert!(asked.user.contains("3,333,000"), "{question}");
    }
    // Only an older one is there: that is the latest.
    conn.execute_batch("DELETE FROM messages WHERE date > unixepoch('2026-01-01'); DELETE FROM search_index WHERE rowid <> 400; DELETE FROM file_index WHERE rowid >> 20 <> 400").unwrap();
    assert_eq!(asked(&conn, FIND, &plans(Operation::Answer)[0]).sources[0].id, LAST_YEAR);
}

#[test]
fn while_files_are_kept_here_the_report_is_still_the_first_source() {
    let conn = mailbox(false);
    for plan in plans(Operation::Answer) {
        let asked = asked(&conn, REVENUE, &plan);
        assert_eq!(asked.sources[0].id, REPORT, "{plan:?}");
        assert!(!asked.user.contains("Revenue came") && !asked.user.contains("attached file"));
    }
}

#[test]
fn a_list_and_the_latest_give_the_report_itself() {
    let conn = mailbox(false);
    for operation in [Operation::List, Operation::Latest] {
        for plan in plans(operation) {
            let found = search(&conn, "show me the Q3 finance report", &plan).unwrap();
            let ids: Vec<i64> = found.messages.iter().map(|m| m.id).collect();
            assert_eq!(ids[0], REPORT, "{plan:?}");
            if operation == Operation::Latest {
                assert_eq!(ids, [REPORT], "{plan:?}");
            }
            // Neither the report of another quarter nor another report of this one.
            assert!(ids.iter().all(|id| [REPORT, LAST_YEAR, 501].contains(id) || (201..=212).contains(id)), "{ids:?}");
        }
    }
}

#[test]
fn a_report_that_names_its_months_is_found_by_its_quarter() {
    let conn = mailbox(true);
    conn.execute_batch("DELETE FROM messages WHERE id IN (500); DELETE FROM search_index WHERE rowid IN (500); DELETE FROM file_index WHERE rowid >> 20 = 500").unwrap();
    conn.execute_batch("DELETE FROM file_text WHERE id >> 20 = 500; DELETE FROM attachments WHERE message_id = 500").unwrap();
    mail(&conn, 600, "2026-10-15", LENA, "Finance report July - September 2026", "See the file.");
    attach(&conn, 600, "results.pdf", Some(1), "Revenue came to 5,550,000 francs.");
    let asked = asked(&conn, REVENUE, &plans(Operation::Answer)[0]);
    assert_eq!(asked.sources[0].id, 600);
    assert!(asked.user.contains("5,550,000"));
}

#[test]
fn a_question_without_the_year_is_answered_for_the_latest_and_says_so() {
    let conn = mailbox(true);
    let plan = &plans(Operation::Answer)[0];
    let note = "The question names no year";
    assert!(asked(&conn, REVENUE, plan).user.contains(note));
    for question in ["what was revenue in the Q3 2025 finance report", "where is the finance report"] {
        assert!(!asked(&conn, question, &SearchPlan::default()).user.contains(note), "{question}");
    }
}

/// Mail that all fits the question; only the oldest says what is asked.
fn contracts(count: i64, settings: &[(&str, &str)]) -> AppState {
    let conn = empty();
    for n in 0..count {
        let body = if n == 0 { "The heating contract costs 480 francs a month." } else { "About the heating contract." };
        mail(&conn, 1 + n, &format!("2026-{:02}-{:02}", 1 + n / 25, 1 + n % 25), LENA, "Heating contract", body);
    }
    for (key, value) in settings {
        db::set_setting(&conn, key, value).unwrap();
    }
    AppState::new(conn)
}

const FEE: &str = "what do we pay for the heating contract";
const UNSEEN: &[(&str, &str)] = &[("ai_preview", "off")];

fn reads(text: &str) -> Says {
    Says::Text(match text.contains("480 francs") {
        true => r#"{"text": "480 francs a month. [6]", "quotes": [{"source": 6, "quote": "costs 480 francs a month"}, {"source": 2, "quote": "costs 480 francs a month"}]}"#.into(),
        false => r#"{"text": "The mail does not say.", "quotes": []}"#.into(),
    })
}

async fn answered(state: &AppState, operation: Operation, says: impl Fn(usize, &str) -> Says + Send + Sync + 'static) -> (Answer, Got) {
    let (server, got) = model(says).await;
    let plan = SearchPlan { operation, ..Default::default() };
    let (prepared, rest) = run::first((&state.db).into(), FEE, &plan).unwrap();
    (run::answer_and_count(&line(state, &server, "t"), prepared, rest).await.unwrap(), got)
}

#[tokio::test]
async fn what_the_first_messages_do_not_say_is_looked_for_in_the_next() {
    let state = contracts(18, UNSEEN);
    let (answer, got) = answered(&state, Operation::Answer, |_, text| reads(text)).await;
    assert_eq!((answer.text.as_str(), answer.checks[0].confirmed), ("480 francs a month. [6]", true));
    assert_eq!((answer.sources[5].message.id, answer.sources.len()), (1, 6));
    assert_eq!((answer.read, answer.matching, answer.requests), (18, 18, 3));
    // Each message went once, and nobody by name.
    assert_eq!(got.texts().iter().map(|text| text.matches("Subject:").count()).sum::<usize>(), 18);
    assert!(got.texts().iter().all(|text| !text.contains("Lena")));
}

#[tokio::test]
async fn it_stops_looking_after_a_few_requests_and_keeps_the_first_answer() {
    let state = contracts(60, UNSEEN);
    let (answer, _) = answered(&state, Operation::Answer, |n, _| Says::Text(format!(r#"{{"text": "Nothing in part {n}.", "quotes": []}}"#))).await;
    assert_eq!((answer.text.as_str(), answer.read, answer.matching, answer.requests), ("Nothing in part 0.", 30, 60, 5));
}

#[tokio::test]
async fn nothing_goes_that_the_user_wants_to_see_first() {
    for settings in [&[][..], &[("ai_preview", "on")], &[("ai_preview", "off"), ("ai_read_more", "off")]] {
        let state = contracts(18, settings);
        let (answer, _) = answered(&state, Operation::Answer, |_, text| reads(text)).await;
        assert_eq!((answer.read, answer.matching, answer.requests), (6, 18, 1), "{settings:?}");
    }
}

#[tokio::test]
async fn an_answer_with_a_source_and_a_table_take_one_request() {
    let state = contracts(18, UNSEEN);
    let (answer, _) = answered(&state, Operation::Answer, |_, _| Says::Text(r#"{"text": "A contract. [1]", "quotes": []}"#.into())).await;
    assert_eq!((answer.read, answer.requests), (6, 1));
    let (answer, _) = answered(&state, Operation::Extract, |_, _| Says::Text(r#"{"rows": []}"#.into())).await;
    assert_eq!((answer.read, answer.requests), (6, 1));
}

#[tokio::test]
async fn when_the_next_request_fails_the_first_answer_stays_with_the_reason() {
    let state = contracts(18, UNSEEN);
    let (answer, _) = answered(&state, Operation::Answer, |n, text| if n == 1 { Says::Fails("too busy") } else { reads(text) }).await;
    assert_eq!((answer.text.as_str(), answer.read), ("The mail does not say.", 6));
    assert!(answer.incomplete.unwrap().contains("too busy"));
}
