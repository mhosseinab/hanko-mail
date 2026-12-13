//! The quarter a question or a title names, as "Q3 2026", "third quarter", "3. Quartal" or "July to
//! September". It is worked out here and not by a model: a report about a quarter is sent after it,
//! so the days of the quarter are the wrong days to look for it.

use chrono::{Datelike, Duration, NaiveDate};

use super::prompts::SearchPlan;

/// How far a model may be off with the first or the last day of a quarter.
const DAYS_OFF: i64 = 3;
/// How long after a quarter mail about it is still looked for.
const DAYS_AFTER: i64 = 180;

const ORDINALS: [&[&str]; 4] = [
    &["1", "first", "1st", "erstes", "ersten", "erste", "premier", "1er"],
    &["2", "second", "2nd", "zweites", "zweiten", "zweite", "deuxième", "deuxieme", "2e", "2ème"],
    &["3", "third", "3rd", "drittes", "dritten", "dritte", "troisième", "troisieme", "3e", "3ème"],
    &["4", "fourth", "4th", "viertes", "vierten", "vierte", "quatrième", "quatrieme", "4e", "4ème"],
];
const NOUNS: &[&str] = &["quarter", "quartal", "quartals", "trimestre"];
/// In English, short, in German and in French, then other ways.
const FIRST_MONTHS: [&[&str]; 4] = [
    &["january", "jan", "januar", "janvier"],
    &["april", "apr", "april", "avril"],
    &["july", "jul", "juli", "juillet"],
    &["october", "oct", "oktober", "okt", "octobre"],
];
const LAST_MONTHS: [&[&str]; 4] = [
    &["march", "mar", "märz", "mars"],
    &["june", "jun", "juni", "juin"],
    &["september", "sep", "september", "septembre", "sept"],
    &["december", "dec", "dezember", "dez", "décembre"],
];
const UNTIL: &[&str] = &["to", "until", "till", "through", "bis", "à", "au"];
const ARTICLES: &[&str] = &["the", "dem", "der", "des", "den", "das", "le", "la", "l"];
const IN: &[&str] = &["in", "im", "during", "within", "since", "seit", "während", "pendant", "depuis", "en", "au"];
const OF: &[&str] = &["for", "of", "from", "für", "von", "vom", "aus", "pour", "du", "de"];
/// What may follow a quarter that says when something was, and is not the name of a thing.
const AFTER: &[&str] = &[
    "to", "for", "by", "with", "and", "or", "at", "from", "about", "on", "as", "that", "which", "please", "did", "was",
    "were", "is", "are", "have", "has", "compared", "an", "bei", "von", "mit", "für", "und", "à", "pour", "par", "avec", "chez", "et",
];

/// How a question uses the quarter it names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Use {
    /// As the name of a thing: "the Q3 finance report".
    Name,
    /// Either of them: "invoices for Q3", "the report of Q3".
    Of,
    /// As the time when something was: "what was revenue in Q3?".
    Time,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Quarter {
    /// From 1 to 4.
    pub(super) number: usize,
    pub(super) year: Option<i32>,
    pub(super) used: Use,
    /// The other words of the text.
    pub(super) rest: String,
}

fn among(words: &[&str], word: Option<&String>) -> bool {
    word.is_some_and(|word| words.contains(&word.as_str()))
}

fn index(lists: &[&[&str]; 4], word: Option<&String>) -> Option<usize> {
    lists.iter().position(|list| among(list, word)).map(|n| n + 1)
}

/// A year in four digits, or after "fy" in two.
fn year(word: Option<&String>) -> Option<i32> {
    let word = word?;
    let digits = word.strip_prefix("fy").unwrap_or(word);
    let digits = if digits.len() == 2 && digits != word { format!("20{digits}") } else { digits.to_string() };
    (digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit())).then(|| digits.parse().ok())?.filter(|year| (1990..2100).contains(year))
}

/// "q3" and "3q", also with the year grown onto it as in "2026q3".
fn short(word: &str) -> Option<(usize, Option<i32>)> {
    let number = |text: &str| text.parse().ok().filter(|n| text.len() == 1 && (1..=4).contains(n));
    if let Some(n) = word.strip_prefix('q').and_then(number).or(word.strip_suffix('q').and_then(number)) {
        return Some((n, None));
    }
    let (before, after) = word.split_once('q')?;
    if let Some(found) = year(Some(&before.to_string())) {
        return Some((number(after)?, Some(found)));
    }
    let (n, rest) = (after.get(..1)?, after.get(1..)?);
    before.is_empty().then_some((number(n)?, Some(year(Some(&rest.to_string()))?)))
}

/// The quarter that begins at a word, its year when it is part of it, and how many words it takes.
fn starts(words: &[String]) -> Option<(usize, Option<i32>, usize)> {
    let (first, second) = (words.first(), words.get(1));
    if let Some((number, year)) = short(first?) {
        return Some((number, year, 1));
    }
    if among(NOUNS, second) {
        return Some((index(&ORDINALS, first)?, None, 2));
    }
    if among(NOUNS, first) {
        let digit = second.filter(|word| word.len() == 1);
        return Some((index(&ORDINALS, digit)?, None, 2));
    }
    let number = index(&FIRST_MONTHS, first)?;
    let last = 1 + usize::from(among(UNTIL, second));
    (index(&LAST_MONTHS, words.get(last)) == Some(number)).then_some((number, None, last + 1))
}

