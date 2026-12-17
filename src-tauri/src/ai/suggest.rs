//! Auto-Drafts: a suggested reply written for new mail in the background, while the user chose
//! it in Settings. New inbox mail is queued as it arrives (`arrivals.rs`); one request at a time
//! goes, a few an hour at most, only for recent mail from a person, and only while requests are
//! not previewed: approvals are never queued. Each is the request of a reply from a note, so
//! masking, the never-send list, one-time codes and encrypted mail hold it as they hold that
//! one; with nobody there, it looks nothing up and learns nothing for the memory. The text is
//! kept on this computer only, never as a server draft.

use std::time::Duration;

use rusqlite::Connection;
use serde::Serialize;
use tokio::sync::Notify;

use super::prompts::prepare_suggestion;
use super::run::{self, settled, Line};
use crate::db;
use crate::error::Result;
use crate::state::AppState;
use crate::{blocked, guard, settings};

/// The note of every suggestion, as a user would write it for Help me write.
const NOTE: &str = "Write a short reply that answers what the message asks, in my voice. If it asks nothing, acknowledge it in a sentence or two.";
const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// Wakes the background task when mail is queued.
static WAKE: Notify = Notify::const_new();

// How far the suggestions for new mail have come; both 0 once none waits. (Plain comment: a doc
// comment would change the generated TypeScript.)
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct SuggestionsProgress {
    pub done: i64,
    pub total: i64,
}

/// What became of one queued message.
#[derive(Debug, PartialEq)]
pub(super) enum Outcome {
    Written,
    /// The rules held the request back; it is listed as held, and nothing was sent.
    Held,
    /// Not asked for, and why.
    Skipped(&'static str),
    /// The message's text is not on this computer yet; it stays queued until it is.
    Waiting,
}

/// Queue new mail for a suggestion, while Auto-Drafts is on.
pub fn queue_suggestions(conn: &Connection, ids: &[i64], now: i64) -> Result<()> {
    if ids.is_empty() || settings::ai_auto_drafts(conn)?.is_none() {
        return Ok(());
    }
    db::queue_ai_suggestions(conn, ids, now)?;
    WAKE.notify_one();
    Ok(())
}

/// The suggestion kept for a message, (html, request id): only while suggestions and AI are on
/// and the message still waits in the inbox, so none shows in Junk or Trash or once switched off.
pub(super) fn shown_suggestion(conn: &Connection, message_id: i64) -> Result<Option<(String, i64)>> {
    if settings::ai_auto_drafts(conn)?.is_none() || settings::ai_consent(conn)? != "yes" {
        return Ok(None);
    }
    match db::suggestion_facts(conn, message_id)? {
        Some(m) if m.in_inbox && !m.screened => db::ai_suggestion(conn, message_id),
        _ => Ok(None),
    }
}

/// Why this message gets no suggestion now, if it does not.
fn not_now(conn: &Connection, message_id: i64, now: i64) -> Result<Option<&'static str>> {
    let Some(mode) = settings::ai_auto_drafts(conn)? else { return Ok(Some("switched off")) };
    if settings::ai_consent(conn)? != "yes" || !settings::ai_write_on(conn)? {
        return Ok(Some("AI writing is off"));
    }
    if settings::ai_review_on(conn)? {
        return Ok(Some("requests are previewed"));
    }
    let Some(m) = db::suggestion_facts(conn, message_id)? else { return Ok(Some("gone")) };
    let own = db::list_accounts(conn)?.iter().any(|a| a.address.trim().eq_ignore_ascii_case(m.from_address.trim()));
    let priority = blocked::is_blocked(&settings::priority_senders(conn)?, &m.from_address);
    let why = if !m.in_inbox {
        "not in the inbox"
    } else if m.screened {
        "screened"
    } else if !m.personal {
        "bulk mail"
    } else if own {
        "from the user"
    } else if m.date < now - DAY {
        "older than a day"
    } else if mode == "priority" && !priority {
        "not a priority sender"
    } else if guard::sender_check_failed(&m.auth, db::auth_server(conn, m.account_id)?.as_deref()) {
        "sender check failed"
    } else if db::auto_replies_since(conn, now - HOUR)? >= settings::ai_auto_drafts_per_hour(conn)? {
        "the hour's suggestions are used up"
    } else {
        return Ok(None);
    };
    Ok(Some(why))
}

