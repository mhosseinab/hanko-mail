//! The request that asks a question of the mail on this computer: which messages may be sent
//! as sources, and the text built from them. Split from `prompts.rs` to keep it under the
//! file-size rule; the wording of the request is unchanged.

use rusqlite::Connection;

use super::prompts::{
    held, never_send, Prepared, SearchPlan, ABOUT_THE_MAIL, CHARS_PER_SOURCE, MESSAGES_ASKED,
};
use super::text::{date, day_start, keywords, passage};
use crate::db;
use crate::error::Result;
use crate::guard::{self, Mask};
use crate::model::MessageSummary;

pub(super) fn ask(
    conn: &Connection,
    question: &str,
    plan: &SearchPlan,
    mut mask: Mask,
) -> Result<Prepared> {
    let question = question.trim();
    let words = search_words(question, plan);
    let found = candidates(conn, plan, &words)?;
    let (sources, parts) = gather(conn, found, &words, &mut mask)?;
    if sources.is_empty() {
        return Ok(held(
            "ask",
            question.to_string(),
            "No mail on this computer that may be sent matches this question, so nothing was sent."
                .into(),
        ));
    }
    let user = mask.hide(&format!(
        "The question: {question}\n\nThe mail:\n\n{}",
        parts.join("\n\n---\n\n")
    ));
    Ok(Prepared {
        kind: "ask",
        subject: question.chars().take(120).collect(),
        system: format!("You answer a question from the numbered mail given to you, for the person whose mail it is. Use only this mail. After each fact, put the number of the message it comes from in square brackets, like [1]. If the mail does not hold the answer, say so in one sentence. Answer in the language of the question, in a few short sentences. {ABOUT_THE_MAIL}"),
        user,
        mask,
        held: None,
        summary_of: None,
        sources,
        written: None,
    })
}

/// The question's own words always count; the plan adds what the mail may call the same thing.
fn search_words(question: &str, plan: &SearchPlan) -> Vec<String> {
    let mut words = keywords(question);
    for word in &plan.words {
        let word = word.to_lowercase();
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

/// The messages that match, best first: more than are used, as some may be held back by the rules.
fn candidates(
    conn: &Connection,
    plan: &SearchPlan,
    words: &[String],
) -> Result<Vec<MessageSummary>> {
    let (after, before) = (
        day_start(&plan.after),
        day_start(&plan.before).map(|day| day + 86_400),
    );
    let mut found = db::search_ranked(
        conn,
        words,
        &plan.from,
        after,
        before,
        3 * MESSAGES_ASKED as u32,
    )?;
    // A sender the model made up finds nothing: look again without it.
    if found.is_empty() && !plan.from.trim().is_empty() {
        found = db::search_ranked(conn, words, "", after, before, 3 * MESSAGES_ASKED as u32)?;
    }
    Ok(found)
}

/// The messages that may be sent, with the numbered passage of each, and their names and
/// addresses added to the mask. The never-send rules are read once and applied to each.
fn gather(
    conn: &Connection,
    found: Vec<MessageSummary>,
    words: &[String],
    mask: &mut Mask,
) -> Result<(Vec<MessageSummary>, Vec<String>)> {
    let never = never_send(conn)?;
    let mut sources = Vec::new();
    let mut parts = Vec::new();
    // More are looked at than are used: some may be held back by the rules.
    for m in found {
        let detail = db::message_detail(conn, m.id)?;
        let types: Vec<String> = detail
            .attachments
            .iter()
            .map(|a| a.mime_type.clone())
            .collect();
        let warned = guard::sender_check_failed(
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
            warned,
        };
        let text = passage(&guard::trim(&detail.plain), words, CHARS_PER_SOURCE);
        if guard::held_back(&mail, &never).is_some() || text.is_empty() {
            continue;
        }
        let from = if m.from_name.is_empty() {
            &m.from_address
        } else {
            &m.from_name
        };
        mask.add_names([&m.from_name, &m.to, &detail.cc]);
        mask.add_regions([&m.from_address, &m.account_address]);
        parts.push(format!(
            "[{}] From: {from}\nDate: {}\nSubject: {}\n\n{text}",
            sources.len() + 1,
            date(m.date),
            m.subject
        ));
        sources.push(m);
        if sources.len() == MESSAGES_ASKED {
            break;
        }
    }
    Ok((sources, parts))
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
