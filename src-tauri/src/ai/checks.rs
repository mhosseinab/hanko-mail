//! Checks what a model says against the text it was sent: a quote counts as confirmed only when it
//! stands in the very message it is said to come from. Nothing is hidden, it is only marked.

use serde_json::Value;

use super::answer::Check;
use super::text::objects;

/// A quote shorter than this says nothing about where it comes from.
const SHORTEST_QUOTE: usize = 3;

/// The text of a request as it left, message by message.
pub(super) struct Sent {
    first: usize,
    /// None where it cannot be told which text belongs to the message.
    sections: Vec<Option<Section>>,
}

struct Section {
    text: String,
    /// The same text with case, spaces and marks evened out.
    even: Vec<char>,
}

/// An answer taken apart, with the placeholders still in it.
pub(super) struct Said {
    pub(super) text: String,
    pub(super) checks: Vec<Check>,
}

impl Sent {
    /// `heads` are the first lines of each message, numbered from `first`. A message starts where
    /// its first lines stand, if they stand there once: the user may have changed the text, and a
    /// message may hold lines made to look like the start of another one.
    pub(super) fn new(text: &str, heads: &[String], first: usize) -> Sent {
        let starts: Vec<Option<usize>> = heads.iter().map(|head| only_place(text, head.trim_end())).collect();
        let section = |n: usize| {
            let start = starts[n]?;
            if n + 1 < starts.len() {
                starts[n + 1]?;
            }
            let end = starts.iter().flatten().copied().filter(|&at| at > start).min().unwrap_or(text.len());
            let text = text[start..end].to_string();
            Some(Section { even: evened(&text), text })
        };
        Sent { first, sections: (0..heads.len()).map(section).collect() }
    }

    fn section(&self, source: usize) -> Option<&Section> {
        self.sections.get(source.checked_sub(self.first)?)?.as_ref()
    }

    /// The text of a message as it was sent.
    pub(super) fn text(&self, source: usize) -> &str {
        self.section(source).map_or("", |section| &section.text)
    }

    pub(super) fn has(&self, source: usize) -> bool {
        (self.first..self.first + self.sections.len()).contains(&source)
    }

    /// Whether the quote stands in this message, as whole words and whole numbers.
    pub(super) fn holds(&self, source: usize, quote: &str) -> bool {
        let Some(section) = self.section(source) else { return false };
        let quote = evened(quote);
        let outer = |c: &char| matches!(c, ' ' | '"' | '\'' | '.' | '…');
        let start = quote.iter().take_while(|c| outer(c)).count();
        let end = quote.len() - quote[start..].iter().rev().take_while(|c| outer(c)).count();
        let quote = &quote[start..end];
        let text = &section.even;
        quote.len() >= SHORTEST_QUOTE
            && quote.iter().any(|c| c.is_alphanumeric())
            && text.windows(quote.len()).enumerate().any(|(at, part)| part == quote && whole(text, at, at + quote.len()))
    }
}

fn only_place(text: &str, head: &str) -> Option<usize> {
    let mut places = text.match_indices(head);
    let (at, _) = places.next()?;
    places.next().is_none().then_some(at)
}

/// Text with case, spaces, quote marks and dashes evened out, so that only the words count.
fn evened(text: &str) -> Vec<char> {
    let mut even: Vec<char> = Vec::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{ad}' => continue,
            '‘' | '’' | '‚' | '‛' | '`' | '´' => '\'',
            '“' | '”' | '„' | '‟' | '«' | '»' => '"',
            '‐'..='―' | '−' => '-',
            c if c.is_whitespace() || c.is_control() => ' ',
            c => c,
        };
        if c != ' ' || even.last().is_some_and(|&last| last != ' ') {
            even.push(c);
        }
    }
    even
}