/// The request of a reply from a note, listed as a suggestion; or what became of it instead.
fn ready(conn: &Connection, message_id: i64) -> Result<std::result::Result<super::prompts::Prepared, Outcome>> {
    if let Some(why) = not_now(conn, message_id, crate::now())? {
        db::discard_ai_suggestion(conn, message_id)?;
        return Ok(Err(Outcome::Skipped(why)));
    }
    // Headers arrive before the text: an empty message is not held for good, it waits for it.
    if !db::has_body(conn, message_id)? {
        db::wait_for_text(conn, message_id)?;
        return Ok(Err(Outcome::Waiting));
    }
    let account: i64 = conn.query_row("SELECT account_id FROM messages WHERE id = ?1", [message_id], |r| r.get(0))?;
    let signed = db::signature_defaults(conn)?.iter().any(|d| d.account_id == account && d.reply_id.is_some());
    let mut prepared = prepare_suggestion(conn, message_id, &NOTE.into(), signed)?;
    prepared.kind = "auto_reply";
    Ok(match settled(conn, prepared, None)? {
        Ok(prepared) => Ok(prepared),
        Err(_) => {
            db::discard_ai_suggestion(conn, message_id)?;
            Err(Outcome::Held)
        }
    })
}

/// Write and keep the suggestion for one queued message.
pub(super) async fn suggest(line: &Line<'_>, message_id: i64) -> Result<Outcome> {
    let prepared = match line.state.write(move |conn| ready(conn, message_id)).await? {
        Ok(prepared) => prepared,
        Err(outcome) => return Ok(outcome),
    };
    let answer = run::answer(line, prepared).await;
    let html = answer.as_ref().map(|a| paragraphs(&a.text)).unwrap_or_default();
    let request_id = answer.as_ref().map(|a| a.request_id).unwrap_or_default();
    line.state
        .write(move |conn| match html.is_empty() {
            true => db::discard_ai_suggestion(conn, message_id),
            false => db::save_ai_suggestion(conn, message_id, &html, request_id, crate::now()),
        })
        .await?;
    answer.map(|_| Outcome::Written)
}

/// Plain text as the composer's paragraphs.
fn paragraphs(text: &str) -> String {
    let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    text.split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("<p>{}</p>", escape(p).replace('\n', "<br>")))
        .collect()
}

