//! What a model can do with the mail on this computer while it works on a question: one file for
//! each tool. None of them changes mail, and all of them read through `db::Window`, which shows
//! only mail that may be sent. Names and other details are hidden in everything a tool gives back,
//! and put back in what the model asks for.

mod checkpoint;
mod collect;
mod financial;
#[cfg(test)]
pub(super) mod financial_tests;
mod open;
mod plan;
mod recurring;
mod resume;
mod saved;
mod remote;
mod sql;
mod skill;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rusqlite::{types, Connection};
use serde_json::Value;

use super::agent::Tool;
use super::answer::{Hidden, Step, Told};
use super::prompts::never_send;
use super::run::Line;
use crate::db::{Rows, Table, Window};
use crate::error::{Error, Result};
use crate::guard::Mask;
use crate::settings;
use crate::sync::Notifier;

/// The most letters one call gives back.
const MOST: usize = 24_000;

pub(super) const FINANCIAL: &str = "financial_report";
pub(super) const RECURRING: &str = "recurring_costs";

pub(super) const WITHOUT_LOOKING: &str = "The model answered without looking at your mail. If it does this every time, it cannot use tools: choose another model in Settings, AI.";

/// What the calls of one question share.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Desk {
    pub(super) mask: Mask,
    /// The messages that matched and were left out, because they may not be sent.
    pub(super) held: HashSet<i64>,
    /// Only masked excerpts are retained for the model. Check figures and
    /// source ids against complete results before their text is evicted.
    pub(super) evidence: super::figures::Evidence,
    pub(super) read: HashSet<i64>,
    last_sql: String,
    smaller: usize,
    pub(super) said: String,
    /// The parts of attached files that were opened, by their message.
    pub(super) opened: HashMap<i64, HashSet<i64>>,
    /// The only messages the question is about. None for all mail.
    within: Option<Vec<i64>>,
    /// A successful local lookup since the last download.
    looked: bool,
    /// Server searches that left gaps, by the words to use for a retry.
    #[serde(with = "saved::gaps")]
    incomplete: HashMap<Vec<String>, String>,
    /// Messages still missing usable results from collect, including interrupted batches.
    pub(super) uncollected: HashSet<i64>,
    /// What was collected for the question.
    tables: Vec<Table>,
    /// Only interactive questions can pause instead of returning partial results.
    pub(super) can_pause: bool,
    pending: Option<resume::Pending>,
    plan: plan::Plan,
    allowed: HashSet<(i64, [u8; 32])>,
    /// What the model does now.
    step: Step,
}

impl Desk {
    pub(super) fn new(mask: Mask, within: Option<Vec<i64>>) -> Desk {
        Desk { mask, within, ..Desk::default() }
    }

    pub(super) fn incomplete(&self) -> Option<String> {
        let mut reasons: BTreeSet<_> = self.incomplete.values().map(String::as_str).collect();
        if !self.uncollected.is_empty() {
            reasons.insert("Some messages could not be read in full or had missing or unverified results. Totals may be incomplete.");
        }
        if self.plan.oversized > 0 {
            reasons.insert("Some individual documents were too large for this model. Totals may be incomplete.");
        }
        if !reasons.is_empty() {
            return Some(reasons.into_iter().collect::<Vec<_>>().join(" "));
        }
        if self.step.n == 0 {
            return Some(WITHOUT_LOOKING.into());
        }
        (!self.looked).then(|| "The model did not successfully check your mail before answering.".into())
    }
}

/// The tools there are. `files`: whether the text of attached files may be sent.
pub(super) fn offered(files: bool) -> Vec<Tool> {
    vec![sql::tool(files), open::tool(files), remote::tool(), collect::tool(), recurring::tool(), financial::tool(), skill::tool()]
}

/// The tools at work on one question.
pub(super) struct Tools<'l> {
    line: &'l Line<'l>,
    scope: Option<&'l super::resume::Scope>,
    /// What the list of requests calls the question.
    subject: &'l str,
    /// Told of the mail that is fetched.
    notifier: &'l dyn Notifier,
    /// Whether the user looks at every request before it leaves.
    pub(super) review: bool,
    desk: Arc<Mutex<Desk>>,
}

