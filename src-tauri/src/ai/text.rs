//! Text helpers of the AI features: cutting mail to size, picking a passage, and reading what a
//! model answered.

use chrono::TimeZone;
use rusqlite::Connection;
use serde::Deserialize;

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

/// what cannot be read, or looks wrong, is left out.
pub(super) fn read_plan(answer: &str) -> SearchPlan {
    let json = match (answer.find('{'), answer.rfind('}')) {
        (Some(start), Some(end)) if start < end => &answer[start..=end],
        _ => return SearchPlan::default(),
    };
    let plan: SearchPlan = serde_json::from_str(json).unwrap_or_default();
    let day = |text: &str| {
        if chrono::NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").is_ok() {
            text.trim().to_string()
        } else {
            String::new()
        }
    };
    let short = |text: &str, most: usize| text.trim().chars().take(most).collect::<String>();
    SearchPlan {
        words: plan
            .words
            .iter()
            .map(|word| short(word, 40))
            .filter(|word| !word.is_empty())
            .take(8)
            .collect(),
        from: short(&plan.from, 60),
        after: day(&plan.after),
        before: day(&plan.before),
    }
}

/// Unix seconds at the start of a YYYY-MM-DD day, UTC.
pub(super) fn day_start(day: &str) -> Option<i64> {
    Some(
        chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d")
            .ok()?
            .and_hms_opt(0, 0, 0)?
            .and_utc()
            .timestamp(),
    )
}

/// The part of `text` to send for a question: `size` characters around the first of `words`
/// found in it, so a long message gives its relevant lines and not just its opening.
pub(super) fn passage(text: &str, words: &[String], size: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= size {
        return text.to_string();
    }
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let first = words.iter().filter_map(|word| {
        let word: Vec<char> = word.to_lowercase().chars().collect();
        if word.is_empty() {
            None
        } else {
            lower
                .windows(word.len())
                .position(|window| window == word.as_slice())
        }
    });
    // A quarter of the passage comes before the match, for the sentence it stands in.
    let start = first
        .min()
        .unwrap_or(0)
        .saturating_sub(size / 4)
        .min(chars.len() - size);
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
        if word.chars().count() >= 3 && !SMALL.contains(&word.as_str()) && !words.contains(&word) {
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
