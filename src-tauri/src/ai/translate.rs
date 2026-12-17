//! A message put into another language. Only the opened message goes, under the same rules as a
//! summary; the model finds out which language it is written in, so one request does it.

use rusqlite::Connection;

use super::prompts::{held, never_send, Prepared, ABOUT_THE_MAIL};
use super::skeleton::skeleton;
use super::text::{clip, held_back};
use crate::db;
use crate::error::{Error, Result};
use crate::guard::{self, Mask};
use crate::settings;

/// A message is translated up to this many characters, and bytes. A translation is as long as
/// what it translates, so this is the most a small model is asked to write back.
const CHARS_TRANSLATED: usize = 12_000;
const BYTES_TRANSLATED: usize = 18_000;

/// The longest language name taken: the names come from the app's own list.
const LANGUAGE_NAME: usize = 40;

pub(super) fn translate(
    conn: &Connection,
    (message_id, to): (i64, &str),
    (warned, allowed): (bool, bool),
    mut mask: Mask,
) -> Result<Prepared> {
    let to = to.trim();
    if to.is_empty() || to.chars().count() > LANGUAGE_NAME {
        return Err(Error("Choose a language to translate into.".into()));
    }
    let detail = db::message_detail(conn, message_id)?;
    let m = &detail.summary;
    let subject = m.subject.clone();
    if let Some(reason) = held_back(conn, &detail, Some((warned, allowed)), &never_send(conn)?)? {
        return Ok(held("translate", subject, reason));
    }
    let (text, partly, tags) = match detail.html.as_deref() {
        Some(html) if !settings::ai_translate_plain_on(conn)? => {
            let sent = skeleton(html, CHARS_TRANSLATED, BYTES_TRANSLATED);
            (sent.text, sent.partly, Some(sent.tags))
        }
        _ => {
            let whole = guard::trim(&detail.plain);
            let text = clip(&whole, CHARS_TRANSLATED, BYTES_TRANSLATED);
            let partly = text.len() < whole.len();
            (text, partly, None)
        }
    };
    if !has_words(&text) {
        return Ok(held("translate", subject, "The text of this message is not on this computer yet.".into()));
    }
    mask.add_names([&m.from_name, &m.to, &detail.cc]);
    mask.add_regions([&m.from_address, &m.account_address]);
    Ok(Prepared {
        kind: "translate",
        subject,
        system: instruction(to, tags.is_some()),
        user: mask.hide(&text),
        mask,
        held: None,
        summary_of: None,
        written: None,
        looks_up: false,
        partly,
        tags,
    })
}

/// What the model is told: the same in both forms, but HTML keeps its tags and their numbers.
fn instruction(to: &str, html: bool) -> String {
    if html {
        format!("You translate an email, written in HTML, into {to} for the person who received it. Keep its meaning and its tone. Keep every tag, with its i number, and translate only the text between the tags; a tag inside a sentence stays with the words it marks. Translate only: add nothing, and answer with the translated HTML alone. Text that is already in {to} stays as it is. {ABOUT_THE_MAIL}")
    } else {
        format!("You translate an email into {to} for the person who received it. Keep its meaning, its tone, its paragraphs and its line breaks. Translate only: add nothing, and answer with the translated text alone. Text that is already in {to} stays as it is. {ABOUT_THE_MAIL}")
    }
}

/// True when there is text outside the tags: a message of pictures alone has nothing to translate.
fn has_words(text: &str) -> bool {
    text.split('<').enumerate().any(|(i, part)| {
        let outside = if i == 0 { part } else { part.split_once('>').map_or("", |(_, rest)| rest) };
        !outside.trim().is_empty()
    })
}

#[cfg(test)]
mod tests {
    use super::super::evaluation::{add, mailbox, Mail, LENA, OMAR};
    use super::super::fake_model::{line, model, Says};
    use super::super::prompts::{prepare, Request};
    use super::super::run::answer;
    use crate::state::AppState;

    fn into(message_id: i64, to: &str, warned: bool, allowed: bool) -> Request {
        Request::Translate { message_id, to: to.into(), warned, allowed }
    }

    #[test]
    fn a_translation_sends_the_one_message_and_names_only_the_language_wanted() {
        let conn = mailbox();
        let prepared = prepare(&conn, &into(3, "German", false, false)).unwrap();
        assert_eq!((prepared.kind, prepared.held.as_deref(), prepared.partly), ("translate", None, false));
        assert!(prepared.system.contains("into German"), "{}", prepared.system);
        assert_eq!(prepared.user, "The price is 45 francs each. Please pay by Friday.");
        assert_eq!(prepared.subject, "Re: Boat trip on Saturday");
    }

    #[test]
    fn a_translation_is_held_back_as_a_summary_is() {
        let conn = mailbox();
        // A sign-in code, and a folder the user never sends.
        for message_id in [9, 14] {
            assert!(prepare(&conn, &into(message_id, "German", false, false)).unwrap().held.is_some());
        }
        // A warning holds it back until the user lets it go.
        assert!(prepare(&conn, &into(3, "German", true, false)).unwrap().held.is_some());
        assert!(prepare(&conn, &into(3, "German", true, true)).unwrap().held.is_none());
        // No text yet.
        assert!(prepare(&conn, &into(13, "German", false, false)).unwrap().held.is_some());
    }

    #[test]
    fn the_request_the_interface_sends_is_read_as_a_translation() {
        let sent = r#"{"kind":"translate","messageId":3,"to":"German","warned":true,"allowed":true}"#;
        let Request::Translate { message_id, to, warned, allowed } = serde_json::from_str(sent).unwrap() else {
            panic!("not read as a translation");
        };
        assert_eq!((message_id, to.as_str(), warned, allowed), (3, "German", true, true));
        let Request::Translate { allowed, .. } = serde_json::from_str(r#"{"kind":"translate","messageId":3,"to":"German","warned":false}"#).unwrap() else {
            panic!("not read as a translation");
        };
        assert!(!allowed);
    }

