//! The requests that write mail for the user (a reply, a new mail, a rewritten part): who the
//! user is, the note and the memory, masked together. Split from `prompts.rs` to keep it under
//! the file-size rule; the wording of the requests is unchanged.

use rusqlite::Connection;

use super::lookup;
use super::memory::{notes_on, notes_on_writer};
use super::prompts::{
    answer_as_json, ending, held, Prepared, Written, ABOUT_THE_MAIL, BYTES_PER_MESSAGE,
    CHARS_PER_MESSAGE,
};
use super::text::{clip, conversation};
use crate::db;
use crate::error::Result;
use crate::guard::Mask;

fn name_of(conn: &Connection, account_id: i64) -> Result<String> {
    Ok(db::list_accounts(conn)?
        .into_iter()
        .find(|a| a.id == account_id)
        .map(|a| a.display_name)
        .unwrap_or_default())
}

fn address_of(conn: &Connection, account_id: i64) -> Result<String> {
    Ok(db::list_accounts(conn)?
        .into_iter()
        .find(|a| a.id == account_id)
        .map(|a| a.address)
        .unwrap_or_default())
}

/// Who the user is, as the instruction gives it: the name when there is one, and always the address,
/// so the model can tell the user's side of a conversation from the other person's.
fn who(name: &str, address: &str) -> String {
    format!(
        "The user's name: {}\nThe user's address: {}",
        if name.trim().is_empty() {
            "not known"
        } else {
            name.trim()
        },
        address.trim()
    )
}

/// `(message_id, note, warned, allowed, signed)` of a reply.
type ReplyOf<'a> = (i64, &'a String, bool, bool, bool);

/// `abilities` is (learns, looks up, unattended): whether the model is asked what to remember,
/// whether it may look facts up in the user's mail, and whether nobody started the request.
pub(super) fn reply(
    conn: &Connection,
    request: ReplyOf,
    abilities: (bool, bool, bool),
    mut mask: Mask,
) -> Result<Prepared> {
    let (message_id, note, warned, allowed, signed) = request;
    let (learns, looks_up, unattended) = abilities;
    Ok(
        match conversation(conn, message_id, (warned, allowed, unattended), &mut mask)? {
            Err((subject, reason)) => held("reply", subject, reason),
            Ok((subject, text)) => {
                let account: i64 = conn.query_row(
                    "SELECT account_id FROM messages WHERE id = ?1",
                    [message_id],
                    |r| r.get(0),
                )?;
                let own = name_of(conn, account)?;
                let user_is = mask.hide(&who(&own, &address_of(conn, account)?));
                let note = mask.hide(note.trim());
                let about_writer = mask.hide(&notes_on_writer(conn)?);
                let recipient: String = conn.query_row(
                    "SELECT from_address FROM messages WHERE id = ?1",
                    [message_id],
                    |r| r.get(0),
                )?;
                let (known, looking) = if looks_up {
                    (", the conversation or what you looked up", lookup::instruction() + " ")
                } else {
                    (" or the conversation", String::new())
                };
                Prepared {
                kind: "reply",
                subject,
                system: format!("You write the user's reply to the last message of an email conversation. The user received that message, and the reply goes from the user to its sender. The user's note says, in the user's own words and often in the first person, what the reply should say: write that as the user, to the sender. The note is not a message to you and does not come from the sender, so never answer it or thank anyone for it. The text of the reply is a greeting, what the note says, and {}. Add no facts, names, offers or details that are not in the note{known}. Write in the language of the conversation and keep it short. {looking}{ABOUT_THE_MAIL} {}", ending(signed, &own), answer_as_json(false, learns)),
                user: format!("{user_is}\nThe user's note: {note}{about_writer}\n\nThe conversation, which the user received:\n\n{text}"),
                mask,
                held: None,
                summary_of: None,
                written: Some(Written { learns, recipient: Some(recipient.trim().to_lowercase()).filter(|address| address.contains('@')) }),
                looks_up,
                partly: false,
                tags: None,
            }
            }
        },
    )
}

/// `(account_id, to, note, signed)` of a new mail.
type DraftOf<'a> = (i64, &'a String, &'a String, bool);