impl<'l> Tools<'l> {
    pub(super) fn new(line: &'l Line<'l>, subject: &'l str, desk: Desk, notifier: &'l dyn Notifier, review: bool) -> Tools<'l> {
        Tools { line, subject, notifier, review, scope: None, desk: Arc::new(Mutex::new(desk)) }
    }

    pub(super) fn desk(&self) -> MutexGuard<'_, Desk> {
        at(&self.desk)
    }

    /// What the placeholders of the question stand for so far.
    pub(super) fn hidden(&self) -> Vec<Hidden> {
        Hidden::list(&self.desk().mask)
    }

    /// Changes what the model does now, and tells the interface.
    fn step(&self, change: impl FnOnce(&mut Step, &Mask)) {
        let mut desk = self.desk();
        let desk = &mut *desk;
        change(&mut desk.step, &desk.mask);
        self.line.tell(Told::Step(Step { token: self.line.stop.token.clone(), ..desk.step.clone() }));
    }

    /// Runs one call of the model. An error is a sentence for the model, which can then try again.
    pub(super) async fn call(&self, name: String, inputs: Value) -> Result<String> {
        let words = match name.as_str() {
            "sql" => sql::words(inputs["query"].as_str().unwrap_or_default()),
            "remote_search" => remote::words(&inputs),
            _ => String::new(),
        };
        let tool = if matches!(name.as_str(), RECURRING | FINANCIAL) { "collect".to_string() } else { name.clone() };
        let phase = Some(self.desk().begin(&tool));
        self.step(|step, mask| *step = Step { n: step.n + 1, tool, phase, about: mask.show(&words), ..Step::default() });
        let opens = (name == "open").then(|| (inputs["message"].as_i64().unwrap_or_default(), inputs["part"].as_i64()));
        let lookup = matches!(name.as_str(), "sql" | "open" | "collect" | RECURRING | FINANCIAL);
        let final_answer = matches!(name.as_str(), RECURRING | FINANCIAL);
        let done = match name.as_str() {
            FINANCIAL => Box::pin(financial::run(self, inputs)).await,
            RECURRING => recurring::run(self, inputs).await,
            "collect" => collect::run(self, inputs).await,
            "remote_search" => remote::run(self, inputs).await,
            _ => self.look(move |window, mask, files| run(window, mask, files, &name, inputs)).await,
        };
        let result = self.finish(done, lookup, opens);
        if result.is_ok() && !final_answer {
            self.save_step().await.map_err(|e| Error(format!("{}{}", super::resume::INTERRUPTED, e.0)))?;
        }
        result
    }

    fn finish(&self, done: Result<String>, lookup: bool, opens: Option<(i64, Option<i64>)>) -> Result<String> {
        if self.desk().pending.is_some() {
            return done;
        }
        if let Ok(said) = &done {
            let mut desk = self.desk();
            desk.looked |= lookup;
            desk.remember(said, opens.map(|(id, _)| id));
            if let Some((message, Some(part))) = opens {
                desk.opened.entry(message).or_default().insert(part);
            }
        }
        self.step(|step, mask| {
            if let (Some((_, part)), Ok(said)) = (opens, &done) {
                step.about = mask.show(open::title_of(said, part.is_some()));
            }
            step.found = match (step.tool.as_str(), &done) {
                ("sql", Ok(said)) => Some(sql::found(said)),
                _ => None,
            };
            step.status = None;
            step.done = true;
        });
        done
    }

    /// Reads what may be sent, beside everything else the app does.
    async fn look<T: Send + 'static>(&self, read: impl FnOnce(&Window, &mut Mask, bool) -> Result<T> + Send + 'static) -> Result<T> {
        let desk = self.desk.clone();
        self.line.look_for_model(move |db| db.turn(|conn| look(conn, &mut at(&desk), read))).await
    }
}

fn at(desk: &Mutex<Desk>) -> MutexGuard<'_, Desk> {
    desk.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the window for one read, which is told whether the text of files may be sent.
fn look<T>(conn: &Connection, desk: &mut Desk, read: impl FnOnce(&Window, &mut Mask, bool) -> Result<T>) -> Result<T> {
    let files = settings::ai_files_on(conn)?;
    let window = Window::open(conn, never_send(conn)?, files, desk.within.clone(), &desk.tables)?;
    let done = read(&window, &mut desk.mask, files);
    let met = window.met();
    desk.held.extend(met.held);
    if desk.can_pause {
        desk.allowed.extend(met.allowed);
    }
    done.map_err(|error| Error(desk.mask.hide(&error.0)))
}

/// The tools that only read what is on this computer.
fn run(window: &Window, mask: &mut Mask, files: bool, name: &str, inputs: Value) -> Result<String> {
    match name {
        "sql" => sql::run(window, mask, inputs),
        "open" => open::run(window, mask, files, inputs),
        "skill" => skill::run(inputs),
        _ => Err(Error(format!("There is no tool {name}."))),
    }
}

/// Runs a query. The names of everybody its messages are from and to are hidden from then on.
fn find(window: &Window, mask: &mut Mask, sql: &str, rows: usize) -> Result<Rows> {
    let found = window.select(sql, rows);
    let met = window.met();
    mask.add_names(met.people);
    mask.add_regions(met.addresses);
    found
}

