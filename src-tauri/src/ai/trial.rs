//! A trial of Ask Hanko on the model the user has set up, with made-up mail only. It is run by
//! hand, since it costs requests: HANKOMAIL_TRIAL_DB names the app's database, of which nothing
//! but the address and the name of the model is read. Without --release a query has less time than
//! in the app, and the model has to do without what it asked for.
//!
//! HANKOMAIL_TRIAL_DB=… cargo test --release --lib -- --ignored --nocapture ai::trial

use rusqlite::{config::DbConfig, Connection};

use super::benchmark::{self, mail, REVENUE};
use super::evaluation::{empty, KATY, OMAR};
use super::question::answer;
use super::run::Line;
use super::service::Config;
use super::tools::offered;
use crate::db;
use crate::state::AppState;
use crate::sync::Silent;

const PAID: &str = "How many invoices have I paid to Brightwater Energy?";
/// Of the invoices below, the ones that were never paid and the ones that were cancelled.
const INVOICES: i64 = 260;
const UNPAID: i64 = 19;
const CANCELLED: i64 = 4;
const SPENT: &str = "How much have I paid to Brightwater Energy in 2024?";

/// What the invoice with this place in the list is over, in hundredths of a franc.
fn amount(n: i64) -> i64 {
    (60 + n * 7 % 90) * 100 + n * 13 % 100
}

fn francs(amount: i64) -> String {
    format!("{}.{:02}", amount / 100, amount % 100)
}

fn is_paid(n: i64) -> bool {
    n % 11 != 5 || n / 11 >= UNPAID + CANCELLED
}

/// The number of a message in the database: in no order, so that it gives nothing away.
fn shuffled(id: i64) -> i64 {
    1 + id * 7919 % 10007
}

fn after(days: i64) -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2022, 1, 3).unwrap() + chrono::Duration::days(days)
}

/// What was paid in 2024, by the days of the confirmations.
fn spent() -> i64 {
    (0..INVOICES).filter(|n| is_paid(*n) && after(n * 6 + 12).format("%Y").to_string() == "2024").map(amount).sum()
}

/// Years of invoices of one company, with mail around them that is not a payment or not of that company.
pub(super) fn invoices() -> Connection {
    let conn = empty();
    let energy = ("Brightwater Energy", "billing@brightwater.example");
    let telecom = ("Northgate Telecom", "billing@northgate.example");
    let day = |days: i64| after(days).to_string();
    let mail = |conn: &Connection, id, day: &str, from, subject: &str, body: &str| mail(conn, shuffled(id), day, from, subject, body);
    for n in 0..INVOICES {
        let (number, amount, sent) = (2001 + n, format!("{} francs", francs(amount(n))), n * 6);
        mail(&conn, 1000 + n, &day(sent), energy, &format!("Invoice BW-{number}"), &format!("Your invoice BW-{number} over {amount} is ready. Please pay within 30 days."));
        // Every eleventh is neither paid nor forgotten: 19 stay open and 4 are cancelled.
        if !is_paid(n) {
            if n / 11 < CANCELLED {
                mail(&conn, 2000 + n, &day(sent + 9), energy, &format!("Invoice BW-{number} is cancelled"), "This invoice was sent by mistake. You do not have to pay it.");
            } else {
                mail(&conn, 2000 + n, &day(sent + 35), energy, &format!("Reminder: invoice BW-{number}"), &format!("We have not received your payment of {amount} yet."));
            }
            continue;
        }
        let (subject, body) = match n % 3 {
            0 => (format!("Payment received: invoice BW-{number}"), format!("Thank you. Your payment of {amount} has arrived.")),
            1 => (format!("Receipt for BW-{number}"), format!("We confirm that {amount} was paid.")),
            _ => (format!("Zahlungseingang zu Rechnung BW-{number}"), format!("Vielen Dank, wir haben {amount} erhalten.")),
        };
        mail(&conn, 3000 + n, &day(sent + 12), energy, &subject, &body);
        if n % 29 == 0 {
            mail(&conn, 4000 + n, &day(sent + 13), energy, &format!("Copy: {subject}"), &body);
        }
        if n % 17 == 0 {
            mail(&conn, 5000 + n, &day(sent + 11), energy, &format!("Reminder: invoice BW-{number}"), &format!("We have not received your payment of {amount} yet."));
        }
    }
    for n in 0..120 {
        mail(&conn, 6000 + n, &day(n * 12), telecom, &format!("Payment received: invoice NG-{}", 700 + n), "Thank you. Your payment has arrived.");
    }
    for n in 0..30 {
        mail(&conn, 7000 + n, &day(n * 40), energy, "Our offer for your next contract", "Pay less for every invoice: see our offer.");
    }
    mail(&conn, 8000, &day(900), OMAR, "Brightwater Energy", "Have you paid the invoice of Brightwater Energy?");
    mail(&conn, 8001, &day(901), KATY, "Re: Brightwater Energy", "Yes, I paid the invoice yesterday.");
    db::set_setting(&conn, "ai_files", "on").unwrap();
    conn
}