/// The quarter a text names. None when it names two: then it is about neither alone.
pub(super) fn quarter(text: &str) -> Option<Quarter> {
    let mut plain = text.to_lowercase();
    // A year as in Q3'26.
    for mark in ["'", "’"] {
        plain = plain.replace(mark, " fy");
    }
    let words: Vec<String> = plain.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(String::from).collect();
    let mut found: Option<Quarter> = None;
    let (mut at, mut used) = (0, vec![false; words.len()]);
    while at < words.len() {
        let Some((number, grown, length)) = starts(&words[at..]) else {
            at += 1;
            continue;
        };
        let (mut from, mut to) = (at, at + length);
        let mut named = grown;
        if named.is_none() {
            let skip = usize::from(among(OF, words.get(to)));
            if let Some(after) = year(words.get(to + skip)) {
                (named, to) = (Some(after), to + skip + 1);
            } else if let Some(before) = at.checked_sub(1).and_then(|n| year(words.get(n))) {
                (named, from) = (Some(before), at - 1);
            }
        }
        used[from..to].fill(true);
        match &mut found {
            None => found = Some(Quarter { number, year: named, used: how(&words, from, to), rest: String::new() }),
            Some(one) if one.number != number || (named.is_some() && one.year.is_some() && one.year != named) => return None,
            Some(one) => one.year = one.year.or(named),
        }
        at = to;
    }
    let mut found = found?;
    let rest: Vec<&str> = words.iter().zip(&used).filter(|(_, used)| !**used).map(|(word, _)| word.as_str()).collect();
    found.rest = rest.join(" ");
    Some(found)
}

fn how(words: &[String], from: usize, to: usize) -> Use {
    let article = usize::from(from > 0 && among(ARTICLES, words.get(from - 1)));
    let before = (from - article).checked_sub(1).and_then(|n| words.get(n));
    let ends = to == words.len() || among(AFTER, words.get(to));
    match () {
        () if ends && among(IN, before) => Use::Time,
        () if ends && among(OF, before) => Use::Of,
        () => Use::Name,
    }
}

impl Quarter {
    /// The ways mail and files write it, as the index looks them up.
    pub(super) fn spellings(&self) -> Vec<String> {
        let n = self.number;
        let pick = |lists: &[&[&str]; 4], at: usize| lists[n - 1][at].to_string();
        let mut all = vec![format!("q{n}"), format!("{n}q"), format!("quarter {n}")];
        all.extend(ORDINALS[n - 1].iter().flat_map(|one| NOUNS.iter().filter(|noun| **noun != "quartals").map(move |noun| format!("{one} {noun}"))));
        // The months in English, short, German and French.
        for (at, until) in [(0, "to"), (1, "to"), (2, "bis"), (3, "à")] {
            let (first, last) = (pick(&FIRST_MONTHS, at.min(FIRST_MONTHS[n - 1].len() - 1)), pick(&LAST_MONTHS, at.min(LAST_MONTHS[n - 1].len() - 1)));
            all.extend([format!("{first} {last}"), format!("{first} {until} {last}")]);
        }
        all.extend(self.year.iter().flat_map(|year| [format!("{year}q{n}"), format!("q{n}{year}")]));
        all.sort();
        all.dedup();
        all
    }

    /// The year of the latest such quarter that had begun at a time.
    pub(super) fn year_at(&self, seconds: i64) -> i32 {
        let day = chrono::DateTime::from_timestamp(seconds, 0).unwrap_or_default().with_timezone(&chrono::Local);
        day.year() - i32::from((day.month() as usize) < self.number * 3 - 2)
    }

    /// True when a time is within such a quarter, of the named year if one is.
    pub(super) fn holds(&self, seconds: i64) -> bool {
        let day = chrono::DateTime::from_timestamp(seconds, 0).unwrap_or_default().with_timezone(&chrono::Local);
        day.month0() as usize / 3 + 1 == self.number && self.year.is_none_or(|year| year == day.year())
    }

    fn days(&self, year: i32) -> Option<(NaiveDate, NaiveDate)> {
        let first = NaiveDate::from_ymd_opt(year, self.number as u32 * 3 - 2, 1)?;
        Some((first, first.checked_add_months(chrono::Months::new(3))?.pred_opt()?))
    }

    /// True when the days of a plan are those of this quarter, in whatever year.
    fn is_when(&self, plan: &SearchPlan) -> bool {
        let close = |text: &str, pick: fn((NaiveDate, NaiveDate)) -> NaiveDate| match day(text) {
            None => text.trim().is_empty(),
            Some(day) => (-1..=1).filter_map(|n| self.days(day.year() + n)).any(|days| (day - pick(days)).num_days().abs() <= DAYS_OFF),
        };
        !(plan.after.trim().is_empty() && plan.before.trim().is_empty()) && close(&plan.after, |days| days.0) && close(&plan.before, |days| days.1)
    }

