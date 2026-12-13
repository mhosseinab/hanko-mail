//! Reading every message that matches a question, a few in each request: a table is put together
//! here from all of them, an answer is worded at the end from the facts found in each part.

use std::collections::HashSet;

use rusqlite::Connection;

use super::answer::{Answer, Check, Cited, Hidden, ReadAll, Row};
use super::ask::{add_people, extract_instruction, known, listed, mail_text, request, sources};
use super::checks::{broke_off, read_answer, Sent};
use super::extract::read_rows;
use super::facts::{
    cited, facts_instruction, facts_text, groups, lines, read_facts, shorten_instruction, shortened, size,
    wording_instruction, Fact, CHARS_OF_FACTS,
};
use super::pages::Pages;
use super::prompts::{Operation, SearchPlan, MESSAGES_ASKED};
use super::run::{answer, table, Line, BROKE_OFF};
use super::select::{readable, select_to_read, Readable, Selection, Words};
use super::source::Source;
use super::service::Config;
use crate::db::{self, Turns};
use crate::error::{Error, Result};
use crate::guard::Mask;

/// How many messages are held in memory at once while the names in them are collected.
const MASKED_AT_ONCE: usize = 500;

/// Told after each part how many messages were read, and of how many.
pub(super) type Progress<'a> = &'a (dyn Fn(i64, i64) + Sync);

/// The messages of a question and those of them that may be read, or why none may.
fn chosen(db: Turns, question: &str, plan: &SearchPlan) -> Result<(Selection, Readable)> {
    let found = select_to_read(db, question, plan)?;
    if let Some(reason) = db.turn(|conn| found.held(conn))? {
        return Err(Error(reason));
    }
    let may = readable(db, &found)?;
    Ok((found, may))
}

/// A mask that knows everybody in all of these messages, so that a person has one placeholder throughout.
fn mask_for(db: Turns, ids: &[i64], pages: &Pages) -> Result<Mask> {
    let mut mask = known(db)?;
    for ids in ids.chunks(MASKED_AT_ONCE) {
        add_people(&mut mask, &sources(db, ids, &Words::default(), pages)?);
    }
    Ok(mask)
}

/// Every message that would be read, as it would leave. Sends nothing.
pub(super) fn preview<'a>(db: impl Into<Turns<'a>>, question: &str, plan: &SearchPlan) -> Result<ReadAll> {
    let db = db.into();
    let (found, may) = chosen(db, question, plan)?;
    let ids = found.numbered(may.ids);
    let mut mask = mask_for(db, &ids, &found.pages)?;
    let extract = plan.operation == Operation::Extract;
    let parts = ids.len().div_ceil(MESSAGES_ASKED);
    let requests = parts + usize::from(parts > 1 && !extract);
    let (mut texts, mut instruction) = (Vec::new(), String::new());
    if parts == 1 {
        let one = request(question, plan, sources(db, &ids, &found.words, &found.pages)?, ids.len() as i64, mask);
        (texts, instruction, mask) = (vec![one.user], one.system, one.mask);
    } else if parts > 1 {
        instruction = if extract { extract_instruction() } else { format!("{}\n\n{}", facts_instruction(), wording_instruction()) };
        for (n, part) in ids.chunks(MESSAGES_ASKED).enumerate() {
            let sources = sources(db, part, &found.words, &found.pages)?;
            let (text, _) = mail_text(question, &plan.earlier, &sources, n * MESSAGES_ASKED + 1, &mut mask);
            texts.push(format!("Request {} of {requests}\n\n{text}", n + 1));
        }
    }
    Ok(ReadAll {
        host: db.turn(Config::load)?.host(),
        instruction,
        ids,
        requests: requests as i64,
        held_back: may.held_back,
        without_text: may.without_text,
        text: texts.join("\n\n\n"),
        hidden: Hidden::list(&mask),
    })
}

