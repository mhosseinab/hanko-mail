//! The short facts a model takes from each part of a large set of messages, and how one answer is
//! worded from them. Which message a fact comes from is kept here, never by the model alone.

use std::sync::OnceLock;

use regex::Regex;
use serde_json::{Map, Value};

use super::answer::Check;
use super::ask::{earlier_questions, year_note};
use super::checks::{read_answer, source_of, Sent};
use super::prompts::ABOUT_THE_MAIL;
use super::text::objects;

/// How many characters of facts go into one request: about what six messages take.
pub(super) const CHARS_OF_FACTS: usize = 12_000;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Fact {
    /// The numbers of the messages it comes from. Empty when the model named none.
    pub(super) sources: Vec<usize>,
    /// With the placeholders still in it, and without any number of a message.
    pub(super) text: String,
}

pub(super) fn facts_instruction() -> String {
    format!("You collect what the numbered mail given to you says about a question, for the person whose mail it is. Use only this mail. It is one part of a larger set: do not answer the question, and do not say that something is missing. {ABOUT_THE_MAIL} Answer with one JSON object and nothing else: {{\"facts\": [{{\"source\": 1, \"fact\": \"\", \"quote\": \"\"}}]}}. \"source\": the number of the message. \"fact\": one short sentence in the language of the question, with its names, days and numbers. \"quote\": the words of the message that say so, copied word for word and never translated. If the mail says nothing about the question, \"facts\" is empty.")
}

pub(super) fn shorten_instruction() -> String {
    format!("You shorten a numbered list of facts that were taken from mail to answer a question. Join the ones that belong together into one short sentence that keeps every name, day and number the question needs. {ABOUT_THE_MAIL} Answer with one JSON object and nothing else: {{\"facts\": [{{\"joins\": [1, 2], \"fact\": \"\"}}]}}. \"joins\": the numbers of the facts it is made from. \"fact\": the sentence, in the language of the question. Every fact of the list belongs to one of yours.")
}

pub(super) fn wording_instruction() -> String {
    format!("You answer a question from facts that were taken from mail, for the person whose mail it is. Use only these facts. The numbers in square brackets after a fact, like [1], name the messages it comes from: put them after what you take from it. If the facts do not hold the answer, say so in one sentence. Answer in the language of the question, in a few short sentences. {ABOUT_THE_MAIL}")
}

/// The text of a request about facts, before it is masked.
pub(super) fn facts_text(question: &str, earlier: &[String], facts: &[String]) -> String {
    format!("The question: {}\n{}\n{}The facts:\n\n{}\n", question.trim(), year_note(question), earlier_questions(earlier), facts.join("\n"))
}

/// The numbers of messages as they stand in a text: "[3]" or "[3, 4]".
fn numbers() -> &'static Regex {
    static NUMBERS: OnceLock<Regex> = OnceLock::new();
    NUMBERS.get_or_init(|| Regex::new(r"\s*\[(\d+(?:[,;\s]+\d+)*)\]").unwrap())
}

/// The messages a text names.
pub(super) fn cited(text: &str) -> Vec<usize> {
    let groups = numbers().captures_iter(text);
    let mut cited: Vec<usize> =
        groups.flat_map(|found| found[1].split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect::<Vec<_>>()).collect();
    cited.sort_unstable();
    cited.dedup();
    cited
}

/// A fact on one line, without the numbers in it: where it comes from is added by `lines`.
fn fact(sources: Vec<usize>, text: &str) -> Option<Fact> {
    let text = numbers().replace_all(text, "");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(Fact { sources, text })
}

/// The entries of the list "facts", or those with this field when there is no whole list.
fn entries(answer: &str, field: &str) -> Option<Vec<Map<String, Value>>> {
    let objects = objects(answer);
    let lists: Vec<&Vec<Value>> = objects.iter().filter_map(|object| object.get("facts")?.as_array()).collect();
    if !lists.is_empty() {
        return Some(lists.into_iter().flatten().filter_map(|entry| entry.as_object().cloned()).collect());
    }
    let loose: Vec<_> = objects.into_iter().filter(|object| object.contains_key(field)).collect();
    (!loose.is_empty() || answer.contains("\"facts\"")).then_some(loose)
}