#[test]
fn no_simple_search_counts_the_invoices_that_were_paid() {
    let conn = invoices();
    let count = |sql: &str| conn.query_row(&format!("SELECT count(*) FROM messages WHERE {sql}"), [], |row| row.get::<_, i64>(0)).unwrap();
    let paid = INVOICES - UNPAID - CANCELLED;
    assert_eq!((0..INVOICES).filter(|n| is_paid(*n)).count() as i64, paid);
    let confirmations = (0..INVOICES).map(|n| shuffled(3000 + n).to_string()).collect::<Vec<_>>().join(", ");
    assert_eq!(count(&format!("id IN ({confirmations})")), paid);
    for wrong in [
        "subject LIKE '%invoice%'",
        "subject LIKE 'Invoice BW-%'",
        "from_name = 'Brightwater Energy'",
        "from_name = 'Brightwater Energy' AND subject LIKE '%payment received%'",
        "from_name = 'Brightwater Energy' AND (subject LIKE '%payment%' OR subject LIKE '%receipt%')",
    ] {
        assert_ne!(count(wrong), paid, "{wrong}");
    }
}

/// The path that the environment gives.
fn given(name: &str) -> std::path::PathBuf {
    std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")).into()
}

fn the_users_server() -> Config {
    let path = &given("HANKOMAIL_TRIAL_DB");
    assert!(path.exists(), "there is no such database");
    let conn = crate::store::open_reader(path, &crate::sessions::database_key(path).unwrap()).unwrap();
    // Closing it must not write either.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true).unwrap();
    let config = Config::load(&conn).unwrap();
    assert!(config.complete(), "AI is not set up");
    config
}

/// How often each tool was called, read from the whole conversation.
fn called(sent: &str) -> String {
    let times = |tool: &super::agent::Tool| sent.lines().filter(|line| line.starts_with(&format!("{} {{", tool.name))).count();
    offered(true).iter().map(|tool| format!("{} {}", tool.name, times(tool))).collect::<Vec<_>>().join(", ")
}

/// Asks it three times, shows what went back and forth, and gives the answers without a figure.
async fn ask(mailbox: fn() -> Connection, question: &str, figures: &[&str]) -> Vec<String> {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let mut wrong = Vec::new();
    for round in 1..=3 {
        let state = AppState::new(mailbox());
        let config = tokio::task::spawn_blocking(the_users_server).await.unwrap();
        let key = config.key().await.unwrap_or_else(|error| panic!("{}", error.0));
        println!("\n===== {question} ({round}, {})", config.model);
        let started = std::time::Instant::now();
        let said = answer(&Line::new(&state, state.ai_calls.start(None), config, key), question, &Silent).await;
        let said = said.map_or_else(|error| format!("ERROR {}", error.0), |(text, _)| text);
        let (requests, sent) = state
            .conn()
            .query_row("SELECT count(*), (SELECT sent_text FROM ai_requests ORDER BY id DESC LIMIT 1) FROM ai_requests", [], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?)))
            .unwrap();
        let sent = sent.unwrap_or_default();
        println!("{sent}\n----- {requests} requests, {} s, {}\n{said}", started.elapsed().as_secs(), called(&sent));
        if !figures.iter().any(|figure| said.contains(figure)) {
            wrong.push(said);
        }
    }
    wrong
}

