//! Which of the messages found is the one that is meant. Search engines count words; "the Q3
//! finance report" names one thing, so here a message has to hold the quarter and the words
//! together, the document counts more than the mail that talks about it, and the latest more than
//! the one of the year before. The words come from the question itself, not from the model's plan.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use super::period::{quarter, Quarter, Use};
use super::prompts::{Operation, SearchPlan};
use super::select::planned_words;
use super::text::keywords;
use crate::db::{self, AskFilter, Held, Titles, Turns};
use crate::error::Result;

/// Words that say what to do, or that it is mail, and not what it is about.
const COMMANDS: &[&str] = &[
    "find", "show", "give", "get", "need", "please", "send", "sent", "got", "received", "receive", "look", "search", "tell", "want", "open", "list", "say", "says", "said",
    "latest", "last", "newest", "recent", "mail", "mails", "email", "emails", "message", "messages", "all", "into", "its",
    "finde", "zeige", "zeig", "suche", "letzte", "neueste", "nachricht", "nachrichten", "trouve", "montre", "cherche", "dernier", "courriel",
];
/// How an answer to a mail begins.
const ANSWERS: &[&str] = &["re:", "aw:", "antw:", "sv:", "r:", "ré:", "vs:"];
/// A word is cut no shorter than this to find its other forms.
const STEM: usize = 5;

/// What a question is about.
pub(super) struct Topic {
    quarter: Option<Quarter>,
    /// The other words that say what is meant, as they begin.
    words: Vec<String>,
    operation: Operation,
}

/// How well a message fits. What stands first decides first.
#[derive(Debug, PartialEq, PartialOrd, Eq, Ord, Clone, Copy)]
struct Fit {
    order: (u32, u32, u32),
    document: u32,
    titled: bool,
    year: i32,
    named: u32,
}

fn stem(word: &str) -> String {
    let all = word.chars().count();
    let ending = ["es", "s", "e"].iter().find(|ending| word.ends_with(**ending) && all >= STEM + ending.len());
    word[..word.len() - ending.map_or(0, |ending| ending.len())].to_string()
}

fn concepts(text: &str) -> Vec<String> {
    let mut words: Vec<String> = keywords(text).iter().filter(|word| !COMMANDS.contains(&word.as_str())).map(|word| stem(word)).collect();
    words.dedup();
    words
}

impl Topic {
    pub(super) fn of(question: &str, plan: &SearchPlan) -> Topic {
        let operation = plan.operation;
        if plan.message_id.is_some() {
            // The conversation says what it is about.
            return Topic { quarter: None, words: Vec::new(), operation };
        }
        let planned = planned_words(plan);
        let without = |word: &String| quarter(word).map_or(word.clone(), |found| found.rest);
        let mut asked = quarter(question);
        let mut words = concepts(asked.as_ref().map_or(question, |found| &found.rest));
        if asked.is_none() && !plan.earlier.is_empty() {
            // "And the revenue?" after a question about a quarter: the plan knows which.
            asked = quarter(&planned.join(" ")).map(|found| Quarter { used: Use::Name, ..found });
        }
        if words.is_empty() {
            words = concepts(&planned.iter().map(without).collect::<Vec<_>>().join(" "));
        }
        Topic { quarter: asked, words, operation }
    }

    /// The plan with the days that fit how the quarter is meant.
    pub(super) fn plan(&self, plan: &SearchPlan) -> SearchPlan {
        let Some(quarter) = &self.quarter else { return plan.clone() };
        let reads = matches!(self.operation, Operation::Answer | Operation::Latest);
        match quarter.used {
            Use::Name => quarter.on_any_day(plan),
            Use::Of if reads => quarter.on_any_day(plan),
            Use::Time if self.operation == Operation::Answer => quarter.and_after(plan),
            _ => plan.clone(),
        }
    }

    /// The plan for what is called by the quarter, which may be from any day.
    pub(super) fn any_day(&self, plan: &SearchPlan) -> SearchPlan {
        self.quarter.as_ref().map_or(plan.clone(), |quarter| quarter.on_any_day(plan))
    }

    /// The same words with every way to write the quarter.
    pub(super) fn spelled(&self, words: &[String]) -> Vec<String> {
        let mut words = words.to_vec();
        if let Some(quarter) = &self.quarter {
            // Those that begin like a year, as "quarter 2", would find every "quarter 2026".
            let alone = [format!("quarter {}", quarter.number), format!("{} quarter", quarter.number)];
            words.extend(quarter.spellings().into_iter().filter(|text| !alone.contains(text)));
        }
        words
    }