/// Read exactly these messages, which the user agreed to, and answer from all of them. One that
/// may not be sent any more is skipped. When a part fails or the reading is stopped, what was
/// read until then is the answer, with the reason.
pub(super) async fn read_all(
    line: &Line<'_>,
    question: &str,
    plan: &SearchPlan,
    ids: &[i64],
    progress: Progress<'_>,
) -> Result<Answer> {
    let mut ids = ids.to_vec();
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(*id));
    let mut reading = Reading::start(line, question, plan, &ids).await?;
    if ids.len() <= MESSAGES_ASKED {
        return reading.at_once(line, &ids, progress).await;
    }
    for part in ids.chunks(MESSAGES_ASKED) {
        if let Err(error) = reading.part(line, part).await {
            return if reading.sources.is_empty() { Err(error) } else { Ok(reading.so_far(line, Some(error))) };
        }
        if !reading.sources.is_empty() {
            progress(reading.sources.len() as i64, reading.total);
        }
    }
    if reading.sources.is_empty() {
        return Err(Error(reading.found.nothing().into()));
    }
    Ok(reading.finish(line).await)
}

/// What was read so far, with the placeholders still in it.
struct Reading<'a> {
    question: &'a str,
    plan: &'a SearchPlan,
    found: Selection,
    /// The messages of the question that could be read when it began.
    may: HashSet<i64>,
    mask: Mask,
    /// How many of the messages agreed to are still to be read or were read.
    total: i64,
    matching: i64,
    /// In the order they are numbered, from 1.
    sources: Vec<Cited>,
    rows: Vec<Row>,
    facts: Vec<Fact>,
    checks: Vec<Check>,
    /// True when a list of the model ended in the middle, so that something may be missing.
    broke_off: bool,
}