/// Takes the inputs of a call apart.
fn read<T: serde::de::DeserializeOwned>(inputs: Value) -> Result<T> {
    serde_json::from_value(inputs).map_err(|error| Error(format!("The inputs could not be read: {error}.")))
}

fn text(value: &types::Value) -> String {
    match value {
        types::Value::Null => String::new(),
        types::Value::Integer(number) => number.to_string(),
        types::Value::Real(number) => number.to_string(),
        types::Value::Text(text) => text.clone(),
        types::Value::Blob(_) => "(binary)".into(),
    }
}

/// Hides names and other details in many texts at once, which is much faster than one by one.
fn hide(mask: &mut Mask, texts: &[String]) -> Vec<String> {
    // Nothing that is hidden runs across a line break, so the texts come apart where they were joined.
    let joined = texts.iter().map(|text| if is_date(text) { String::new() } else { text.replace('\u{1f}', " ") }).collect::<Vec<_>>().join("\n\u{1f}\n");
    let hidden = mask.hide(&joined);
    texts.iter().zip(hidden.split("\n\u{1f}\n")).map(|(text, hidden)| if is_date(text) { text } else { hidden }.to_string()).collect()
}

/// A date as the database writes it and nothing else. The digits in "2026-03-10 12:00:00" would pass for a phone number.
fn is_date(text: &str) -> bool {
    chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").is_ok() || chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::json;

    use super::super::question::known;
    use super::super::evaluation::{add, attach, empty, mailbox, Mail, OMAR};
    use super::super::fake_model::line;
    use super::*;
    use crate::db;
    use crate::state::AppState;
    use crate::sync::Silent;

    pub(in crate::ai) fn desk(conn: &Connection) -> Desk {
        Desk::new(known(conn.into()).unwrap(), None)
    }

    /// One call of a tool that only reads what is on this computer.
    pub(super) fn run(conn: &Connection, desk: &mut Desk, name: &str, inputs: Value) -> Result<String> {
        look(conn, desk, |window, mask, files| super::run(window, mask, files, name, inputs))
    }

    #[test]
    fn the_day_of_a_message_is_never_taken_for_a_phone_number() {
        let conn = empty();
        for n in 0..365 {
            let day = (chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap() + chrono::Days::new(n)).to_string();
            add(&conn, Mail { id: n as i64 + 1, thread: "t", day: &day, from: OMAR, to: "Katy Reid", subject: "Ring 044 668 18 00", body: "Ring 044 668 18 00.", folder: 10 });
        }
        let mut desk = desk(&conn);
        desk.mask.add_regions(["omar@example.ch".to_string()]);
        for n in [1, 69, 200, 365] {
            let day = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap() + chrono::Days::new(n - 1);
            let opened = said(run(&conn, &mut desk, "open", json!({ "message": n })));
            assert!(opened.contains(&format!("Date: {day} 12:00:00")) && opened.ends_with("Ring [PHONE_1]."), "{opened}");
        }
        let found = said(run(&conn, &mut desk, "sql", json!({ "query": "SELECT date, date(date) FROM mail LIMIT 200" })));
        assert!(!found.contains("PHONE"), "{found}");
        let found = said(run(&conn, &mut desk, "sql", json!({ "query": "SELECT max(date), subject FROM mail" })));
        assert!(found.contains(r#"["2026-12-31 12:00:00","Ring [PHONE_1]"]"#), "{found}");
    }

    /// One where a first query came across Omar Haddad, the first names and the first address it hid.
    pub(super) fn met_omar(conn: &Connection) -> Desk {
        let mut desk = desk(conn);
        let found = said(run(conn, &mut desk, "sql", json!({ "query": "SELECT from_name, from_address FROM mail WHERE id = 1" })));
        assert!(found.contains(r#"["[NAME_1] [NAME_2]","[EMAIL_1]"]"#), "{found}");
        desk
    }

    pub(super) fn said(done: Result<String>) -> String {
        done.unwrap_or_else(|error| panic!("{}", error.0))
    }

    #[tokio::test]
    async fn every_tool_offered_can_be_run_and_no_other() {
        let state = AppState::new(mailbox());
        let line = line(&state, "http://localhost", "t");
        let tools = Tools::new(&line, "", Desk::new(Mask::default(), None), &Silent, false);
        for tool in offered(true) {
            let error = tools.call(tool.name.into(), json!({})).await.unwrap_err();
            assert!(error.0.starts_with("The inputs could not be read: missing field"), "{}: {}", tool.name, error.0);
        }
        assert_eq!(tools.call("delete".into(), json!({})).await.unwrap_err().0, "There is no tool delete.");
    }

    #[tokio::test]
    async fn each_step_is_told_when_it_begins_and_when_it_ends() {
        let conn = mailbox();
        db::set_setting(&conn, "ai_files", "on").unwrap();
        attach(&conn, 5, "contract.pdf", Some(2), "The rent is 900 francs.");
        let mut mask = known((&conn).into()).unwrap();
        mask.hide("Katy"); // as if the question had named them
        let state = AppState::new(conn);
        let told = Mutex::new(Vec::new());
        let tell = |what| {
            let Told::Step(Step { token, n, tool, about, done, .. }) = what else { panic!("nothing is to be looked at") };
            told.lock().unwrap().push(format!("{token} {n} {tool} \"{about}\" {done}"));
        };
        let line = line(&state, "http://localhost", "t").telling(&tell);
        let tools = Tools::new(&line, "", Desk::new(mask, None), &Silent, false);
        for (name, inputs) in [
            ("sql", json!({ "query": "SELECT id, from_name FROM mail WHERE words MATCH 'boat' AND subject NOT LIKE '%[NAME_1]%'" })),
            ("open", json!({ "message": 5 })),
            ("open", json!({ "message": 5, "part": 1 })),
            ("open", json!({ "message": 4711 })),
        ] {
            let _ = tools.call(name.into(), inputs).await;
        }
        assert_eq!(
            *told.lock().unwrap(),
            [
                r#"t 1 sql "boat, Katy" false"#,
                r#"t 1 sql "boat, Katy" true"#,
                r#"t 2 open "" false"#,
                r#"t 2 open "Mietvertrag" true"#,
                r#"t 3 open "" false"#,
                r#"t 3 open "contract.pdf, page 2" true"#,
                r#"t 4 open "" false"#,
                r#"t 4 open "" true"#,
            ]
        );
        assert_eq!(tools.desk().opened, HashMap::from([(5, HashSet::from([1]))]));
        assert!(tools.desk().said.contains("The rent is 900 francs.") && !tools.desk().said.contains("4711"));
    }

    #[tokio::test]
    async fn a_search_s_step_says_at_its_end_how_many_rows_it_found() {
        let state = AppState::new(mailbox());
        let told = Mutex::new(Vec::new());
        let tell = |what| {
            if let Told::Step(Step { found, done: true, .. }) = what {
                told.lock().unwrap().push(found);
            }
        };
        let line = line(&state, "http://localhost", "t").telling(&tell);
        let tools = Tools::new(&line, "", Desk::new(Mask::default(), None), &Silent, false);
        for query in ["SELECT id FROM mail WHERE id IN (1, 2)", "SELECT id FROM mail WHERE id = 1", "SELECT id FROM mail WHERE id = 4711", "SELECT nothing"] {
            let _ = tools.call("sql".into(), json!({ "query": query })).await;
        }
        assert_eq!(*told.lock().unwrap(), [Some("2 rows".into()), Some("1 row".into()), Some("No rows".into()), None]);
    }

    #[test]
    fn mail_that_may_not_be_sent_is_out_of_reach_and_counted() {
        let conn = mailbox();
        let mut desk = desk(&conn);
        let found = said(run(&conn, &mut desk, "sql", json!({ "query": "SELECT id FROM mail WHERE id IN (9, 13, 14)" })));
        assert!(found.contains("\n[13]\n") && !found.contains("[9]") && !found.contains("[14]"), "{found}");
        assert_eq!(desk.held, HashSet::from([9, 14]));
        for id in [9, 14, 11, 12, 4711] {
            let error = run(&conn, &mut desk, "open", json!({ "message": id })).unwrap_err();
            assert_eq!(error.0, format!("Message {id} is not available."));
        }
    }

    #[test]
    fn the_text_of_files_can_be_read_only_with_the_setting() {
        let conn = mailbox();
        attach(&conn, 5, "contract.pdf", Some(1), "The rent is 900 francs.");
        let calls = [("sql", json!({ "query": "SELECT text FROM files" })), ("open", json!({ "message": 5, "part": 1 }))];
        for (name, inputs) in &calls {
            assert!(run(&conn, &mut desk(&conn), name, inputs.clone()).is_err(), "{name}");
        }
        db::set_setting(&conn, "ai_files", "on").unwrap();
        for (name, inputs) in &calls {
            assert!(said(run(&conn, &mut desk(&conn), name, inputs.clone())).contains("The rent is 900 francs."), "{name}");
        }
    }

    #[test]
    fn an_error_names_nobody() {
        let conn = mailbox();
        let error = run(&conn, &mut met_omar(&conn), "sql", json!({ "query": "SELECT id FROM mail WHERE words MATCH '[NAME_1]:x'" })).unwrap_err();
        assert!(error.0.contains("[NAME_1]") && !error.0.contains("Omar"), "{}", error.0);
    }
}