    /// True when the quarter is when something was, and not what something is called.
    fn is_time(&self, quarter: &Quarter) -> bool {
        quarter.used == Use::Time || (quarter.used == Use::Of && self.operation == Operation::Extract)
    }

    fn fit(&self, quarter: &Quarter, held: Held, titles: &Titles) -> Fit {
        let names: Vec<&str> = std::iter::once(titles.subject.as_str()).chain(titles.files.iter().map(String::as_str)).collect();
        let quarters: Vec<Quarter> = names.iter().filter_map(|name| super::period::quarter(name)).collect();
        let own = quarters.iter().find(|one| one.number == quarter.number);
        let about = quarters.iter().filter(|one| one.number == quarter.number).find_map(|one| one.year);
        let year = about.unwrap_or_else(|| quarter.year_at(titles.date));
        let other = own.is_none() && !quarters.is_empty() || quarter.year.is_some_and(|wanted| wanted != year);
        let fits = match () {
            () if (held.own || held.files) && !other => 3,
            () if self.is_time(quarter) && quarter.holds(titles.date) => 2,
            () => u32::from(held.own || held.files),
        };
        let subject = titles.subject.trim().to_lowercase();
        let answer = ANSWERS.iter().any(|start| subject.starts_with(start));
        let subject_names = super::period::quarter(&subject).is_some_and(|one| one.number == quarter.number);
        let document = match () {
            () if fits < 3 || answer => 0,
            () if !titles.files.is_empty() && (held.files || subject_names) => 2,
            () => 1,
        };
        let words = held.words.count_ones();
        let names = names.join(" ").to_lowercase();
        Fit {
            order: if self.is_time(quarter) { (fits.min(2), words, fits) } else { (fits, words + 2 * u32::from(document == 2), 0) },
            document,
            titled: own.is_some(),
            year: if quarter.year.is_some() { 0 } else { year },
            named: self.words.iter().filter(|word| names.contains(word.as_str())).count() as u32,
        }
    }

    /// The fit of each message, for a question about a quarter, with the day it is from.
    fn fits(&self, db: Turns, quarter: &Quarter, ids: &[i64]) -> Result<HashMap<i64, (Fit, i64, Held)>> {
        let held = db::ask_held(db, &ids.iter().copied().collect(), &quarter.spellings(), &self.words)?;
        let some: Vec<i64> = held.keys().copied().collect();
        let titles = db::ask_titles(db, &some)?;
        Ok(titles.iter().map(|(id, titles)| (*id, (self.fit(quarter, held[id], titles), titles.date, held[id]))).collect())
    }

    /// The messages with those that are meant first, the others in the order they had, and which
    /// of them are the document itself, so that all of it may be read.
    pub(super) fn sort(&self, db: Turns, mut ids: Vec<i64>) -> Result<(Vec<i64>, HashSet<i64>)> {
        let Some(quarter) = &self.quarter else {
            if self.words.len() > 1 && !self.operation.is_local() {
                let held = db::ask_held(db, &ids.iter().copied().collect(), &[], &self.words)?;
                ids.sort_by_key(|id| held.get(id).is_none_or(|held| (held.words.count_ones() as usize) < self.words.len()));
            }
            return Ok((ids, HashSet::new()));
        };
        let fits = self.fits(db, quarter, &ids)?;
        // Of two documents that fit alike, the later one is the final one.
        ids.sort_by_key(|id| Reverse(fits.get(id).map(|(fit, date, _)| (*fit, if fit.document == 2 { *date } else { 0 }))));
        let first = ids.first().and_then(|id| fits.get(id)).map(|one| one.0).filter(|fit| fit.document == 2);
        let same = |fit: &Fit| first.is_some_and(|first| (fit.document, fit.titled, fit.year, fit.named) == (2, first.titled, first.year, first.named));
        let whole = fits.iter().filter(|(_, one)| same(&one.0)).map(|(id, _)| *id).collect();
        Ok((ids, whole))
    }