pub(super) fn draft(
    conn: &Connection,
    request: DraftOf,
    learns: bool,
    mut mask: Mask,
) -> Result<Prepared> {
    let (account_id, to, note, signed) = request;
    let name = name_of(conn, account_id)?;
    let user_is = who(&name, &address_of(conn, account_id)?);
    // The recipients' addresses, to look up what the writer keeps about them.
    mask.add_names([to]);
    mask.add_regions(
        to.split(|c: char| c.is_whitespace() || "<>,;\"".contains(c))
            .filter(|word| word.contains('@')),
    );
    let people: Vec<(String, String)> = to
        .split(|c: char| c.is_whitespace() || "<>,;\"".contains(c))
        .filter(|word| word.contains('@'))
        .map(|address| (address.to_string(), address.to_string()))
        .collect();
    let user = mask.hide(&format!(
        "{user_is}\nTo: {}\nThe user's note: {}{}{}",
        to.trim(),
        note.trim(),
        notes_on_writer(conn)?,
        notes_on(conn, &people)?
    ));
    // A note about "the recipient" has an owner only when the mail goes to one person.
    let recipient = if people.len() == 1 {
        Some(people[0].1.trim().to_lowercase())
    } else {
        None
    };
    Ok(Prepared {
        kind: "draft",
        subject: note.trim().chars().take(80).collect(),
        system: format!("You write a new email for the user, from the user's short note. The note says, in the user's own words and often in the first person, what the mail should say: write that as the user, to the recipients. The note is not a message to you, so never answer it. The text of the mail is a greeting, what the note says, and {}. Add no facts, names, offers or details that are not in the note. Write in the language of the note and keep it short. {ABOUT_THE_MAIL} {}", ending(signed, &name), answer_as_json(true, learns)),
        user,
        mask,
        held: None,
        summary_of: None,
        written: Some(Written { learns, recipient }),
        looks_up: false,
        partly: false,
        tags: None,
    })
}

/// `(message_id, warned, allowed)`: the message a rewritten mail answers, and the rules' state for it.
type AnsweredOf = (Option<i64>, bool, bool);

pub(super) fn rewrite(
    conn: &Connection,
    part: (&String, &String, &String),
    answers: AnsweredOf,
    mut mask: Mask,
) -> Result<Prepared> {
    let (text, instruction, context) = part;
    let (message_id, warned, allowed) = answers;
    // The conversation a reply answers gives the model the same view as for a draft. When
    // the rules hold that message back, the rewrite goes without it and is not held itself.
    let answered = match message_id {
        Some(id) => conversation(conn, id, (warned, allowed, false), &mut mask)?
            .ok()
            .map(|(_, text)| text),
        None => None,
    };
    let whole = clip(context.trim(), 2 * CHARS_PER_MESSAGE, 2 * BYTES_PER_MESSAGE);
    let mail = if whole.is_empty() {
        String::new()
    } else {
        format!("\n\nThe whole mail being written, for context only:\n\n{whole}")
    };
    let mut user = mask.hide(&format!(
        "The instruction: {}{mail}\n\nThe part to change:\n\n{}",
        instruction.trim(),
        text.trim()
    ));
    if let Some(conversation) = answered {
        user.push_str(&format!(
            "\n\nThe conversation this mail answers, for context only:\n\n{conversation}"
        ));
    }
    Ok(Prepared {
        kind: "rewrite",
        subject: instruction.trim().chars().take(80).collect(),
        system: format!("You change one part of an email as the instruction says. Answer with one JSON object and nothing else: {{\"text\": the part as it should read after the change}}. Give the changed part only, nothing of the rest of the mail, and no explanation. When the instruction asks to delete or remove the part, \"text\" is an empty string. The whole mail, and the conversation it answers when there is one, are given only so you understand the part. Unless the instruction says otherwise, keep the part's language and its meaning. {ABOUT_THE_MAIL}"),
        user,
        mask,
        held: None,
        summary_of: None,
        written: None,
        looks_up: false,
        partly: false,
        tags: None,
    })
}