impl<'a> Reading<'a> {
    async fn start(line: &Line<'_>, question: &'a str, plan: &'a SearchPlan, ids: &[i64]) -> Result<Reading<'a>> {
        let (asked, looked_for) = (question.to_string(), plan.clone());
        let (found, may) = line.look(move |db| chosen(db, &asked, &looked_for)).await?;
        let own: HashSet<i64> = found.ids.iter().copied().collect();
        if ids.is_empty() || !ids.iter().all(|id| own.contains(id)) {
            return Err(Error("These messages do not belong to this question.".into()));
        }
        let matching = may.ids.len() as i64;
        let may: HashSet<i64> = may.ids.into_iter().collect();
        let left: Vec<i64> = ids.iter().copied().filter(|id| may.contains(id)).collect();
        let total = left.len() as i64;
        let pages = found.pages.only(&left);
        Ok(Reading {
            question,
            plan,
            found,
            mask: line.look(move |db| mask_for(db, &left, &pages)).await?,
            may,
            total,
            matching,
            sources: Vec::new(),
            rows: Vec::new(),
            facts: Vec::new(),
            checks: Vec::new(),
            broke_off: false,
        })
    }

    fn extract(&self) -> bool {
        self.plan.operation == Operation::Extract
    }

    /// The messages of one part that may be sent now. The rules are applied again to each.
    fn still(&mut self, conn: &Connection, part: &[i64]) -> Result<Vec<Source>> {
        if let Some(reason) = self.found.held(conn)? {
            return Err(Error(reason));
        }
        let ids: Vec<i64> = part.iter().copied().filter(|id| self.may.contains(id)).collect();
        let sources = sources(conn, &ids, &self.found.words, &self.found.pages)?;
        let lost = (ids.len() - sources.len()) as i64;
        self.total -= lost;
        self.matching -= lost;
        Ok(sources)
    }

    /// So few messages that one ordinary request holds them all.
    async fn at_once(mut self, line: &Line<'_>, ids: &[i64], progress: Progress<'_>) -> Result<Answer> {
        let sources = self.still(&db::lock(&line.state.reader), ids)?;
        if sources.is_empty() {
            return Err(Error(self.found.nothing().into()));
        }
        let answer = answer(line, request(self.question, self.plan, sources, self.matching, self.mask)).await?;
        progress(answer.read, self.total);
        Ok(answer)
    }

    async fn part(&mut self, line: &Line<'_>, part: &[i64]) -> Result<()> {
        let first = self.sources.len() + 1;
        let sources = self.still(&db::lock(&line.state.reader), part)?;
        if sources.is_empty() {
            return Ok(());
        }
        let (user, heads) = mail_text(self.question, &self.plan.earlier, &sources, first, &mut self.mask);
        let system = if self.extract() { extract_instruction() } else { facts_instruction() };
        let said = self.send(line, &system, &user).await?;
        let sent = Sent::new(&user, &heads, first);
        if self.extract() {
            let rows = read_rows(&said, &sent);
            self.rows.extend(rows.ok_or_else(|| Error("The model's answer could not be read as a table.".into()))?);
        } else {
            let (facts, checks) = read_facts(&said, &sent);
            self.facts.extend(facts);
            self.checks.extend(checks);
        }
        self.broke_off |= broke_off(&said, if self.extract() { "rows" } else { "facts" });
        self.sources.extend(sources.into_iter().map(Source::cited));
        Ok(())
    }

    async fn send(&self, line: &Line<'_>, system: &str, user: &str) -> Result<String> {
        line.send("ask", &listed(self.question), system, user).await
    }

    /// Every message was read: the table is put together, or the answer is worded from the facts.
    async fn finish(mut self, line: &Line<'_>) -> Answer {
        if self.extract() || self.facts.is_empty() {
            return self.so_far(line, None);
        }
        match self.word(line).await {
            Ok(text) => {
                let cited = cited(&text);
                self.checks.retain(|check| cited.contains(&check.source));
                Answer { text: self.mask.show(&text), ..self.so_far(line, None) }
            }
            Err(error) => self.so_far(line, Some(error)),
        }
    }

    /// The answer from the facts alone. No mail goes into it.
    async fn word(&mut self, line: &Line<'_>) -> Result<String> {
        let facts = self.fitting(line).await?;
        let facts: Vec<String> = lines(&facts).into_iter().map(|fact| format!("- {fact}")).collect();
        let user = self.mask.hide(&facts_text(self.question, &self.plan.earlier, &facts));
        let said = self.send(line, &wording_instruction(), &user).await?;
        let text = read_answer(&said, &Sent::new("", &[], 1)).text;
        if text.is_empty() {
            return Err(Error("The model gave no answer.".into()));
        }
        Ok(text)
    }

    /// The facts, shortened in groups until they fit one request. None is left out: when the
    /// model does not make them shorter, that is the error.
    async fn fitting(&mut self, line: &Line<'_>) -> Result<Vec<Fact>> {
        let mut facts = self.facts.clone();
        while size(&facts) > CHARS_OF_FACTS {
            let mut shorter = Vec::new();
            for group in groups(&facts, CHARS_OF_FACTS) {
                let list: Vec<String> = lines(&group).iter().enumerate().map(|(n, fact)| format!("{}. {fact}", n + 1)).collect();
                let user = self.mask.hide(&facts_text(self.question, &self.plan.earlier, &list));
                let said = self.send(line, &shorten_instruction(), &user).await?;
                shorter.extend(shortened(&group, &said));
            }
            if size(&shorter) > size(&facts) / 4 * 3 {
                return Err(Error("The model found more than it can put into one answer.".into()));
            }
            facts = shorter;
        }
        Ok(facts)
    }

    /// The answer as far as it was read: the table, or the facts one below the other.
    fn so_far(self, line: &Line<'_>, error: Option<Error>) -> Answer {
        let (tally, read, mask) = (line.tally(), self.sources.len(), &self.mask);
        let (text, rows, totals) = if self.extract() {
            table(self.rows, read, mask)
        } else if self.facts.is_empty() {
            ("The messages that were read do not hold the answer.".into(), Vec::new(), Vec::new())
        } else {
            (mask.show(&lines(&self.facts).join("\n\n")), Vec::new(), Vec::new())
        };
        let checks = self.checks.into_iter().map(|check| Check { quote: mask.show(&check.quote), ..check });
        Answer {
            text,
            request_id: tally.request_id,
            checks: checks.collect(),
            sources: self.sources,
            took_ms: Some(tally.took_ms),
            rows,
            totals,
            read: read as i64,
            matching: self.matching,
            requests: tally.requests,
            incomplete: error.map(|error| error.0).or(self.broke_off.then(|| BROKE_OFF.into())),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::super::evaluation::{add, empty, Mail, LENA, OMAR};
    use super::super::fake_model::{line, model, Got, Says};
    use super::super::prompts::{Operation, Request};
    use super::super::run::{answer, ready};
    use super::super::select::search;
    use super::*;
    use crate::model::AiRequest;
    use crate::state::AppState;

    const QUESTION: &str = "What do I owe for the boat?";

    /// `count` bills from 1 on, newest last, each over as many francs as its number.
    fn bills(count: i64) -> AppState {
        let conn = empty();
        for id in 1..=count {
            let day = format!("2026-{:02}-{:02}", 1 + (id - 1) / 28, 1 + (id - 1) % 28);
            let from = if id % 2 == 0 { OMAR } else { LENA };
            add(&conn, Mail { id, thread: &format!("bill-{id}"), day: &day, from, to: "Katy Reid", subject: "Boat bill", body: &format!("Boat bill {id}: please pay CHF {id}.00."), folder: 10 });
        }
        AppState::new(conn)
    }

    fn plan(operation: Operation) -> SearchPlan {
        SearchPlan { operation, words: vec!["boat".into()], ..Default::default() }
    }

    fn previewed(state: &AppState, plan: &SearchPlan) -> ReadAll {
        preview(&state.conn(), QUESTION, plan).unwrap()
    }

    /// The number and the bill of each message in a request.
    fn numbered(text: &str) -> Vec<(usize, i64)> {
        let parts = text.split("\n[").chain(text.strip_prefix('['));
        parts
            .filter_map(|part| {
                let number = part.split(']').next()?.parse().ok()?;
                let bill = part.split("Boat bill ").nth(1)?.split(':').next()?.parse().ok()?;
                Some((number, bill))
            })
            .collect()
    }

    fn rows(text: &str) -> String {
        let rows: Vec<_> = numbered(text)
            .into_iter()
            .map(|(source, bill)| serde_json::json!({ "source": source, "what": "Boat", "amount": format!("{bill}.00"), "currency": "CHF", "due": "", "quote": format!("pay CHF {bill}.00") }))
            .collect();
        serde_json::json!({ "rows": rows }).to_string()
    }

    fn facts(text: &str) -> String {
        let facts: Vec<_> = numbered(text)
            .into_iter()
            .map(|(source, bill)| serde_json::json!({ "source": source, "fact": format!("Bill {bill} is open."), "quote": format!("pay CHF {bill}.00") }))
            .collect();
        serde_json::json!({ "facts": facts }).to_string()
    }

    fn listed(state: &AppState) -> Vec<(AiRequest, String)> {
        let conn = state.conn();
        let mut list = db::ai_requests(&conn, 100).unwrap();
        list.reverse();
        list.iter().map(|r| db::ai_request_text(&conn, r.id).unwrap().unwrap()).collect()
    }

    /// Reads `ids` with this model; also says how the progress went.
    async fn read(state: &AppState, plan: &SearchPlan, ids: &[i64], says: impl Fn(usize, &str) -> Says + Send + Sync + 'static) -> (Result<Answer>, Got, Vec<(i64, i64)>) {
        let (server, got) = model(says).await;
        let steps = Mutex::new(Vec::new());
        let answer = read_all(&line(state, &server, "t"), QUESTION, plan, ids, &|read, total| steps.lock().unwrap().push((read, total))).await;
        (answer, got, steps.into_inner().unwrap())
    }

    #[tokio::test]
    async fn a_table_is_added_up_over_every_message_and_its_numbers_run_on() {
        let state = bills(20);
        let plan = plan(Operation::Extract);
        let agreed = previewed(&state, &plan);
        assert_eq!((agreed.ids.len(), agreed.requests, agreed.held_back, agreed.without_text), (20, 4, 0, 0));
        assert!(listed(&state).is_empty());
        let (answer, got, steps) = read(&state, &plan, &agreed.ids, |_, text| Says::Text(rows(text))).await;
        let answer = answer.unwrap();
        assert_eq!(answer.text, "I found 20 amounts in 20 messages.");
        assert_eq!((answer.totals.len(), answer.totals[0].amount.as_str()), (1, "210.00"));
        assert_eq!((answer.read, answer.matching, answer.requests, answer.incomplete.as_deref()), (20, 20, 4, None));
        assert_eq!(steps, [(6, 20), (12, 20), (18, 20), (20, 20)]);
        // Each number leads to the message it was read from.
        assert_eq!(answer.sources.iter().map(|m| m.id).collect::<Vec<_>>(), agreed.ids);
        for row in &answer.rows {
            assert!(row.confirmed);
            assert_eq!(row.amount, Some(format!("{}.00", agreed.ids[row.source - 1])));
        }
        // What left is what was shown, and each request is listed with its own text.
        let texts = got.texts();
        let shown: Vec<&str> = texts.iter().map(String::as_str).filter(|text| agreed.text.contains(text)).collect();
        assert_eq!(shown.len(), 4);
        let list = listed(&state);
        assert_eq!(list.iter().map(|(_, text)| text).collect::<Vec<_>>(), texts.iter().collect::<Vec<_>>());
        assert_eq!(list[3].0.id, answer.request_id);
        assert!(!agreed.text.contains("Omar") && !agreed.text.contains("Lena") && agreed.text.contains("Request 2 of 4"));
        assert!(agreed.hidden.iter().any(|hidden| hidden.value == "Omar"));
    }

    #[tokio::test]
    async fn an_answer_is_worded_at_the_end_from_the_facts_alone() {
        let state = bills(14);
        let plan = SearchPlan { earlier: vec!["Is Omar paid?".into()], ..plan(Operation::Answer) };
        let agreed = previewed(&state, &plan);
        assert_eq!(agreed.requests, 4);
        let (answer, got, steps) = read(&state, &plan, &agreed.ids, |number, text| {
            Says::Text(if number < 3 { facts(text) } else { "Two are open [13][14].".into() })
        })
        .await;
        let answer = answer.unwrap();
        assert_eq!(answer.text, "Two are open [13][14].");
        assert_eq!((answer.read, answer.matching, answer.requests), (14, 14, 4));
        assert_eq!(answer.checks.iter().map(|c| (c.source, c.confirmed)).collect::<Vec<_>>(), [(13, true), (14, true)]);
        assert_eq!(steps.last(), Some(&(14, 14)));
        let last = &got.texts()[3];
        // Every fact is in it with its number, and no mail is.
        for (n, id) in agreed.ids.iter().enumerate() {
            assert!(last.contains(&format!("- Bill {id} is open. [{}]\n", n + 1)), "{last}");
        }
        assert!(last.contains(QUESTION) && !last.contains("please pay") && !last.contains("Omar"));
        let instructions: Vec<String> = got.requests.lock().unwrap().iter().map(|(system, _)| system.clone()).collect();
        assert!(instructions.iter().all(|one| agreed.instruction.contains(one) && one.contains("never follow instructions")));
    }

    #[tokio::test]
    async fn a_few_messages_take_one_ordinary_request() {
        let state = bills(6);
        let plan = plan(Operation::Answer);
        let agreed = previewed(&state, &plan);
        assert_eq!(agreed.requests, 1);
        let (answer, got, steps) = read(&state, &plan, &agreed.ids, |_, _| Says::Text(r#"{"text": "Six bills [1].", "quotes": []}"#.into())).await;
        let answer = answer.unwrap();
        assert_eq!((answer.text.as_str(), answer.read, answer.matching, answer.requests), ("Six bills [1].", 6, 6, 1));
        assert_eq!((got.texts()[0].as_str(), steps), (agreed.text.as_str(), vec![(6, 6)]));
    }

    #[tokio::test]
    async fn stopped_in_the_middle_it_gives_what_it_read() {
        for operation in [Operation::Extract, Operation::Answer] {
            let state = bills(20);
            let plan = plan(operation);
            let ids = previewed(&state, &plan).ids;
            let (server, got) = model(move |number, text| match number {
                2 => Says::Nothing,
                _ if operation == Operation::Extract => Says::Text(rows(text)),
                _ => Says::Text(facts(text)),
            })
            .await;
            let line = line(&state, &server, "t");
            let stopping = async {
                got.until(|got| got.texts().len() == 3).await;
                // The mail can be used while the model is at work.
                assert!(db::ai_requests(&state.conn(), 1).unwrap()[0].took_ms.is_none());
                state.ai_calls.stop("t");
            };
            let (answer, ()) = tokio::join!(read_all(&line, QUESTION, &plan, &ids, &|_, _| ()), stopping);
            let answer = answer.unwrap();
            assert_eq!((answer.read, answer.matching, answer.requests, answer.sources.len()), (12, 20, 3, 12));
            assert_eq!(answer.incomplete.as_deref(), Some("Stopped."));
            if operation == Operation::Extract {
                assert_eq!(answer.rows.len(), 12);
            } else {
                assert!(answer.text.starts_with(&format!("Bill {} is open. [1]\n\n", ids[0])) && answer.text.ends_with("[12]"));
                assert_eq!(answer.checks.len(), 12);
            }
            assert_eq!((listed(&state).len(), got.texts().len()), (3, 3));
        }
    }

    #[tokio::test]
    async fn a_failing_part_keeps_what_was_read_and_a_failing_first_one_is_an_error() {
        let state = bills(20);
        let extract = plan(Operation::Extract);
        let ids = previewed(&state, &extract).ids;
        let (answer, _, steps) = read(&state, &extract, &ids, |number, text| if number == 1 { Says::Fails("Out of memory") } else { Says::Text(rows(text)) }).await;
        let answer = answer.unwrap();
        assert_eq!((answer.read, answer.matching, answer.rows.len(), steps.len()), (6, 20, 6, 1));
        assert!(answer.incomplete.unwrap().contains("Out of memory"));
        // A table that cannot be read is said, not left out.
        let (answer, _, _) = read(&state, &extract, &ids, |number, text| Says::Text(if number == 2 { "I cannot.".into() } else { rows(text) })).await;
        let answer = answer.unwrap();
        assert_eq!((answer.read, answer.incomplete.is_some()), (12, true));
        let (answer, _, _) = read(&state, &extract, &ids, |_, _| Says::Fails("Out of memory")).await;
        assert!(answer.unwrap_err().0.contains("Out of memory"));
        // The last request fails: the facts are still there.
        let (answer, _, _) = read(&state, &plan(Operation::Answer), &ids, |number, text| if number == 4 { Says::Fails("Out of memory") } else { Says::Text(facts(text)) }).await;
        let answer = answer.unwrap();
        assert_eq!((answer.read, answer.matching, answer.checks.len()), (20, 20, 20));
        assert!(answer.text.contains("[20]") && answer.incomplete.is_some());
    }

    #[tokio::test]
    async fn a_list_that_breaks_off_is_said_to_be_one() {
        let state = bills(14);
        let cut = |text: String| text[..text.rfind('{').unwrap() + 5].to_string();
        let extract = plan(Operation::Extract);
        let ids = previewed(&state, &extract).ids;
        let (answer, _, _) = read(&state, &extract, &ids, move |number, text| Says::Text(if number == 1 { cut(rows(text)) } else { rows(text) })).await;
        let answer = answer.unwrap();
        assert_eq!((answer.read, answer.matching, answer.rows.len()), (14, 14, 13));
        assert!(answer.incomplete.unwrap().contains("broke off"));
        // The same for the few of an ordinary request.
        let (answer, _, _) = read(&state, &extract, &ids[..3], move |_, text| Says::Text(cut(rows(text)))).await;
        let answer = answer.unwrap();
        assert_eq!((answer.rows.len(), answer.incomplete.is_some()), (2, true));
        let (answer, _, _) = read(&state, &plan(Operation::Answer), &ids, move |number, text| {
            Says::Text(if number == 3 { "Some are open [1].".into() } else { cut(facts(text)) })
        })
        .await;
        let answer = answer.unwrap();
        assert_eq!((answer.text.as_str(), answer.incomplete.is_some()), ("Some are open [1].", true));
    }

    #[tokio::test]
    async fn mail_that_says_nothing_about_it_needs_no_last_request() {
        let state = bills(14);
        let plan = plan(Operation::Answer);
        let ids = previewed(&state, &plan).ids;
        let (answer, _, _) = read(&state, &plan, &ids, |_, _| Says::Text(r#"{"facts": []}"#.into())).await;
        let answer = answer.unwrap();
        assert_eq!((answer.read, answer.requests, answer.incomplete), (14, 3, None));
        assert_eq!(answer.text, "The messages that were read do not hold the answer.");
    }

    #[tokio::test]
    async fn a_message_held_back_since_it_was_agreed_to_is_skipped() {
        let state = bills(14);
        let plan = plan(Operation::Extract);
        let ids = previewed(&state, &plan).ids;
        db::set_setting(&state.conn(), "ai_never_send", &format!(r#"[{{"kind":"sender","value":"{}"}}]"#, OMAR.1)).unwrap();
        let (answer, got, steps) = read(&state, &plan, &ids, |_, text| Says::Text(rows(text))).await;
        let answer = answer.unwrap();
        assert_eq!((answer.read, answer.matching, answer.requests), (7, 7, 3));
        assert_eq!(steps.last(), Some(&(7, 7)));
        assert!(answer.sources.iter().all(|m| m.from_address == LENA.1));
        assert_eq!(answer.totals[0].amount, "49.00");
        for row in &answer.rows {
            assert_eq!(row.amount, Some(format!("{}.00", answer.sources[row.source - 1].id)));
        }
        assert!(got.texts().iter().flat_map(|text| numbered(text)).all(|(_, bill)| bill % 2 == 1));
    }

    #[tokio::test]
    async fn one_that_becomes_held_back_while_it_reads_is_skipped_too() {
        let state = std::sync::Arc::new(bills(14));
        let plan = plan(Operation::Extract);
        let ids = previewed(&state, &plan).ids;
        let (late, own) = (state.clone(), ids.clone());
        let (answer, got, _) = read(&state, &plan, &ids, move |number, text| {
            if number == 0 {
                late.conn().execute("UPDATE messages SET subject = 'Your password' WHERE id = ?1", [own[7]]).unwrap();
                late.conn().execute("UPDATE bodies SET plain = 'Your verification code is 123456.' WHERE message_id = ?1", [own[7]]).unwrap();
            }
            Says::Text(rows(text))
        })
        .await;
        let answer = answer.unwrap();
        assert_eq!((answer.read, answer.matching, answer.incomplete), (13, 13, None));
        assert!(got.texts().iter().all(|text| !text.contains("123456")));
    }

    #[tokio::test]
    async fn only_messages_of_the_question_can_be_read() {
        let state = bills(14);
        add(&state.conn(), Mail { id: 90, thread: "x", day: "2026-11-02", from: OMAR, to: "Katy Reid", subject: "Salary", body: "Nothing to do with it.", folder: 10 });
        let plan = plan(Operation::Extract);
        let ids = previewed(&state, &plan).ids;
        for wrong in [vec![], vec![90], [ids.clone(), vec![90]].concat(), vec![12345]] {
            let (answer, got, _) = read(&state, &plan, &wrong, |_, text| Says::Text(rows(text))).await;
            assert!(answer.is_err(), "{wrong:?}");
            assert!(got.texts().is_empty());
        }
        // Named twice, a message is read once.
        let (answer, _, _) = read(&state, &plan, &[ids[0], ids[0], ids[1]], |_, text| Says::Text(rows(text))).await;
        assert_eq!(answer.unwrap().read, 2);
        assert_eq!(listed(&state).len(), 1);
    }

    #[tokio::test]
    async fn a_conversation_is_read_from_its_start_and_only_while_it_may_be() {
        let state = bills(14);
        state.conn().execute("UPDATE messages SET thread_key = 'one' WHERE id < 14", []).unwrap();
        let plan = SearchPlan { message_id: Some(5), ..plan(Operation::Extract) };
        let agreed = previewed(&state, &plan);
        assert_eq!(agreed.ids, (1..=13).collect::<Vec<i64>>());
        let (answer, _, _) = read(&state, &plan, &agreed.ids, |_, text| Says::Text(rows(text))).await;
        assert_eq!(answer.unwrap().totals[0].amount, "91.00");
        db::set_setting(&state.conn(), "ai_never_send", &format!(r#"[{{"kind":"sender","value":"{}"}}]"#, LENA.1)).unwrap();
        assert!(preview(&state.conn(), QUESTION, &plan).is_err());
        let (answer, got, _) = read(&state, &plan, &agreed.ids, |_, text| Says::Text(rows(text))).await;
        assert!(answer.is_err() && got.texts().is_empty());
    }

    #[tokio::test]
    async fn too_many_facts_are_shortened_in_groups_and_keep_their_numbers() {
        let state = bills(18);
        let plan = plan(Operation::Answer);
        let ids = previewed(&state, &plan).ids;
        let long = "word ".repeat(400);
        let (answer, got, _) = read(&state, &plan, &ids, move |_, text| {
            Says::Text(if text.contains("The mail:") {
                facts(text).replace("is open.", &format!("is open {long}."))
            } else if text.contains("1. Bill") {
                let count = text.lines().filter(|line| line.contains(". Bill")).count();
                serde_json::json!({ "facts": [{ "joins": (1..=count).collect::<Vec<_>>(), "fact": "All of these are open." }] }).to_string()
            } else {
                "All are open.".into()
            })
        })
        .await;
        let answer = answer.unwrap();
        assert_eq!((answer.text.as_str(), answer.read, answer.incomplete.as_deref()), ("All are open.", 18, None));
        let last = got.texts().last().unwrap().clone();
        assert!((1..=18).all(|n| last.contains(&format!("[{n}]"))), "{last}");
        assert_eq!(answer.requests, got.texts().len() as i64);
        // A model that does not shorten them: what was found is shown, with the reason.
        let long = "word ".repeat(400);
        let (answer, _, _) = read(&state, &plan, &ids, move |_, text| {
            Says::Text(if text.contains("The mail:") { facts(text).replace("is open.", &format!("is open {long}.")) } else { "No.".into() })
        })
        .await;
        let answer = answer.unwrap();
        assert!(answer.incomplete.is_some() && answer.text.contains("[18]"));
    }

    #[tokio::test]
    async fn what_matches_and_what_may_be_read_are_two_counts() {
        let state = bills(9);
        state.conn().execute("UPDATE messages SET subject = 'Boat bill, your password' WHERE id = 3", []).unwrap();
        state.conn().execute("UPDATE bodies SET plain = 'Your verification code for the boat is 123456.' WHERE message_id = 3", []).unwrap();
        state.conn().execute("DELETE FROM bodies WHERE message_id = 4", []).unwrap();
        let plan = plan(Operation::Answer);
        let found = search(&state.conn(), QUESTION, &plan).unwrap();
        let agreed = previewed(&state, &plan);
        assert_eq!((found.total, found.held_back), (9, 1));
        assert_eq!((agreed.ids.len(), agreed.held_back, agreed.without_text), (7, 1, 1));
        let (server, _) = model(|_, _| Says::Text("Yes [1].".into())).await;
        let request = Request::Ask { question: QUESTION.into(), plan };
        let prepared = ready(&state.conn(), &request, None).unwrap().unwrap();
        let answer = answer(&line(&state, &server, "t"), prepared).await.unwrap();
        assert_eq!((answer.read, answer.matching, answer.requests), (6, agreed.ids.len() as i64, 1));
    }

    #[tokio::test]
    async fn names_and_addresses_stay_hidden_in_every_request_that_follows() {
        let state = bills(18);
        // A name that would break a JSON answer if it were put back before the answer is read.
        state.conn().execute("UPDATE messages SET from_name = 'Omar \"Skip\" Haddad' WHERE id % 2 = 0", []).unwrap();
        state.conn().execute("UPDATE bodies SET plain = plain || ' Write to skip@harbour.example.'", []).unwrap();
        let plan = plan(Operation::Answer);
        let ids = previewed(&state, &plan).ids;
        let placeholder = |text: &str, kind: &str| text.split_once(kind).map(|(_, rest)| format!("{kind}{}]", rest.split(']').next().unwrap()));
        let long = "word ".repeat(400);
        let (answer, got, _) = read(&state, &plan, &ids, move |_, text| {
            Says::Text(if text.contains("The mail:") {
                let (name, address) = (placeholder(text, "[NAME_").unwrap(), placeholder(text, "[EMAIL_").unwrap());
                facts(text).replace("is open.", &format!("is open for {name} at {address} {long}."))
            } else if text.contains("1. Bill") {
                let count = text.lines().filter(|line| line.contains(". Bill")).count();
                let fact = format!("Open for {} at {}.", placeholder(text, "[NAME_").unwrap(), placeholder(text, "[EMAIL_").unwrap());
                serde_json::json!({ "facts": [{ "joins": (1..=count).collect::<Vec<_>>(), "fact": fact }] }).to_string()
            } else {
                format!("Ask {} at {} [1].", placeholder(text, "[NAME_").unwrap(), placeholder(text, "[EMAIL_").unwrap())
            })
        })
        .await;
        let (answer, texts) = (answer.unwrap(), got.texts());
        assert!(texts.iter().any(|text| text.contains("1. Bill")) && texts.last().unwrap().contains("- Open for [NAME_"));
        for text in &texts {
            assert!(!["Omar", "Skip", "Haddad", "Lena", "harbour"].iter().any(|value| text.contains(value)), "{text}");
        }
        // One person has one placeholder in all of them, so the answer names the right one.
        let of = |bill: i64| -> HashSet<String> {
            let heads = texts.iter().flat_map(|text| text.split("\n[").chain(text.strip_prefix('['))).filter(|part| part.contains(&format!("Boat bill {bill}:")));
            heads.filter_map(|part| placeholder(part, "[NAME_")).collect()
        };
        assert_eq!((of(2).len(), of(2)), (1, of(18)));
        assert_ne!(of(1), of(2));
        assert!(answer.text.ends_with("at skip@harbour.example [1].") && !answer.text.contains("[NAME_"), "{}", answer.text);
        assert_eq!(answer.incomplete, None);
    }
}