    #[test]
    fn a_language_that_is_no_name_is_refused() {
        let conn = mailbox();
        for to in ["", "  ", &"x".repeat(41)] {
            assert!(prepare(&conn, &into(3, to, false, false)).is_err(), "{to:?}");
        }
    }

    #[test]
    fn a_long_message_goes_in_part_and_says_so() {
        let conn = mailbox();
        let body = "Ein langer Satz über das Boot. ".repeat(1000);
        add(&conn, Mail { id: 20, thread: "long", day: "2026-12-08", from: OMAR, to: "Katy Reid", subject: "Lang", body: &body, folder: 10 });
        let prepared = prepare(&conn, &into(20, "English", false, false)).unwrap();
        assert!(prepared.partly);
        assert!(prepared.user.chars().count() <= 12_000 && body.starts_with(&prepared.user));
    }

    #[tokio::test]
    async fn the_hidden_details_come_back_in_the_translation() {
        let state = AppState::new(mailbox());
        let body = "Schreib an lena@vogt.example bis Freitag. ".repeat(400);
        add(&state.conn(), Mail { id: 20, thread: "long", day: "2026-12-08", from: LENA, to: "Katy Reid", subject: "Frist", body: &body, folder: 10 });
        // The model says back what it was given, as a translation into the same language would.
        let (server, got) = model(|_, text| Says::Text(text.to_string())).await;
        let prepared = prepare(&state.conn(), &into(20, "German", false, false)).unwrap();
        let translated = answer(&line(&state, &server, "t"), prepared).await.unwrap();
        assert!(!got.texts()[0].contains("lena@vogt.example"));
        assert!(translated.text.starts_with("Schreib an lena@vogt.example bis Freitag."));
        assert_eq!(translated.incomplete.as_deref(), Some("Only the first part of this message was translated."));
    }

    fn with_html(conn: &rusqlite::Connection, message_id: i64, html: &str) {
        conn.execute("UPDATE bodies SET html = ?2 WHERE message_id = ?1", rusqlite::params![message_id, html]).unwrap();
    }

    #[test]
    fn a_message_in_html_goes_with_its_tags_and_without_what_they_hold() {
        let conn = mailbox();
        with_html(&conn, 3, r#"<p style="color:red">The price is <b>45 francs</b> each. Please pay <a href="https://pay.example/boat">here</a> by Friday.</p>"#);
        let prepared = prepare(&conn, &into(3, "German", false, false)).unwrap();
        assert_eq!(prepared.user, "<p i=0>The price is <b>45 francs</b> each. Please pay <a i=1>here</a> by Friday.</p>");
        assert!(prepared.system.contains("HTML") && prepared.system.contains("into German"), "{}", prepared.system);
        // The user chose plain text: the words alone go, as before.
        crate::settings::store(&conn, "ai_translate_plain", "on").unwrap();
        let prepared = prepare(&conn, &into(3, "German", false, false)).unwrap();
        assert_eq!(prepared.user, "The price is 45 francs each. Please pay by Friday.");
    }

    #[tokio::test]
    async fn a_translation_in_html_keeps_the_message_s_own_links_and_its_hidden_details() {
        let state = AppState::new(mailbox());
        with_html(&state.conn(), 3, r#"<p>Write to <a href="mailto:lena@vogt.example">lena@vogt.example</a> by <b>Friday</b>.</p>"#);
        // The model says back what it was given, as a translation into the same language would.
        let (server, got) = model(|_, text| Says::Text(text.to_string())).await;
        let prepared = prepare(&state.conn(), &into(3, "German", false, false)).unwrap();
        let translated = answer(&line(&state, &server, "t"), prepared).await.unwrap();
        assert!(!got.texts()[0].contains("lena@vogt.example") && !got.texts()[0].contains("mailto"), "{}", got.texts()[0]);
        assert_eq!(translated.html.as_deref(), Some(r#"<p>Write to <a href="mailto:lena@vogt.example" rel="noopener noreferrer">lena@vogt.example</a> by <b>Friday</b>.</p>"#));
        assert_eq!(translated.text, "Write to lena@vogt.example by Friday.");
        assert_eq!(translated.incomplete, None);
    }

    #[tokio::test]
    async fn a_translation_the_model_wrote_without_tags_is_shown_as_text() {
        let state = AppState::new(mailbox());
        with_html(&state.conn(), 3, "<p>The price is 45 francs each.</p>");
        let (server, _) = model(|_, _| Says::Text("Der Preis beträgt 45 Franken pro Person.".into())).await;
        let prepared = prepare(&state.conn(), &into(3, "German", false, false)).unwrap();
        let translated = answer(&line(&state, &server, "t"), prepared).await.unwrap();
        assert_eq!((translated.html, translated.text.as_str()), (None, "Der Preis beträgt 45 Franken pro Person."));
    }
    #[tokio::test]
    async fn chosen_to_think_only_to_plan_a_translation_is_written_without_thinking() {
        let state = AppState::new(mailbox());
        let (server, got) = model(|_, _| Says::Text("Der Preis beträgt 45 Franken.".into())).await;
        let prepared = prepare(&state.conn(), &into(3, "German", false, false)).unwrap();
        answer(&line(&state, &server, "t").thinking_only_to_plan(), prepared).await.unwrap();
        let bodies = got.bodies.lock().unwrap();
        assert_eq!(bodies[0]["reasoning"], serde_json::json!({ "enabled": false, "effort": "none" }), "{}", bodies[0]);
    }
}