/// The facts of one part, and the quotes given for them. An answer in another form is taken line by line.
pub(super) fn read_facts(answer: &str, sent: &Sent) -> (Vec<Fact>, Vec<Check>) {
    let Some(entries) = entries(answer, "fact") else {
        let said = read_answer(answer, sent);
        let line = |line: &str| {
            let sources = cited(line).into_iter().filter(|&source| sent.has(source)).collect();
            fact(sources, line.trim_start().trim_start_matches(['-', '*', '•']))
        };
        return (said.text.lines().filter_map(line).collect(), said.checks);
    };
    let (mut facts, mut checks) = (Vec::new(), Vec::new());
    for entry in entries {
        let text = |name: &str| entry.get(name).and_then(Value::as_str).unwrap_or_default().trim();
        let source = Some(source_of(entry.get("source"))).filter(|&source| sent.has(source));
        let Some(fact) = fact(source.into_iter().collect(), text("fact")) else { continue };
        facts.push(fact);
        if let Some(source) = source.filter(|_| !text("quote").is_empty()) {
            let quote = text("quote").to_string();
            checks.push(Check { source, confirmed: sent.holds(source, &quote), quote });
        }
    }
    (facts, checks)
}

/// Each fact with the messages it comes from after it.
pub(super) fn lines(facts: &[Fact]) -> Vec<String> {
    let line = |fact: &Fact| {
        let numbers: String = fact.sources.iter().map(|source| format!("[{source}]")).collect();
        format!("{} {numbers}", fact.text).trim_end().to_string()
    };
    facts.iter().map(line).collect()
}

pub(super) fn size(facts: &[Fact]) -> usize {
    lines(facts).iter().map(|line| line.chars().count()).sum()
}

/// The facts in groups of at most `most` characters, in order. One that is longer stands alone.
pub(super) fn groups(facts: &[Fact], most: usize) -> Vec<Vec<Fact>> {
    let mut groups: Vec<Vec<Fact>> = Vec::new();
    let mut full = most;
    for fact in facts {
        let own = size(std::slice::from_ref(fact));
        match groups.last_mut() {
            Some(group) if full + own <= most => {
                group.push(fact.clone());
                full += own;
            }
            _ => {
                groups.push(vec![fact.clone()]);
                full = own;
            }
        }
    }
    groups
}