#[tokio::test]
#[ignore = "sends made-up mail to the model the user has set up"]
async fn the_revenue_is_read_from_the_report() {
    let wrong = ask(|| benchmark::mailbox(true), REVENUE, &["4,250,000", "4.25 million"]).await;
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test]
#[ignore = "sends made-up mail to the model the user has set up"]
async fn the_paid_invoices_are_counted() {
    let wrong = ask(invoices, PAID, &[&(INVOICES - UNPAID - CANCELLED).to_string()]).await;
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test]
#[ignore = "sends made-up mail to the model the user has set up"]
async fn the_amounts_paid_in_a_year_are_read_and_added_up() {
    let plain = francs(spent());
    let (thousands, rest) = plain.split_at(plain.len() - 6);
    let wrong = ask(invoices, SPENT, &[&plain, &format!("{thousands},{rest}"), &format!("{thousands}'{rest}"), &format!("{thousands}’{rest}")]).await;
    assert!(wrong.is_empty(), "expected {plain}: {wrong:#?}");
}

/// On the user's own mail, in a copy of the app's database that the caller has made, named by
/// HANKOMAIL_TRIAL_COPY: it is written to. HANKOMAIL_TRIAL_ASK holds a question in each line.
/// What is printed holds answers about real mail: it is for the user's eyes only.
#[tokio::test]
#[ignore = "sends the user's own mail, masked, to the model the user has set up"]
async fn questions_about_the_users_own_mail() {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let (path, questions) = (given("HANKOMAIL_TRIAL_COPY"), std::env::var("HANKOMAIL_TRIAL_ASK").unwrap());
    let open = move || {
        assert!(path.exists(), "there is no such copy");
        let key = crate::sessions::database_key(&path).unwrap();
        let conn = crate::store::open(&path, &key).unwrap();
        AppState::with_reader(conn, crate::store::open_reader(&path, &key).unwrap())
    };
    let state = tokio::task::spawn_blocking(open).await.unwrap();
    for question in questions.lines() {
        let line = Line::open(&state, state.ai_calls.start(None)).await.unwrap_or_else(|error| panic!("{}", error.0));
        let before = state.conn().query_row("SELECT ifnull(max(id), 0) FROM ai_requests", [], |row| row.get::<_, i64>(0)).unwrap();
        let started = std::time::Instant::now();
        let said = answer(&line, question, &Silent).await.map_or_else(|error| format!("ERROR {}", error.0), |(text, held)| format!("{text}\n({held} held back)"));
        let sent = state
            .conn()
            .prepare("SELECT ifnull(sent_text, '') FROM ai_requests WHERE id > ?1 ORDER BY id")
            .and_then(|mut rows| rows.query_map([before], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>())
            .unwrap();
        println!("\n===== {question}\n----- {} requests, {} s", sent.len(), started.elapsed().as_secs());
        println!("letters: {}", sent.iter().map(|sent| sent.chars().count().to_string()).collect::<Vec<_>>().join(" + "));
        let calls = |sent: &String| sent.lines().filter(|line| offered(true).iter().any(|tool| line.starts_with(&format!("{} {{", tool.name)))).map(String::from).collect::<Vec<_>>();
        println!("{}\n{said}", sent.last().map(calls).unwrap_or_default().join("\n"));
    }
}
