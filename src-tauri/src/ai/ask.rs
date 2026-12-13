//! The requests that ask a question of the mail on this computer: the text built from the
//! messages `select.rs` chose, numbered so that an answer can say where each thing stands.

use super::prompts::{
    held, Asked, Operation, Prepared, SearchPlan, ABOUT_THE_MAIL, MESSAGES_ASKED,
};
use super::pages::Pages;
use super::period::quarter;
use super::select::{planned_words, read_each, select_to_read, Selection, Words};
use super::source::{grow, Read, Source};
use super::text::{date, keywords};
use crate::db::{self, Turns};
use crate::error::Result;
use crate::guard::Mask;

/// How many of the user's earlier questions go along, and how much of each.
const EARLIER: usize = 4;
const CHARS_PER_EARLIER: usize = 300;

/// The matches after the ones that are sent. They only need to be counted, which can take longer
/// than finding the others, and are read when the first do not hold the answer.
pub(super) struct Rest {
    found: Selection,
    question: String,
    plan: SearchPlan,
}

impl Rest {
    /// How many of them may be read. The rules are applied to each, so the count is the real one.
    pub(super) fn count(&self, db: Turns) -> Result<i64> {
        let mut may = 0;
        read_each(db, &self.found.ids, &Words::default(), &self.found.pages, |_, read| {
            may += i64::from(matches!(read, Read::Ready(_)));
            true
        })?;
        Ok(may)
    }

    /// The request with the next of them that may be read; none when no more are left.
    pub(super) fn next(&mut self, db: Turns, mask: Mask) -> Result<Option<Prepared>> {
        let (found, mut sources) = (&mut self.found, Vec::new());
        let looked_at = read_each(db, &found.ids, &found.words, &found.pages, |_, read| {
            if let Read::Ready(source) = read {
                sources.push(*source);
            }
            sources.len() < MESSAGES_ASKED
        })?;
        if sources.is_empty() {
            return Ok(None);
        }
        found.ids.drain(..looked_at);
        grow(db, &mut sources, &found.words, &found.pages)?;
        let sources = found.numbered(sources);
        let matching = sources.len() as i64;
        Ok(Some(request(&self.question, &self.plan, sources, matching, mask)))
    }
}

/// The mask of a question: every name the mailbox knows is hidden.
pub(super) fn known(db: Turns) -> Result<Mask> {
    let mut mask = Mask::default();
    mask.add_names(db.turn(db::known_names)?);
    Ok(mask)
}

pub(super) fn ask(
    db: Turns,
    question: &str,
    plan: &SearchPlan,
    mask: Mask,
) -> Result<Prepared> {
    let (mut prepared, rest) = ask_first(db, question, plan, mask)?;
    if let Some(asked) = &mut prepared.asked {
        asked.matching += rest.count(db)?;
    }
    Ok(prepared)
}

/// The request with the first messages that may be read. Until the rest is counted, it says that
/// only these match.
pub(super) fn ask_first(
    db: Turns,
    question: &str,
    plan: &SearchPlan,
    mask: Mask,
) -> Result<(Prepared, Rest)> {
    let found = select_to_read(db, question, plan)?;
    let held_back = db.turn(|conn| found.held(conn))?;
    let mut rest = Rest { found, question: question.into(), plan: plan.clone() };
    let first = if held_back.is_none() { rest.next(db, mask)? } else { None };
    Ok(match first {
        Some(prepared) => (prepared, rest),
        None => {
            let reason = held_back.unwrap_or_else(|| rest.found.nothing().into());
            rest.found.ids.clear();
            (held("ask", listed(question), reason), rest)
        }
    })
}

/// The messages of `ids` that may be sent now, each with the part of it that goes.
pub(super) fn sources<'a>(
    db: impl Into<Turns<'a>>,
    ids: &[i64],
    words: &Words,
    pages: &Pages,
) -> Result<Vec<Source>> {
    let (db, mut sources) = (db.into(), Vec::new());
    read_each(db, ids, words, pages, |_, read| {
        if let Read::Ready(source) = read {
            sources.push(*source);
        }
        true
    })?;
    grow(db, &mut sources, words, pages)?;
    Ok(sources)
}

/// One request that answers a question from these messages.
pub(super) fn request(
    question: &str,
    plan: &SearchPlan,
    sources: Vec<Source>,
    matching: i64,
    mut mask: Mask,
) -> Prepared {
    add_people(&mut mask, &sources);
    let (user, heads) = mail_text(question, &plan.earlier, &sources, 1, &mut mask);
    let extract = plan.operation == Operation::Extract;
    Prepared {
        kind: "ask",
        subject: listed(question),
        system: if extract { extract_instruction() } else { answer_instruction() },
        user,
        mask,
        held: None,
        summary_of: None,
        sources: sources.into_iter().map(Source::cited).collect(),
        written: None,
        asked: Some(Asked { extract, matching, heads }),
    }
}

/// A question as the list of requests names it.
pub(super) fn listed(question: &str) -> String {
    question.trim().chars().take(120).collect()
}