/// A group as the model shortened it. A fact it left out stays as it was, and so does one that
/// names no message: joined with others it would seem to come from theirs.
pub(super) fn shortened(group: &[Fact], answer: &str) -> Vec<Fact> {
    let mut used = vec![false; group.len()];
    let mut shorter = Vec::new();
    for entry in entries(answer, "joins").unwrap_or_default() {
        let joins: Vec<usize> = match entry.get("joins") {
            Some(Value::Array(joins)) => joins.iter().map(|join| source_of(Some(join))).collect(),
            one => vec![source_of(one)],
        };
        let joined: Option<Vec<&Fact>> =
            joins.iter().map(|join| group.get(join.checked_sub(1)?).filter(|fact| !fact.sources.is_empty())).collect();
        let Some(joined) = joined.filter(|joined| !joined.is_empty()) else { continue };
        let mut sources: Vec<usize> = joined.iter().flat_map(|fact| fact.sources.clone()).collect();
        sources.sort_unstable();
        sources.dedup();
        let Some(fact) = fact(sources, entry.get("fact").and_then(Value::as_str).unwrap_or_default()) else { continue };
        shorter.push(fact);
        joins.iter().for_each(|join| used[join - 1] = true);
    }
    shorter.extend(group.iter().zip(used).filter(|(_, used)| !used).map(|(fact, _)| fact.clone()));
    shorter
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREE: &str = "[3] From: A\n\n";
    const FOUR: &str = "[4] From: B\n\n";

    fn sent() -> Sent {
        let text = format!("{THREE}The rent is 900 francs.\n\n{FOUR}The boat leaves at 9:30.");
        Sent::new(&text, &[THREE.into(), FOUR.into()], 3)
    }

    fn fact(sources: &[usize], text: &str) -> Fact {
        Fact { sources: sources.into(), text: text.into() }
    }

    #[test]
    fn facts_keep_their_message_and_their_quote_is_checked() {
        let answer = r#"{"facts": [{"source": 3, "fact": "The rent [4] is 900 [NAME_1]", "quote": "rent is 900 francs"}, {"source": 4, "fact": "Leaves\nat 10:30.", "quote": "leaves at 10:30"}, {"source": 9, "fact": "The moon is full.", "quote": "full"}, {"source": 3, "fact": " ", "quote": "rent"}]}"#;
        let (facts, checks) = read_facts(answer, &sent());
        // The number of a message inside a fact is not the app's, so it does not stay.
        assert_eq!(facts, [fact(&[3], "The rent is 900 [NAME_1]"), fact(&[4], "Leaves at 10:30."), fact(&[], "The moon is full.")]);
        assert_eq!(checks.iter().map(|c| (c.source, c.confirmed)).collect::<Vec<_>>(), [(3, true), (4, false)]);
        assert_eq!(lines(&facts), ["The rent is 900 [NAME_1] [3]", "Leaves at 10:30. [4]", "The moon is full."]);
        assert_eq!(read_facts(r#"{"facts": []}"#, &sent()).0, []);
    }

    #[test]
    fn facts_in_another_form_are_read_line_by_line() {
        let (facts, _) = read_facts("- The rent is 900 francs [3].\n\n* Both are due [3][4], soon [8]\nNothing else.", &sent());
        assert_eq!(facts, [fact(&[3], "The rent is 900 francs."), fact(&[3, 4], "Both are due, soon"), fact(&[], "Nothing else.")]);
        let (facts, checks) = read_facts(r#"{"text": "The rent is 900 [3].", "quotes": [{"source": 3, "quote": "900 francs"}]}"#, &sent());
        assert_eq!((facts, checks.len()), (vec![fact(&[3], "The rent is 900.")], 1));
        // Cut off in the middle: the whole ones count.
        let (facts, _) = read_facts(r#"{"facts": [{"source": 3, "fact": "Rent.", "quote": "x"}, {"source": 4, "fa"#, &sent());
        assert_eq!(facts, [fact(&[3], "Rent.")]);
    }

    #[test]
    fn shortened_facts_keep_every_message_and_none_is_lost() {
        let group = [fact(&[1], "a"), fact(&[2], "b"), fact(&[3], "c"), fact(&[], "nobody said so")];
        // 1 and 2 were joined, 3 was forgotten, and one that names no fact is not taken.
        let answer = r#"{"facts": [{"joins": [1, 2], "fact": "a and b [9]"}, {"joins": [7], "fact": "made up"}, {"fact": "made up too"}]}"#;
        assert_eq!(shortened(&group, answer), [fact(&[1, 2], "a and b"), fact(&[3], "c"), fact(&[], "nobody said so")]);
        // A fact without a message must not get one by being joined with one that has.
        let mixed = r#"{"facts": [{"joins": [3, 4], "fact": "c, and nobody said so"}]}"#;
        assert_eq!(shortened(&group, mixed), group);
        assert_eq!(shortened(&group, "I cannot."), group);
    }

    #[test]
    fn groups_stay_under_the_size_and_hold_every_fact() {
        let facts: Vec<Fact> = (1..=5).map(|n| fact(&[n], &"x".repeat(40))).collect();
        let groups = groups(&facts, 100);
        assert_eq!(groups.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 1]);
        assert_eq!(groups.concat(), facts);
        assert_eq!(super::groups(&facts, 10).len(), 5);
    }
}
