//! What the AI features remember: short notes about people and about the user, the notes a
//! model proposes and wait for Keep, and the one undo.

use rusqlite::Connection;
use serde::Serialize;

use super::prompts::Written;
use crate::db;
use crate::error::Result;

/// The key under which what is remembered about the user themself is kept, among the addresses.
pub const ABOUT_YOU: &str = "you";

/// Notes kept per person, and how long one may be: memory is a few short facts, not a file.
const NOTES_KEPT: usize = 30;
const NOTE_CHARS: usize = 160;

/// What is remembered about the people in a request, as text to add to it. Empty when
/// there is nothing. `people` are (the name to call them by, their address).
pub(super) fn notes_on(conn: &Connection, people: &[(String, String)]) -> Result<String> {
    let mut text = String::new();
    let mut seen: Vec<String> = Vec::new();
    for (name, address) in people {
        let address = address.trim().to_lowercase();
        if seen.contains(&address) {
            continue;
        }
        let notes = db::contact_notes(conn, &address)?;
        if !notes.is_empty() {
            text.push_str(&format!(
                "\n\nRemembered about {name}:\n{}",
                notes
                    .iter()
                    .map(|note| format!("- {note}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
        }
        seen.push(address);
    }
    Ok(text)
}

/// What is remembered about the writer, for a text written in their name. Empty when there is nothing.
pub(super) fn notes_on_writer(conn: &Connection) -> Result<String> {
    let notes = db::contact_notes(conn, ABOUT_YOU)?;
    Ok(if notes.is_empty() {
        String::new()
    } else {
        format!(
            "\n\nRemembered about the user:\n{}",
            notes
                .iter()
                .map(|note| format!("- {note}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
}

/// One note added to the memory: whom it is about (an address, or `ABOUT_YOU`) and what it says.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiRemembered")
)]
pub struct Remembered {
    pub(super) about: String,
    pub(super) note: String,
}

/// Notes the model proposed, waiting for Keep or Dismiss. They are not in any request until kept.
pub fn pending_notes(conn: &Connection) -> Result<Vec<Remembered>> {
    Ok(db::get_setting(conn, "ai_memory_pending")?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

fn set_pending(conn: &Connection, notes: &[Remembered]) -> Result<()> {
    db::set_setting(conn, "ai_memory_pending", &serde_json::to_string(notes)?)
}

/// Change what is remembered about `about`, keeping what it was so that one undo puts it back.
pub fn change_notes(conn: &Connection, about: &str, notes: &[String]) -> Result<()> {
    let before = db::contact_notes(conn, about)?;
    db::set_setting(
        conn,
        "ai_memory_undo",
        &serde_json::to_string(&(about, before))?,
    )?;
    db::set_contact_notes(conn, about, notes)
}

/// Keep a proposed note: it joins the memory (and from then on goes with requests).
pub fn keep_note(conn: &Connection, about: &str, note: &str) -> Result<()> {
    let mut pending = pending_notes(conn)?;
    let Some(at) = pending
        .iter()
        .position(|p| p.about == about && p.note == note)
    else {
        return Ok(());
    };
    let kept = pending.remove(at);
    set_pending(conn, &pending)?;
    let mut notes = db::contact_notes(conn, &kept.about)?;
    if !notes.iter().any(|n| n.eq_ignore_ascii_case(&kept.note)) && notes.len() < NOTES_KEPT {
        notes.push(kept.note);
    }
    change_notes(conn, &kept.about, &notes)
}

pub fn dismiss_note(conn: &Connection, about: &str, note: &str) -> Result<()> {
    let pending: Vec<Remembered> = pending_notes(conn)?
        .into_iter()
        .filter(|p| !(p.about == about && p.note == note))
        .collect();
    set_pending(conn, &pending)
}

/// Put back what one person's notes were before the last change. False when there is nothing to undo.
pub fn undo_memory(conn: &Connection) -> Result<bool> {
    let Some(json) = db::get_setting(conn, "ai_memory_undo")? else {
        return Ok(false);
    };
    let Ok((about, notes)) = serde_json::from_str::<(String, Vec<String>)>(&json) else {
        return Ok(false);
    };
    db::set_setting(conn, "ai_memory_undo", "")?;
    db::set_contact_notes(conn, &about, &notes)?;
    Ok(true)
}

/// Bring the memory in line with what the model said: first drop the notes it named as no
/// longer true, then add the new ones. Returns what was added and what was dropped, so the user
/// sees both and can take either back. At most two notes are added an answer, each one short
/// sentence; a note that is already there is not added again. A note to drop must be one that is
/// kept, word for word, so the model cannot remove anything it was not shown.
pub(super) fn remember(
    conn: &Connection,
    written: &Written,
    notes: Vec<(String, String)>,
    forget: Vec<(String, String)>,
) -> Result<(Vec<Remembered>, Vec<Remembered>)> {
    let (mut added, mut dropped) = (Vec::new(), Vec::new());
    if !written.learns {
        return Ok((added, dropped));
    }
    let whose = |about: &str| match about.trim() {
        // "writer" is what earlier versions of the instruction asked for.
        "user" | "writer" => Some(ABOUT_YOU.to_string()),
        "recipient" => written.recipient.clone(),
        _ => None,
    };
    let plain = |note: &str| note.split_whitespace().collect::<Vec<_>>().join(" ");
    for (about, note) in forget.into_iter().take(4) {
        let Some(about) = whose(&about) else { continue };
        let mut kept = db::contact_notes(conn, &about)?;
        if let Some(at) = kept
            .iter()
            .position(|old| plain(old).eq_ignore_ascii_case(&plain(&note)))
        {
            let note = kept.remove(at);
            change_notes(conn, &about, &kept)?;
            dropped.push(Remembered { about, note });
        }
    }
    for (about, note) in notes.into_iter().take(2) {
        let note: String = plain(&note).chars().take(NOTE_CHARS).collect();
        let Some(about) = whose(&about) else { continue };
        let kept = db::contact_notes(conn, &about)?;
        let mut pending = pending_notes(conn)?;
        if note.is_empty()
            || kept.len() >= NOTES_KEPT
            || kept.iter().any(|old| old.eq_ignore_ascii_case(&note))
            || pending
                .iter()
                .any(|p| p.about == about && p.note.eq_ignore_ascii_case(&note))
        {
            continue;
        }
        // Proposed only (E4): it waits for Keep before it is part of the memory.
        let proposed = Remembered { about, note };
        pending.push(proposed.clone());
        set_pending(conn, &pending)?;
        added.push(proposed);
    }
    Ok((added, dropped))
}

#[cfg(test)]
mod memory_tests {
    use super::*;

    #[test]
    fn a_proposed_note_is_absent_from_the_prompt_until_kept_and_one_undo_takes_it_back() {
        let conn = crate::store::open_in_memory().unwrap();
        let written = Written {
            learns: true,
            recipient: Some("lena@northstar.example".into()),
        };
        let (added, _) = remember(
            &conn,
            &written,
            vec![("recipient".into(), "Signs off by Friday".into())],
            vec![],
        )
        .unwrap();
        assert_eq!(added.len(), 1);
        let people = [("Lena".to_string(), "lena@northstar.example".to_string())];
        assert_eq!(
            notes_on(&conn, &people).unwrap(),
            "",
            "pending: not in any request"
        );
        assert_eq!(pending_notes(&conn).unwrap(), added);
        keep_note(&conn, "lena@northstar.example", "Signs off by Friday").unwrap();
        assert!(notes_on(&conn, &people)
            .unwrap()
            .contains("Signs off by Friday"));
        assert!(pending_notes(&conn).unwrap().is_empty());
        assert!(undo_memory(&conn).unwrap());
        assert_eq!(notes_on(&conn, &people).unwrap(), "");
        assert!(!undo_memory(&conn).unwrap(), "one step only");
        // Dismissed: gone, and never in a request.
        remember(
            &conn,
            &written,
            vec![("recipient".into(), "Prefers calls".into())],
            vec![],
        )
        .unwrap();
        dismiss_note(&conn, "lena@northstar.example", "Prefers calls").unwrap();
        assert!(pending_notes(&conn).unwrap().is_empty());
        assert_eq!(notes_on(&conn, &people).unwrap(), "");
    }
}