    /// The plan without the days of the quarter: what is named after it may be from any day.
    pub(super) fn on_any_day(&self, plan: &SearchPlan) -> SearchPlan {
        let mut plan = plan.clone();
        if self.is_when(&plan) {
            (plan.after, plan.before) = Default::default();
        }
        plan
    }

    /// The plan with time for mail that looks back at the quarter.
    pub(super) fn and_after(&self, plan: &SearchPlan) -> SearchPlan {
        let mut plan = plan.clone();
        if let Some(last) = day(&plan.before).filter(|_| self.is_when(&plan)) {
            plan.before = (last + Duration::days(DAYS_AFTER)).to_string();
        }
        plan
    }
}

fn day(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(text: &str) -> Option<(usize, Option<i32>, Use)> {
        quarter(text).map(|q| (q.number, q.year, q.used))
    }

    #[test]
    fn a_quarter_is_read_however_it_is_written() {
        for text in ["Q3 2026", "q3'26", "Q3’26", "Q3/2026", "2026 Q3", "2026Q3", "Q32026", "3Q 2026", "FY26 Q3", "third quarter of 2026", "3rd quarter 2026",
            "Quarter 3 2026", "3. Quartal 2026", "dritten Quartal 2026", "3e trimestre 2026", "troisième trimestre 2026", "Q3-2026-finance-report.pdf",
            "July - September 2026", "Jul–Sep 2026", "Juli bis September 2026", "Q3 report (third quarter 2026)"] {
            assert_eq!(quarter(text).map(|q| (q.number, q.year)), Some((3, Some(2026))), "{text}");
        }
        for text in ["", "Q5 report", "quarterly report", "three quarters", "Q30", "July", "July to August", "Q2 and Q3", "Q3 2025 against Q3 2026", "faq3"] {
            assert_eq!(named(text), None, "{text}");
        }
        assert_eq!(named("Q1 report").map(|q| q.0), Some(1));
        // Another number after it is not its year.
        assert_eq!(named("Q3 report, 1200 francs").unwrap().1, None);
    }

    #[test]
    fn a_question_means_a_thing_or_a_time() {
        for (text, used) in [
            ("find the Q3 finance report", Use::Name), ("what was revenue in the Q3 finance report", Use::Name), ("Q3 finance report", Use::Name),
            ("revenue in Q3", Use::Time), ("What was revenue in Q3 2026?", Use::Time), ("what did we spend during the third quarter with Acme", Use::Time), ("Umsatz im 3. Quartal", Use::Time),
            ("invoices for Q3", Use::Of), ("the finance report of the third quarter", Use::Of),
        ] {
            assert_eq!(named(text).map(|q| q.2), Some(used), "{text}");
        }
        assert_eq!(quarter("What was revenue in Q3 2026?").unwrap().rest, "what was revenue in");
    }

    #[test]
    fn the_days_of_the_quarter_are_dropped_or_made_longer_and_others_kept() {
        let plan = |after: &str, before: &str| SearchPlan { after: after.into(), before: before.into(), ..Default::default() };
        let days = |plan: SearchPlan| (plan.after, plan.before);
        let q3 = quarter("Q3").unwrap();
        for (after, before) in [("2026-07-01", "2026-09-30"), ("2025-07-01", "2025-10-01"), ("2026-07-01", ""), ("", "2026-09-30")] {
            assert_eq!(days(q3.on_any_day(&plan(after, before))), Default::default(), "{after} {before}");
        }
        for (after, before) in [("2026-07-01", "2026-07-31"), ("2026-10-01", ""), ("", ""), ("2026-08-01", "2026-09-30")] {
            assert_eq!(q3.on_any_day(&plan(after, before)), plan(after, before));
            assert_eq!(q3.and_after(&plan(after, before)), plan(after, before));
        }
        let longer = q3.and_after(&plan("2026-07-01", "2026-09-30"));
        assert_eq!(longer, plan("2026-07-01", "2027-03-29"));
        assert_eq!(q3.and_after(&longer), longer);
        assert_eq!(days(quarter("Q4").unwrap().on_any_day(&plan("2026-10-01", "2027-01-01"))), Default::default());
    }

    #[test]
    fn mail_without_a_year_is_about_the_latest_such_quarter() {
        let at = |day: &str| super::super::text::day_start(day).unwrap();
        let (q3, q4) = (quarter("Q3").unwrap(), quarter("Q4").unwrap());
        assert_eq!((q3.year_at(at("2026-10-14")), q3.year_at(at("2026-03-01")), q4.year_at(at("2027-01-20"))), (2026, 2025, 2026));
    }

    #[test]
    fn it_is_looked_for_in_the_ways_it_is_written() {
        let all = quarter("Q3 2026").unwrap().spellings();
        for one in ["q3", "3q", "third quarter", "3 quartal", "july september", "july to september", "jul sep", "juli bis september", "2026q3"] {
            assert!(all.contains(&one.to_string()), "{one}");
        }
        assert!(all.len() < 64);
        assert!((1..=4).all(|n| !quarter(&format!("Q{n}")).unwrap().spellings().is_empty()));
    }
}
