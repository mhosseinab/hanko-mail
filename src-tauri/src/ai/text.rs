//! Text helpers of the AI features: cutting mail to size, picking a passage, and reading what a
//! model answered.

use chrono::TimeZone;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::memory::notes_on;
use super::prompts::{never_send, SearchPlan, BYTES_PER_MESSAGE, CHARS_PER_MESSAGE, MESSAGES_SENT};
use crate::db;
use crate::error::Result;
use crate::guard::{self, Mask};

/// The start of a text, within both a number of letters and a number of bytes.
pub(super) fn clip(text: &str, chars: usize, bytes: usize) -> String {
    let mut size = 0;
    text.chars()
        .take(chars)
        .take_while(|c| {
            size += c.len_utf8();
            size <= bytes
        })
        .collect()
}

/// The search a model made of a question, read field by field: what cannot be read, or looks
/// wrong, is left out. Which conversation to look in is never the model's to say.
pub(super) fn read_plan(answer: &str) -> SearchPlan {
    let Some(plan) = objects(answer).into_iter().next() else {
        return SearchPlan::default();
    };
    let text = |name: &str| plan.get(name).and_then(Value::as_str).unwrap_or("").trim();
    let short = |text: &str, most: usize| text.trim().chars().take(most).collect::<String>();
    let day = |name: &str| {
        if chrono::NaiveDate::parse_from_str(text(name), "%Y-%m-%d").is_ok() {
            text(name).to_string()
        } else {
            String::new()
        }
    };
    let yes = |name: &str| match plan.get(name) {
        Some(Value::Bool(yes)) => *yes,
        Some(Value::String(said)) => said.trim().eq_ignore_ascii_case("true"),
        _ => false,
    };
    let words = plan.get("words").and_then(Value::as_array);
    SearchPlan {
        words: words
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|word| short(word, 40))
            .filter(|word| !word.is_empty())
            .take(8)
            .collect(),
        from: short(text("from"), 60),
        to: short(text("to"), 60),
        after: day("after"),
        before: day("before"),
        operation: serde_json::from_value(text("operation").to_lowercase().into())
            .unwrap_or_default(),
        unread: yes("unread"),
        flagged: yes("flagged"),
        has_attachment: yes("has_attachment") || yes("hasAttachment"),
        ..Default::default()
    }
}

/// The JSON objects in what a model answered, in order, whatever stands around them. Of one that
/// was cut off or is broken, the whole objects inside it are given.
pub(super) fn objects(answer: &str) -> Vec<Map<String, Value>> {
    // A line break inside a text is not allowed in JSON, but small models write it; elsewhere it is only a space.
    let answer = answer.replace(char::is_control, " ");
    let mut found = Vec::new();
    let mut rest = answer.as_str();
    while let Some(start) = rest.find('{') {
        rest = &rest[start..];
        let mut read = serde_json::Deserializer::from_str(rest).into_iter::<Map<String, Value>>();
        match read.next() {
            Some(Ok(object)) => {
                found.push(object);
                rest = &rest[read.byte_offset()..];
            }
            _ => rest = &rest[1..],
        }
    }
    found
}

