//! Text helpers of the AI features: cutting mail to size, picking a passage, and reading what a
//! model answered.

use chrono::TimeZone;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::memory::notes_on;
use super::prompts::{never_send, BYTES_PER_MESSAGE, CHARS_PER_MESSAGE, MESSAGES_SENT};
use crate::db;
use crate::error::Result;
use crate::guard::{self, Mask, Never};
use crate::model::MessageDetail;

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

pub(super) fn date(seconds: i64) -> String {
    chrono::Local
        .timestamp_opt(seconds, 0)
        .single()
        .map(|d| d.format("%-d %B %Y, %H:%M").to_string())
        .unwrap_or_default()
}

/// The messages of a conversation up to the opened one, oldest first: replies after it are not
/// what is being answered. A request nobody started (Auto-Drafts) also leaves out the earlier mail
/// that waits in the Screener, without a word: nobody let it in yet.
fn window(conn: &Connection, id: i64, unattended: bool) -> Result<Vec<i64>> {
    let mut ids = Vec::new();
    for m in db::thread_messages(conn, id)? {
        if m.id == id {
            ids.push(id);
            return Ok(ids);
        }
        if !unattended || !db::suggestion_facts(conn, m.id)?.is_some_and(|f| f.screened) {
            ids.push(m.id);
        }
    }
    Ok(vec![id])
}

/// Why a message may not go, if it may not. `opened` is (warned, allowed) for the message the
/// user has open, and None for the others of its conversation.
pub(super) fn held_back(
    conn: &Connection,
    detail: &MessageDetail,
    opened: Option<(bool, bool)>,
    never: &[Never],
) -> Result<Option<String>> {
    let m = &detail.summary;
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
        warned: match opened {
            Some((warned, allowed)) => !allowed && (failed || warned),
            None => failed,
        },
    };
    Ok(guard::held_back(&mail, never))
}

/// The conversation a message belongs to, oldest first, as text that passed the guard:
/// (subject of the message, the text). Err holds the reason the open message is held back.
pub(super) fn conversation(
    conn: &Connection,
    id: i64,
    (warned, allowed, unattended): (bool, bool, bool),
    mask: &mut Mask,
) -> Result<std::result::Result<(String, String), (String, String)>> {
    let never = never_send(conn)?;
    let ids = window(conn, id, unattended)?;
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
        let opened = (message == id).then_some((warned, allowed));
        if let Some(reason) = held_back(conn, &detail, opened, &never)? {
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