/// Whether `start..end` cuts no word and no number apart, and drops no minus sign.
fn whole(text: &[char], start: usize, end: usize) -> bool {
    let at = |n: Option<usize>| n.and_then(|n| text.get(n)).copied().unwrap_or(' ');
    let before = |n: usize| at(start.checked_sub(n));
    let after = |n: usize| at(Some(end + n - 1));
    // Scripts without capital letters are often written without spaces: any part of them is a word.
    let joined = |a: char, b: char| (a.is_lowercase() || a.is_numeric()) && (b.is_lowercase() || b.is_numeric());
    let digit = |c: char| c.is_numeric();
    let mark = |c: char| matches!(c, '.' | ',' | '\'');
    let group = |from: usize, to: usize| to - from == 3 && text[from..to].iter().all(|&c| digit(c));
    let (first, last) = (text[start], text[end - 1]);
    let lead = text[start..end].iter().take_while(|&&c| digit(c)).count();
    let next = text.get(end + 1..).unwrap_or_default().iter().take_while(|&&c| digit(c)).count();
    let cut_before = joined(before(1), first)
        || digit(first) && mark(before(1)) && digit(before(2))
        || before(1) == ' ' && digit(before(2)) && group(start, start + lead)
        || before(1) == '-' && !before(2).is_alphanumeric() && text[start..end].iter().take(5).any(|&c| digit(c));
    let cut_after = joined(last, after(1))
        || digit(last) && mark(after(1)) && digit(after(2))
        || digit(last) && after(1) == ' ' && group(end + 1, end + 1 + next)
        || digit(last) && after(1) == '-' && !after(2).is_alphanumeric();
    !cut_before && !cut_after
}

/// Read the answer to a question. Small models do not always keep to the form: an answer without
/// it is taken as it is, and one that was cut off is shown as far as it came.
pub(super) fn read_answer(answer: &str, sent: &Sent) -> Said {
    let objects = objects(answer);
    let whole = objects.iter().find(|object| object.get("text").is_some_and(Value::is_string));
    let quotes: Vec<&Value> = match whole {
        Some(object) => object.get("quotes").and_then(Value::as_array).map(|quotes| quotes.iter().collect()).unwrap_or_default(),
        None => Vec::new(),
    };
    let said = |source: Option<&Value>, quote: Option<&Value>| {
        let source = source_of(source);
        let quote = quote?.as_str()?.trim();
        (sent.has(source) && !quote.is_empty()).then(|| Check { source, quote: quote.into(), confirmed: sent.holds(source, quote) })
    };
    let checks = match whole {
        Some(_) => quotes.iter().filter_map(|q| said(q.get("source"), q.get("quote"))).collect(),
        None => objects.iter().filter_map(|q| said(q.get("source"), q.get("quote"))).collect(),
    };
    let text = whole
        .and_then(|object| object["text"].as_str().map(str::to_string))
        .or_else(|| cut_off_text(answer))
        .unwrap_or_else(|| answer.to_string());
    Said { text: text.trim().to_string(), checks }
}

/// The text of an answer whose JSON ends too early.
fn cut_off_text(answer: &str) -> Option<String> {
    let rest = answer.split_once("\"text\"")?.1.trim_start().strip_prefix(':')?.trim_start();
    rest.strip_prefix('"')?;
    let rest = rest.replace(char::is_control, " ");
    let read = |json: &str| serde_json::Deserializer::from_str(json).into_iter::<String>().next()?.ok();
    read(&rest).or_else(|| read(&format!("{}\"", rest.trim_end_matches('\\'))))
}

/// Whether an answer holds the start of this list but not the whole of it.
pub(super) fn broke_off(answer: &str, list: &str) -> bool {
    answer.contains(&format!("\"{list}\"")) && !objects(answer).iter().any(|object| object.get(list).is_some_and(Value::is_array))
}