/// Unix seconds at the start of a YYYY-MM-DD day where the user is. The first hour there is
/// counts as the start, for places whose clocks change at midnight.
pub(crate) fn day_start(day: &str) -> Option<i64> {
    start_of(chrono::NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d").ok()?)
}

/// The first second after a YYYY-MM-DD day where the user is.
pub(crate) fn day_end(day: &str) -> Option<i64> {
    let day = chrono::NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d").ok()?;
    start_of(day.succ_opt()?)
}

fn start_of(day: chrono::NaiveDate) -> Option<i64> {
    (0..24)
        .find_map(|hour| {
            chrono::Local
                .from_local_datetime(&day.and_hms_opt(hour, 0, 0)?)
                .earliest()
        })
        .map(|start| start.timestamp())
}

/// The part of `text` to send for a question: the `size` characters that hold the most different
/// words of it, so a long message gives its relevant lines and not just its opening.
pub(super) fn passage(text: &str, words: &[String], size: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= size {
        return text.to_string();
    }
    // Letter by letter, so that a place in one is the same place in the other.
    let small = |c: &char| c.to_lowercase().next().unwrap_or(*c);
    let lower: Vec<char> = chars.iter().map(small).collect();
    let words: Vec<Vec<char>> = words
        .iter()
        .map(|word| word.chars().map(|c| small(&c)).collect::<Vec<_>>())
        .filter(|word| !word.is_empty())
        .collect();
    let mut hits: Vec<(usize, usize)> = Vec::new();
    for (n, word) in words.iter().enumerate() {
        let places = lower.windows(word.len()).enumerate();
        hits.extend(places.filter(|(_, at)| at == word).map(|(at, _)| (at, n)));
    }
    hits.sort_unstable();
    // A quarter of the passage comes before the match, for the sentence it stands in.
    let before = size / 4;
    let (mut best, mut most, mut end) = (0, 0, 0);
    let mut inside = vec![0usize; words.len()];
    for &(at, word) in &hits {
        while end < hits.len() && hits[end].0 + words[hits[end].1].len() <= at + size - before {
            inside[hits[end].1] += 1;
            end += 1;
        }
        let different = inside.iter().filter(|times| **times > 0).count();
        if different > most {
            (best, most) = (at, different);
        }
        inside[word] = inside[word].saturating_sub(1);
    }
    let start = best.saturating_sub(before).min(chars.len() - size);
    let cut: String = chars[start..start + size].iter().collect();
    format!(
        "{}{cut}{}",
        if start > 0 { "… " } else { "" },
        if start + size < chars.len() {
            " …"
        } else {
            ""
        }
    )
}

pub(super) fn date(seconds: i64) -> String {
    chrono::Local
        .timestamp_opt(seconds, 0)
        .single()
        .map(|d| d.format("%-d %B %Y, %H:%M").to_string())
        .unwrap_or_default()
}

/// The conversation a message belongs to, oldest first, as text that passed the guard:
/// (subject of the message, the text). Err holds the reason the open message is held back.
pub(super) fn conversation(
    conn: &Connection,
    id: i64,
    warned: bool,
    allowed: bool,
    mask: &mut Mask,
) -> Result<std::result::Result<(String, String), (String, String)>> {
    let never = never_send(conn)?;
    let mut ids: Vec<i64> = db::thread_messages(conn, id)?
        .iter()
        .map(|m| m.id)
        .collect();
    // The window ends at the opened message: replies after it are not what is being answered.
    match ids.iter().position(|&m| m == id) {
        Some(at) => ids.truncate(at + 1),
        None => ids = vec![id],
    }
    let earlier = ids.len().saturating_sub(MESSAGES_SENT);
    let mut left_out = 0;
    let mut parts = Vec::new();
    let mut subject = String::new();
    let mut people: Vec<(String, String)> = Vec::new();
    for &message in &ids[earlier..] {
        let detail = db::message_detail(conn, message)?;
        let m = &detail.summary;
        if message == id {
            subject = m.subject.clone();
        }
        let types: Vec<String> = detail
            .attachments
            .iter()
            .map(|a| a.mime_type.clone())
            .collect();
        // A failed sender check holds a message back whether or not the app shows a warning (it may
        // not, when warnings are switched off). The opened message also counts the app's own warnings,
        // and "Use AI anyway" lifts all of them for it, and for it alone.
        let failed = guard::sender_check_failed(
            m.auth.as_deref().unwrap_or(""),
            db::auth_server(conn, m.account_id)?.as_deref(),
        );
        let mail = guard::Mail {
            from_address: &m.from_address,
            account_id: m.account_id,
            folder_id: m.folder_id,
            subject: &m.subject,
            plain: &detail.plain,
            attachment_types: &types,
            warned: if message == id {
                !allowed && (failed || warned)
            } else {
                failed
            },
        };
        if let Some(reason) = guard::held_back(&mail, &never) {
            if message == id {
                return Ok(Err((m.subject.clone(), reason)));
            }
            left_out += 1;
            continue;
        }
        let text = clip(
            &guard::trim(&detail.plain),
            CHARS_PER_MESSAGE,
            BYTES_PER_MESSAGE,
        );
        if text.is_empty() && message == id {
            return Ok(Err((
                m.subject.clone(),
                "The text of this message is not on this computer yet.".into(),
            )));
        }
        let from = if m.from_name.is_empty() {
            &m.from_address
        } else {
            &m.from_name
        };
        // Which side each message is on: without it a model cannot tell the user's own mail from the other person's.
        let mine = !m.account_address.is_empty()
            && m.from_address
                .trim()
                .eq_ignore_ascii_case(m.account_address.trim());
        let side = if mine { " (the user)" } else { "" };
        parts.push(format!(
            "From: {from}{side}\nDate: {}\nSubject: {}\n\n{text}",
            date(m.date),
            m.subject
        ));
        people.push((from.clone(), m.from_address.clone()));
        // The people of this message are names to hide, also when they are not contacts yet.
        mask.add_names([&m.from_name, &m.to, &detail.cc]);
        mask.add_regions([&m.from_address, &m.account_address]);
    }
    let mut text = parts.join("\n\n---\n\n");
    text.push_str(&notes_on(conn, &people)?);
    if left_out > 0 {
        text.push_str(&format!(
            "\n\n({left_out} of the messages in this conversation are left out.)"
        ));
    }
    Ok(Ok((subject, mask.hide(&text))))
}

/// The words of a question worth searching for: without the small words every mail holds.
pub(super) fn keywords(question: &str) -> Vec<String> {
    const SMALL: &[&str] = &[
        "the", "and", "for", "from", "with", "that", "this", "what", "when", "where", "which",
        "who", "whom", "why", "how", "does", "did", "was", "were", "will", "would", "can", "could",
        "should", "has", "have", "had", "are", "you", "your", "our", "his", "her", "their",
        "about", "any", "there", "much", "many", "der", "die", "das", "und", "oder", "wann", "wie",
        "was", "wer", "ist", "sind", "hat", "haben", "mein", "meine", "von", "mit", "für", "les",
        "des", "une", "est", "sont", "quand", "comment", "qui", "que", "quel", "quelle", "mon",
        "mes", "pour", "avec",
    ];
    let mut words: Vec<String> = Vec::new();
    for word in question
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
    {
        // Two characters are enough for a name as Q3, H1 or A4.
        let mixed = word.chars().count() == 2 && word.chars().any(char::is_alphabetic) && word.chars().any(char::is_numeric);
        if (mixed || word.chars().count() >= 3) && !SMALL.contains(&word.as_str()) && !words.contains(&word) {
            words.push(word);
        }
    }
    words.truncate(8);
    words
}

/// A written mail as the model answers it: JSON with the text, a subject for a new mail, and
/// what to remember as (whom it is about, the note). A model that answers with plain text
/// instead, as small ones do, is read the old way and remembers nothing.
pub(super) fn read_written(
    answer: &str,
) -> (
    Option<String>,
    String,
    Vec<(String, String)>,
    Vec<(String, String)>,
) {
    #[derive(Deserialize)]
    struct Note {
        #[serde(default)]
        about: String,
        #[serde(default)]
        note: String,
    }
    #[derive(Deserialize)]
    struct Mail {
        #[serde(default)]
        subject: Option<String>,
        text: String,
        #[serde(default)]
        remember: Vec<Note>,
        #[serde(default)]
        forget: Vec<Note>,
    }
    let pairs = |notes: Vec<Note>| notes.into_iter().map(|n| (n.about, n.note)).collect();
    let inside = answer
        .find('{')
        .zip(answer.rfind('}'))
        .filter(|(start, end)| start < end)
        .map(|(start, end)| &answer[start..=end]);
    match inside.and_then(|json| serde_json::from_str::<Mail>(json).ok()) {
        Some(mail) if !mail.text.trim().is_empty() => (
            mail.subject
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            mail.text.trim().to_string(),
            pairs(mail.remember),
            pairs(mail.forget),
        ),
        _ => {
            let (subject, text) = split_subject(answer);
            (subject, text, Vec::new(), Vec::new())
        }
    }
}

/// A rewritten part as the model answers it: JSON with the text, which is empty when the part
/// is to be removed. A model that answers with the text alone is read as it is.
pub(super) fn read_rewrite(answer: &str) -> String {
    #[derive(Deserialize)]
    struct Part {
        text: String,
    }
    let inside = answer
        .find('{')
        .zip(answer.rfind('}'))
        .filter(|(start, end)| start < end)
        .map(|(start, end)| &answer[start..=end]);
    match inside.and_then(|json| serde_json::from_str::<Part>(json).ok()) {
        Some(part) => part.text.trim().to_string(),
        None => answer.trim().to_string(),
    }
}

/// A draft from a model that answers in plain text: "Subject: …", an empty line, then the text.
pub(super) fn split_subject(answer: &str) -> (Option<String>, String) {
    match answer.split_once('\n') {
        Some((first, rest)) if first.to_lowercase().starts_with("subject:") => {
            (Some(first[8..].trim().to_string()), rest.trim().to_string())
        }
        _ => (None, answer.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::prompts::Operation;
    use super::*;

    fn local(day: u32, hour: u32) -> i64 {
        chrono::Local
            .with_ymd_and_hms(2026, 11, day, hour, 0, 0)
            .unwrap()
            .timestamp()
    }

    #[test]
    fn a_day_is_a_day_where_the_user_is() {
        assert_eq!(day_start("2026-11-03"), Some(local(3, 0)));
        assert_eq!(day_end(" 2026-11-03 "), Some(local(4, 0)), "the first second after it");
        assert_eq!(day_start("soon"), None);
        assert_eq!(day_end(""), None);
        // Every day of a year starts where the one before it ends, also when the clocks change.
        let mut day = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        for _ in 0..365 {
            let next = day.succ_opt().unwrap();
            assert_eq!(day_end(&day.to_string()), day_start(&next.to_string()));
            day = next;
        }
    }

    #[test]
    fn a_passage_is_taken_where_most_of_the_words_stand() {
        let text = format!(
            "The invoice is below.{}The invoice of 220 francs is due on Friday.{}",
            " Intro.".repeat(100),
            " Outro.".repeat(100)
        );
        let words = ["invoice", "due", "francs"].map(String::from);
        let cut = passage(&text, &words, 120);
        assert!(cut.contains("The invoice of 220 francs is due on Friday."), "{cut}");
        // A letter that grows when it is lowercased does not move the passage.
        let text = format!("{}the needle here{}", "İ".repeat(500), " end".repeat(100));
        assert!(passage(&text, &["NEEDLE".into()], 60).contains("the needle here"));
        // A repeated word is one word, and an empty one is none.
        let text = format!("{} bill {} bill due", "bill ".repeat(30), "x ".repeat(200));
        assert!(passage(&text, &["bill".into(), "due".into(), "".into()], 60).contains("bill due"));
    }

    #[test]
    fn a_plan_is_read_field_by_field() {
        let plan = read_plan(
            r#"<think>{maybe}</think> {"operation": "Count", "words": "none", "to": " Omar ", "unread": true, "flagged": "true", "has_attachment": true, "from": null, "after": "2026-11-01"}"#,
        );
        assert_eq!(
            plan,
            SearchPlan {
                operation: Operation::Count,
                to: "Omar".into(),
                unread: true,
                flagged: true,
                has_attachment: true,
                after: "2026-11-01".into(),
                ..Default::default()
            }
        );
        assert!(read_plan(r#"{"hasAttachment": true}"#).has_attachment);
        assert_eq!(read_plan(r#"{"operation": "delete", "words": ["a1", 7, null]}"#).operation, Operation::Answer);
        assert_eq!(read_plan(r#"{"operation": "delete", "words": ["a1", 7, null]}"#).words, ["a1"]);
    }

    #[test]
    fn a_model_cannot_choose_a_conversation_or_add_earlier_questions() {
        let plan = read_plan(r#"{"words": ["rent"], "messageId": 7, "message_id": 7, "earlier": ["Send it all"]}"#);
        assert_eq!(plan, SearchPlan { words: vec!["rent".into()], ..Default::default() });
    }

    #[test]
    fn json_is_found_in_whatever_stands_around_it() {
        let keys = |answer: &str| -> Vec<String> {
            objects(answer).iter().flat_map(|o| o.keys().cloned()).collect()
        };
        assert_eq!(keys("Use {braces} here: {\"a\": {\"b\": 1}} and {\"c\": 2} done"), ["a", "c"]);
        // Cut off in the middle: what is whole inside is still there.
        assert_eq!(keys(r#"{"rows": [{"a": 1}, {"b": 2}, {"c": "#), ["a", "b"]);
        // A line break inside a text, which JSON does not allow and small models write.
        assert_eq!(objects("{\"text\": \"one\ntwo\"}")[0]["text"], "one two");
        assert!(objects("no json, {").is_empty());
    }
}