/// The background task: the queue, one message at a time, for as long as the app runs.
pub async fn suggest_forever(state: &AppState, report: &(dyn Fn(SuggestionsProgress) + Sync)) {
    let mut done = 0;
    loop {
        let (next, waiting) = state.read(db::next_ai_suggestion).await.unwrap_or((None, 0));
        let Some(id) = next else {
            if done > 0 {
                report(SuggestionsProgress::default());
                done = 0;
            }
            let _ = tokio::time::timeout(Duration::from_secs(60), WAKE.notified()).await;
            continue;
        };
        report(SuggestionsProgress { done, total: done + waiting });
        let written = match Line::open(state, state.ai_calls.start(None)).await {
            Ok(line) => suggest(&line, id).await,
            Err(error) => Err(error),
        };
        if written.is_err() {
            // Not tried again: the next mail gets its turn.
            let _ = state.write(move |conn| db::discard_ai_suggestion(conn, id)).await;
        }
        done += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::super::evaluation::{add, empty, Mail, KATY, LENA, OMAR};
    use super::super::fake_model::{line, model, Says};
    use super::*;

    const NIKOS: (&str, &str) = ("Nikos Papadakis", "nikos@papadakis.example");

    /// Recent mail in the inbox (folder 10) unless another folder is given; Auto-Drafts on.
    fn state(mail: &[(i64, (&str, &str), i64, &str)]) -> AppState {
        let conn = empty();
        for &(id, from, folder, body) in mail {
            let thread = format!("t{id}");
            add(&conn, Mail { id, thread: &thread, day: "2026-12-01", from, to: "Katy Reid", subject: "Lunch", body, folder });
        }
        conn.execute("UPDATE messages SET date = ?1", [crate::now() - 60]).unwrap();
        for (key, value) in [("ai_consent", "yes"), ("ai_auto_drafts", "focused")] {
            db::set_setting(&conn, key, value).unwrap();
        }
        AppState::new(conn)
    }

    fn queue_all(state: &AppState) {
        let conn = state.conn();
        let ids: Vec<i64> = conn.prepare("SELECT id FROM messages").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        queue_suggestions(&conn, &ids, crate::now()).unwrap();
    }

    /// Runs the queue as the background task does, and says what became of each message.
    async fn drain(state: &AppState, server: &str) -> Vec<(i64, Outcome)> {
        let mut outcomes = Vec::new();
        loop {
            let next = db::next_ai_suggestion(&state.conn()).unwrap().0;
            let Some(id) = next else { break };
            outcomes.push((id, suggest(&line(state, server, "t"), id).await.unwrap()));
        }
        outcomes
    }

    fn listed(state: &AppState) -> Vec<(String, String)> {
        db::ai_requests(&state.conn(), 50).unwrap().into_iter().map(|r| (r.kind, r.result)).collect()
    }

    #[tokio::test]
    async fn only_recent_mail_from_a_person_in_the_inbox_gets_a_suggestion() {
        let state = state(&[(1, OMAR, 10, "Lunch on Friday?"), (2, LENA, 13, "Junk."), (3, LENA, 12, "Trash."), (4, NIKOS, 10, "Screened."), (5, NIKOS, 10, "Bulk."), (6, NIKOS, 10, "A list."), (7, KATY, 10, "From me."), (8, LENA, 10, "Old.")]);
        {
            let conn = state.conn();
            conn.execute("UPDATE messages SET screened = (id = 4), focused = (id <> 5), unsubscribe = CASE id WHEN 6 THEN 'https://list.example/u' ELSE '' END", []).unwrap();
            conn.execute("UPDATE messages SET date = date - 2 * 86400 WHERE id = 8", []).unwrap();
        }
        queue_all(&state);
        let (server, got) = model(|_, _| Says::Text(r#"{"text": "Hi Omar,\n\nFriday works.\nSee you."}"#.into())).await;
        let outcomes = drain(&state, &server).await;
        assert_eq!(outcomes[0], (1, Outcome::Written));
        assert!(outcomes[1..].iter().all(|(_, o)| matches!(o, Outcome::Skipped(_))), "{outcomes:?}");
        assert_eq!(got.texts().len(), 1);
        assert!(got.texts()[0].contains("Lunch on Friday?"));
        assert_eq!(listed(&state), [("auto_reply".to_string(), "sent".to_string())]);
        let conn = state.conn();
        let (html, request_id) = db::ai_suggestion(&conn, 1).unwrap().unwrap();
        assert_eq!(html, "<p>Hi Omar,</p><p>Friday works.<br>See you.</p>");
        assert_eq!(db::ai_requests(&conn, 1).unwrap()[0].id, request_id);
        assert!((2..=8).all(|id| db::ai_suggestion(&conn, id).unwrap().is_none()));
    }

    #[tokio::test]
    async fn nothing_is_queued_while_it_is_off_and_priority_mode_asks_for_priority_senders_only() {
        let state = state(&[(1, OMAR, 10, "Hello."), (2, LENA, 10, "Hello.")]);
        db::set_setting(&state.conn(), "ai_auto_drafts", "off").unwrap();
        queue_all(&state);
        assert_eq!(db::next_ai_suggestion(&state.conn()).unwrap(), (None, 0));
        for (key, value) in [("ai_auto_drafts", "priority"), ("priority_senders", r#"["lena@vogt.example"]"#)] {
            db::set_setting(&state.conn(), key, value).unwrap();
        }
        queue_all(&state);
        let (server, got) = model(|_, _| Says::Text(r#"{"text": "Thanks!"}"#.into())).await;
        let outcomes = drain(&state, &server).await;
        assert_eq!(outcomes, [(1, Outcome::Skipped("not a priority sender")), (2, Outcome::Written)]);
        assert_eq!(got.texts().len(), 1);
    }

    #[tokio::test]
    async fn the_never_send_list_and_one_time_codes_hold_it_and_nothing_is_sent() {
        let state = state(&[(1, OMAR, 10, "Your verification code is 123456. Do not share it."), (2, LENA, 10, "The rent is due.")]);
        db::set_setting(&state.conn(), "ai_never_send", r#"[{"kind":"sender","value":"lena@vogt.example"}]"#).unwrap();
        queue_all(&state);
        let (server, got) = model(|_, _| Says::Text(r#"{"text": "Never asked."}"#.into())).await;
        assert_eq!(drain(&state, &server).await, [(1, Outcome::Held), (2, Outcome::Held)]);
        assert!(got.texts().is_empty());
        let held = ("auto_reply".to_string(), "held".to_string());
        assert_eq!(listed(&state), [held.clone(), held]);
    }

    #[tokio::test]
    async fn no_more_go_in_an_hour_than_the_cap() {
        let state = state(&[(1, OMAR, 10, "One?"), (2, LENA, 10, "Two?"), (3, NIKOS, 10, "Three?")]);
        db::set_setting(&state.conn(), "ai_auto_drafts_per_hour", "2").unwrap();
        queue_all(&state);
        let (server, got) = model(|_, _| Says::Text(r#"{"text": "Yes."}"#.into())).await;
        let outcomes = drain(&state, &server).await;
        assert_eq!(outcomes[2], (3, Outcome::Skipped("the hour's suggestions are used up")));
        assert_eq!(got.texts().len(), 2);
    }

    #[test]
    fn a_kept_suggestion_shows_only_while_it_is_on_and_the_message_waits_in_the_inbox() {
        let state = state(&[(1, OMAR, 10, "Lunch?")]);
        let conn = state.conn();
        db::save_ai_suggestion(&conn, 1, "<p>Yes.</p>", 7, crate::now()).unwrap();
        assert_eq!(shown_suggestion(&conn, 1).unwrap(), Some(("<p>Yes.</p>".to_string(), 7)));
        conn.execute("UPDATE message_folders SET folder_id = 13 WHERE message_id = 1", []).unwrap();
        assert_eq!(shown_suggestion(&conn, 1).unwrap(), None, "moved to Junk");
        conn.execute("UPDATE message_folders SET folder_id = 10 WHERE message_id = 1", []).unwrap();
        db::set_setting(&conn, "ai_consent", "no").unwrap();
        assert_eq!(shown_suggestion(&conn, 1).unwrap(), None, "AI switched off");
        db::set_setting(&conn, "ai_consent", "yes").unwrap();
        db::set_setting(&conn, "ai_auto_drafts", "off").unwrap();
        assert_eq!(shown_suggestion(&conn, 1).unwrap(), None, "suggestions switched off");
    }

    #[tokio::test]
    async fn a_suggestion_never_looks_things_up_or_changes_the_memory() {
        let state = state(&[(1, OMAR, 10, "Could you send me the amount of your last invoice?")]);
        db::set_setting(&state.conn(), "ai_look_up", "on").unwrap();
        db::set_contact_notes(&state.conn(), OMAR.1, &["Handles expenses".to_string()]).unwrap();
        queue_all(&state);
        let said = r#"{"text": "Hi.", "remember": [{"about": "recipient", "note": "Likes boats"}], "forget": [{"about": "recipient", "note": "Handles expenses"}]}"#;
        let (server, got) = model(move |_, _| Says::Text(said.into())).await;
        assert_eq!(drain(&state, &server).await, [(1, Outcome::Written)]);
        assert_eq!(got.texts().len(), 1);
        let body = got.bodies.lock().unwrap()[0].clone();
        assert!(body["tools"].as_array().map_or(true, Vec::is_empty), "no tools are offered: {body}");
        let instruction = got.requests.lock().unwrap()[0].0.clone();
        assert!(!instruction.contains("with sql") && !instruction.contains("\"remember\""), "{instruction}");
        let conn = state.conn();
        assert_eq!(db::contact_notes(&conn, OMAR.1).unwrap(), ["Handles expenses"]);
        assert!(super::super::memory::pending_notes(&conn).unwrap().is_empty());
        assert!(db::get_setting(&conn, "ai_memory_undo").unwrap().is_none());
    }

    #[tokio::test]
    async fn a_suggestion_leaves_out_earlier_mail_of_the_conversation_that_waits_in_the_screener() {
        let state = state(&[(1, NIKOS, 10, "My bank details are below."), (2, OMAR, 10, "Lunch on Friday?")]);
        {
            let conn = state.conn();
            conn.execute("UPDATE messages SET thread_key = 't', screened = (id = 1), date = date - 60 * (id = 1)", []).unwrap();
        }
        queue_suggestions(&state.conn(), &[2], crate::now()).unwrap();
        let (server, got) = model(|_, _| Says::Text(r#"{"text": "Friday works."}"#.into())).await;
        assert_eq!(drain(&state, &server).await, [(2, Outcome::Written)]);
        let sent = got.texts()[0].clone();
        assert!(sent.contains("Lunch on Friday?"), "{sent}");
        assert!(!sent.contains("bank details") && !sent.contains("left out"), "{sent}");
    }

    #[tokio::test]
    async fn mail_whose_text_is_not_here_yet_waits_for_it_instead_of_being_held() {
        let state = state(&[(1, OMAR, 10, "Lunch on Friday?")]);
        state.conn().execute("DELETE FROM bodies", []).unwrap();
        queue_all(&state);
        let (server, got) = model(|_, _| Says::Text(r#"{"text": "Friday works."}"#.into())).await;
        assert_eq!(drain(&state, &server).await, [(1, Outcome::Waiting)]);
        assert!(got.texts().is_empty() && listed(&state).is_empty());
        state.conn().execute("INSERT INTO bodies (message_id, plain) VALUES (1, 'Lunch on Friday?')", []).unwrap();
        assert_eq!(drain(&state, &server).await, [(1, Outcome::Written)]);
        assert_eq!(got.texts().len(), 1);
    }

    #[tokio::test]
    async fn previewing_every_request_blocks_it_and_lists_nothing() {
        let state = state(&[(1, OMAR, 10, "Lunch?")]);
        db::set_setting(&state.conn(), "ai_preview", "on").unwrap();
        queue_all(&state);
        let (server, got) = model(|_, _| Says::Text(r#"{"text": "Never asked."}"#.into())).await;
        assert_eq!(drain(&state, &server).await, [(1, Outcome::Skipped("requests are previewed"))]);
        assert!(got.texts().is_empty() && listed(&state).is_empty());
    }
}