/// The number of a message as a model writes it: 1, "1" or "[1]". 0 when there is none.
pub(super) fn source_of(value: Option<&Value>) -> usize {
    match value {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as usize,
        Some(Value::String(text)) => text.trim_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "[1] From: [NAME_1]\nDate: 2 May\nSubject: Rent\n\n";
    const TWO: &str = "[2] From: [NAME_2]\nDate: 3 May\nSubject: Boat\n\n";

    fn sent(one: &str, two: &str) -> Sent {
        let text = format!("The question: When?\n\nThe mail:\n\n{ONE}{one}\n\n---\n\n{TWO}{two}");
        Sent::new(&text, &[ONE.into(), TWO.into()], 1)
    }

    #[test]
    fn a_quote_is_confirmed_only_in_the_message_it_cites() {
        let sent = sent("The rent is due on 5 May.", "The boat leaves at [NAME_2]'s house.");
        assert!(sent.holds(1, "rent is due on 5 May"));
        assert!(!sent.holds(2, "rent is due on 5 May"));
        assert!(sent.holds(2, "The boat leaves at [NAME_2]'s house."));
        // The first lines of a message are part of what it says; the question is not.
        assert!(sent.holds(1, "Subject: Rent"));
        assert!(!sent.holds(1, "When?"));
        assert!(!sent.holds(0, "rent is due") && !sent.holds(3, "rent is due"));
    }

    #[test]
    fn spaces_case_and_marks_make_no_difference_but_words_and_digits_do() {
        let sent = sent("She said: “Don’t  pay\nCHF 1,234.50 – yet”.\nCafé, 会議は木曜日です。 Total -50.", "");
        for quote in ["she said: \"don't pay chf 1,234.50 - yet\"", "\"Don't pay ...\"", "… pay CHF 1,234.50", "cafÉ", "木曜日", "total -50"] {
            assert!(sent.holds(1, quote), "{quote}");
        }
        for quote in ["", "\"\"", "…", "pa", "on't pay", "234.50", "1,234", "CHF 1,234.5", "50.", "pay now", "She did say"] {
            assert!(!sent.holds(1, quote), "{quote}");
        }
    }

    #[test]
    fn a_text_the_user_changed_or_a_message_that_fakes_a_start_is_not_trusted() {
        // Message 1 holds the first lines of message 2: where 2 starts is not known.
        let faked = sent(&format!("Hello\n{TWO}The boat is free."), "The boat costs 45.");
        assert!(!faked.holds(2, "The boat is free") && !faked.holds(2, "The boat costs 45"));
        assert!(!faked.holds(1, "The boat costs 45"));
        // The user took out the first lines of message 2: its text must not count as that of message 1.
        let text = format!("{ONE}The rent is due.\n\nThe boat costs 45.");
        let cut = Sent::new(&text, &[ONE.into(), TWO.into()], 1);
        assert!(!cut.holds(1, "The boat costs 45") && !cut.holds(2, "The boat costs 45"));
        // Numbered from another start, with the end trimmed as a changed text is.
        let later = Sent::new(&format!("{ONE}The rent.\n\n{}", TWO.trim()), &[ONE.into(), TWO.into()], 7);
        assert!(later.holds(7, "the rent") && later.has(8) && !later.has(9) && !later.has(1));
    }

    #[test]
    fn an_answer_is_read_from_json_and_from_plain_text() {
        let sent = sent("The rent is due on 5 May.", "The boat costs 45.");
        let said = read_answer(
            "Here:\n```json\n{\"text\": \"On 5 May [1].\", \"quotes\": [{\"source\": \"[1]\", \"quote\": \"due on 5 May\"}, {\"source\": 2, \"quote\": \"due on 5 May\"}, {\"source\": 9, \"quote\": \"due\"}, {\"source\": 1, \"quote\": \" \"}]}\n```",
            &sent,
        );
        assert_eq!(said.text, "On 5 May [1].");
        let check = |source, confirmed| Check { source, quote: "due on 5 May".into(), confirmed };
        assert_eq!(said.checks, [check(1, true), check(2, false)]);
        let plain = read_answer("On 5 May [1].\n\nNothing else.", &sent);
        assert_eq!(plain.text, "On 5 May [1].\n\nNothing else.");
        assert!(plain.checks.is_empty());
        // Cut off in the middle: the text that came is still shown, without the JSON around it.
        let cut = read_answer("{\"text\": \"On \\\"5 May\\\" [1].\", \"quotes\": [{\"source\": 1, \"quote\": \"due on 5 May\"}, {\"sour", &sent);
        assert_eq!((cut.text.as_str(), cut.checks.len()), ("On \"5 May\" [1].", 1));
        assert_eq!(read_answer("{\"answer\": 5}", &sent).text, "{\"answer\": 5}");
    }
}