    /// The messages that a question to list, to count or to find the latest names by a quarter.
    /// Empty when it names none so, or nothing holds it: then the days of the plan decide.
    pub(super) fn named(&self, db: Turns, filter: &AskFilter) -> Result<Vec<i64>> {
        let Some(quarter) = self.quarter.as_ref().filter(|quarter| quarter.used == Use::Name || (quarter.used == Use::Of && self.operation != Operation::Count)) else {
            return Ok(Vec::new());
        };
        let found = db::ask_newest(db, &self.spelled(&[]), filter)?;
        let fits = self.fits(db, quarter, &found)?;
        let words = |id: &i64| fits[id].2.words.count_ones() as usize;
        let mut found: Vec<i64> = found.into_iter().filter(|id| fits.get(id).is_some_and(|one| one.0.order.0 == 3)).collect();
        let most = found.iter().map(words).max().unwrap_or(0);
        let list = self.operation == Operation::List;
        let wanted = if list { most.max(self.words.len().min(1)) } else { self.words.len() };
        found.retain(|id| words(id) == wanted);
        (found, _) = self.sort(db, found)?;
        if self.operation == Operation::Latest {
            let best = found.first().map(|id| fits[id].0);
            found.retain(|id| Some(fits[id].0) == best);
        }
        Ok(found)
    }

    /// True when the days of the plan also find what is asked for, as for "invoices for Q3".
    pub(super) fn is_also_dated(&self) -> bool {
        self.operation == Operation::List && self.quarter.as_ref().is_some_and(|quarter| quarter.used == Use::Of)
    }
}

#[cfg(test)]
mod tests {
    use super::super::evaluation::{add, attach, empty, words, Mail, LENA};
    use super::*;

    fn mail(id: i64, day: &'static str, subject: &'static str, body: &'static str) -> Mail<'static> {
        Mail { id, thread: "t", day, from: LENA, to: "Katy Reid", folder: 10, subject, body }
    }

    fn plan(operation: Operation) -> SearchPlan {
        SearchPlan { operation, words: words(&["report"]), ..Default::default() }
    }

    #[test]
    fn a_word_is_cut_to_what_its_forms_share() {
        for (word, cut) in [("reports", "report"), ("invoices", "invoic"), ("invoice", "invoic"), ("sales", "sales"), ("tax", "tax"), ("berichtes", "bericht")] {
            assert_eq!(stem(word), cut);
        }
        assert_eq!(concepts("Please find the latest finance reports"), ["financ", "report"]);
    }

    #[test]
    fn the_document_stands_before_talk_about_it_and_before_another_quarter() {
        let conn = empty();
        add(&conn, mail(1, "2026-11-20", "Re: Q3 finance report", "Thanks for the Q3 finance report."));
        add(&conn, mail(2, "2026-10-15", "Q3 finance report", "Attached."));
        add(&conn, mail(3, "2026-07-15", "Q2 finance report", "Better than Q3 finance report of last year."));
        add(&conn, mail(4, "2025-10-15", "Q3 finance report", "Attached."));
        for (id, name) in [(2, "Q3-2026.pdf"), (3, "Q2-2026.pdf"), (4, "Q3-2025.pdf")] {
            attach(&conn, id, name, Some(1), "The finance report.");
        }
        let sorted = |question: &str| Topic::of(question, &plan(Operation::Answer)).sort((&conn).into(), vec![1, 3, 4, 2]).unwrap();
        assert_eq!(sorted("Q3 finance report"), (vec![2, 4, 1, 3], HashSet::from([2])));
        let (ids, whole) = sorted("Q3 2025 finance report");
        assert_eq!((ids[0], whole), (4, HashSet::from([4])));
        // Without a quarter only the messages with every word move, and none is read whole.
        assert_eq!(sorted("finance report").1, HashSet::new());
    }

    #[test]
    fn the_latest_of_a_quarter_is_the_document_called_so() {
        let conn = empty();
        add(&conn, mail(1, "2026-12-01", "Lunch", "We can speak about the Q3 report."));
        add(&conn, mail(2, "2026-10-15", "Q3 report", "Attached."));
        attach(&conn, 2, "Q3-2026.pdf", Some(1), "The report.");
        let plan = plan(Operation::Latest);
        let filter = AskFilter::default();
        let named = |question: &str| Topic::of(question, &plan).named((&conn).into(), &filter).unwrap();
        assert_eq!(named("the latest Q3 report"), [2]);
        assert!(named("the latest report").is_empty());
    }
}