pub(super) fn answer_instruction() -> String {
    format!("You answer a question from the numbered mail given to you, for the person whose mail it is. Use only this mail. After each fact, put the number of the message it comes from in square brackets, like [1]. If the mail does not hold the answer, say so in one sentence. Answer in the language of the question, in a few short sentences. {ABOUT_THE_MAIL} Answer with one JSON object and nothing else: {{\"text\": \"the answer, with its numbers in square brackets\", \"quotes\": [{{\"source\": 1, \"quote\": \"the words of message 1 that say so\"}}]}}. Give one short quote for each fact, copied word for word from the message it comes from and never translated.")
}

pub(super) fn extract_instruction() -> String {
    format!("You fill a table from the numbered mail given to you, for the person whose mail it is. Use only this mail, and list only what the question asks for. {ABOUT_THE_MAIL} Answer with one JSON object and nothing else: {{\"rows\": [{{\"source\": 1, \"what\": \"\", \"amount\": \"\", \"currency\": \"\", \"due\": \"\", \"quote\": \"\"}}]}}. \"source\": the number of the message. \"what\": a few words in the language of the question. \"amount\": the number as the message writes it, or empty. \"currency\": its three-letter code, or empty. \"due\": the day it is due or takes place as YYYY-MM-DD, or empty. \"quote\": the words of the message that hold the amount or the day, copied word for word and never translated. Do not add anything up. If the mail holds nothing of the kind, \"rows\" is empty.")
}

/// Hide the names of everybody these messages are from and to.
pub(super) fn add_people(mask: &mut Mask, sources: &[Source]) {
    for source in sources {
        let m = &source.summary;
        mask.add_names([&m.from_name, &m.to, &source.cc]);
        mask.add_regions([&m.from_address, &m.account_address]);
    }
}

/// The user's earlier questions as they go along: the latest few, each on a line of its own.
pub(super) fn earlier_questions(earlier: &[String]) -> String {
    let lines: Vec<String> = earlier
        .iter()
        .map(|question| one_line(question).chars().take(CHARS_PER_EARLIER).collect::<String>())
        .filter(|question| !question.is_empty())
        .map(|question| format!("- {question}\n"))
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "Earlier questions of this chat, oldest first, only to understand the question:\n{}\n",
        lines[lines.len().saturating_sub(EARLIER)..].concat()
    )
}

/// What goes along with a question about a quarter that does not say of which year.
pub(super) fn year_note(question: &str) -> &'static str {
    match quarter(question) {
        Some(found) if found.year.is_none() => "The question names no year: answer for the latest year there is an answer for, and name that year. Of several versions, use the latest final one, and say which.\n",
        _ => "",
    }
}

pub(super) fn one_line(text: &str) -> String {
    text.replace(char::is_control, " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The masked text of a request that holds mail, numbered from `first`, and the first lines of
/// each message as they stand in it.
pub(super) fn mail_text(
    question: &str,
    earlier: &[String],
    sources: &[Source],
    first: usize,
    mask: &mut Mask,
) -> (String, Vec<String>) {
    // A zero byte marks where the first lines of each message begin and end, through the masking.
    let plain = |text: &str| text.replace('\0', " ");
    let parts: Vec<String> = sources
        .iter()
        .enumerate()
        .map(|(n, source)| {
            let m = &source.summary;
            let from = if m.from_name.is_empty() { &m.from_address } else { &m.from_name };
            let own = m.from_address.eq_ignore_ascii_case(&m.account_address);
            format!(
                "\0[{}] From: {}{}\nDate: {}\nSubject: {}\n\n\0{}",
                first + n,
                one_line(from),
                if own { " (the user)" } else { "" },
                date(m.date),
                one_line(&m.subject),
                plain(&source.text)
            )
        })
        .collect();
    let text = mask.hide(&format!(
        "The question: {}\n{}\n{}The mail:\n\n{}",
        plain(question.trim()),
        year_note(question),
        earlier_questions(earlier),
        parts.join("\n\n---\n\n")
    ));
    let heads = text.split('\0').skip(1).step_by(2).map(str::to_string).collect();
    (text.replace('\0', ""), heads)
}

/// The question's own words always count; the plan adds what the mail may call the same thing.
pub(super) fn search_words(question: &str, plan: &SearchPlan) -> Vec<String> {
    let mut words = keywords(question);
    for word in planned_words(plan) {
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_questions_words_come_first_and_the_plans_are_added_once() {
        let plan = SearchPlan {
            words: vec![
                "FRIDAY".into(),
                "Invoice".into(),
                "invoice".into(),
                "Rechnung".into(),
            ],
            ..Default::default()
        };
        assert_eq!(
            search_words("When is the expense report due Friday", &plan),
            ["expense", "report", "due", "friday", "invoice", "rechnung"]
        );
        assert_eq!(
            search_words("the", &SearchPlan::default()),
            Vec::<String>::new()
        );
    }
}
