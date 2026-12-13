//! The optional AI features: a summary of a conversation, a draft from a short note,
//! a rewrite of selected text.
//!
//! They are off until the user enters a server that speaks the OpenAI API, and nothing
//! is sent until the user asks for a result. One request is one HTTP call. What goes
//! into it is built here from mail on this computer and passes `guard` first: a message
//! may be held back whole, quoted history and signatures are cut, personal details are
//! masked. Every request, sent or held back, is listed in `ai_requests` with the exact
//! text that left, so the user can read it.

mod agent;
mod amount;
mod answer;
mod ask;
#[cfg(test)]
mod benchmark;
mod checks;
mod commands;
#[cfg(test)]
mod evaluation;
mod extract;
mod facts;
#[cfg(test)]
mod fake_model;
mod memory;
mod pages;
#[cfg(test)]
mod nearness;
mod period;
mod prompts;
mod question;
mod rank;
mod read_all;
mod run;
mod select;
mod source;
mod service;
mod stop;
mod text;
mod tools;
#[cfg(test)]
mod trial;
mod write;

// Every `ai::name` that callers had before the split keeps resolving.
pub use commands::*;
pub use memory::{keep_note, Remembered, ABOUT_YOU};
pub use prompts::{prepare, Request, SearchPlan};
pub(crate) use source::held_back;
pub use service::{chat, Config};
pub(crate) use service::{endpoint, keep_secret, secret};
pub use stop::Calls;
pub(crate) use text::{day_end, day_start};

// What the tests below reach through `super::*`.
#[cfg(test)]
use {
    crate::db,
    memory::remember,
    rusqlite::Connection,
    text::{clip, keywords, passage, read_plan, read_rewrite, read_written, split_subject},
};

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A mailbox with one conversation of two messages; returns the id of the later one.
    fn mailbox() -> (Connection, i64) {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy', 'imap')", []).unwrap();
        conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox')", []).unwrap();
        let add = |id: i64, from: &str, subject: &str, plain: &str| {
            conn.execute(
                "INSERT INTO messages (id, account_id, from_name, from_address, subject, date, thread_key) VALUES (?1, 1, 'Laurence', ?2, ?3, ?1, 'thread-1')",
                params![id, from, subject],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO message_folders (message_id, folder_id) VALUES (?1, 10)",
                [id],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO bodies (message_id, plain) VALUES (?1, ?2)",
                params![id, plain],
            )
            .unwrap();
        };
        add(
            1,
            "laurence@contoso.example",
            "September expense reports",
            "Hello,\nPlease send your reports to reports@contoso.example by Friday.",
        );
        add(2, "laurence@contoso.example", "Re: September expense reports", "Call me on +41 44 123 45 67 if anything is unclear.\n\nOn Monday, Katy wrote:\n> Which address?\n-- \nLaurence");
        (conn, 2)
    }

    #[test]
    fn an_older_message_in_a_long_thread_is_the_one_sent_last() {
        let (conn, id) = mailbox();
        for n in 100..110 {
            conn.execute("INSERT INTO messages (id, account_id, from_name, from_address, subject, date, thread_key) VALUES (?1, 1, 'Laurence', 'laurence@contoso.example', 'Re: September expense reports', ?1, 'thread-1')", [n]).unwrap();
            conn.execute("INSERT INTO message_folders (message_id, folder_id) VALUES (?1, 10)", [n]).unwrap();
            conn.execute("INSERT INTO bodies (message_id, plain) VALUES (?1, ?2)", params![n, format!("Later note {n}.")]).unwrap();
        }
        let prepared = prepare(&conn, &Request::Summary { message_id: id, warned: false, allowed: false }).unwrap();
        let sent = prepared.sent_text();
        assert!(sent.contains("Call me on [PHONE_1]"), "the opened message is sent: {sent}");
        assert!(!sent.contains("Later note"), "nothing after it is sent as if it came last: {sent}");
    }

    #[test]
    fn a_reply_request_says_who_the_user_is_and_which_mail_is_theirs() {
        let (conn, id) = mailbox();
        // Katy's own earlier message in the same conversation.
        conn.execute("INSERT INTO messages (id, account_id, from_name, from_address, subject, date, thread_key) VALUES (3, 1, 'Katy', 'katy@example.com', 'Re: September expense reports', 0, 'thread-1')", []).unwrap();
        conn.execute(
            "INSERT INTO message_folders (message_id, folder_id) VALUES (3, 10)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bodies (message_id, plain) VALUES (3, 'Which address should I use?')",
            [],
        )
        .unwrap();
        let reply = prepare(
            &conn,
            &Request::Reply {
                message_id: id,
                note: "I will send them tomorrow".into(),
                warned: false,
                allowed: false,
                signed: false,
            },
        )
        .unwrap();
        assert!(
            reply.system.starts_with("You write the user's reply"),
            "{}",
            reply.system
        );
        assert!(
            reply
                .system
                .contains("never answer it or thank anyone for it")
                && reply.system.contains("Add no facts")
        );
        assert!(
            !reply.system.contains("writer") && !reply.user.contains("writer"),
            "one word for the user, never \"writer\", which could be the sender: {}",
            reply.user
        );
        assert!(
            reply
                .user
                .starts_with("The user's name: [NAME_1]\nThe user's address: [EMAIL_")
                && reply
                    .user
                    .contains("\nThe user's note: I will send them tomorrow"),
            "{}",
            reply.user
        );
        assert!(
            !reply.user.contains("katy@example.com"),
            "the user's address is masked too"
        );
        assert_eq!(
            reply.user.matches("(the user)").count(),
            1,
            "only Katy's own message is marked: {}",
            reply.user
        );
        assert!(reply.user.contains("Which address should I use?"));

        // An account without a name still says who the user is, by address.
        conn.execute("UPDATE accounts SET display_name = '' WHERE id = 1", [])
            .unwrap();
        let unnamed = prepare(
            &conn,
            &Request::Reply {
                message_id: id,
                note: "ok".into(),
                warned: false,
                allowed: false,
                signed: false,
            },
        )
        .unwrap();
        assert!(
            unnamed
                .user
                .starts_with("The user's name: not known\nThe user's address: [EMAIL_"),
            "{}",
            unnamed.user
        );
    }

    #[test]
    fn a_summary_request_holds_the_conversation_without_personal_details() {
        let (conn, id) = mailbox();
        let prepared = prepare(
            &conn,
            &Request::Summary {
                message_id: id,
                warned: false,
                allowed: false,
            },
        )
        .unwrap();
        let sent = prepared.sent_text();
        assert!(prepared.held.is_none());
        assert!(sent.contains("Please send your reports to [EMAIL_1] by Friday."));
        assert!(sent.contains("Call me on [PHONE_1] if anything is unclear."));
        assert!(!sent.contains("contoso.example") && !sent.contains("123 45 67"));
        assert!(
            sent.contains("From: [NAME_1]") && !sent.contains("Laurence"),
            "the sender's name is hidden too: {sent}"
        );
        assert!(
            !sent.contains("Which address?") && !sent.contains("-- "),
            "quoted history and the signature are cut"
        );
        assert_eq!(prepared.subject, "Re: September expense reports");
        assert_eq!(
            prepared.mask.show("Write to [EMAIL_1]."),
            "Write to reports@contoso.example."
        );
    }

    #[test]
    fn text_changed_in_the_preview_is_sent_instead_and_masked_again() {
        let (conn, id) = mailbox();
        let mut prepared = prepare(
            &conn,
            &Request::Summary {
                message_id: id,
                warned: false,
                allowed: false,
            },
        )
        .unwrap();
        prepared.replace_text("  From: [NAME_1]\n\nSend the reports to [EMAIL_1] or to anna@other.example, says Laurence.  ");
        assert_eq!(
            prepared.user,
            "From: [NAME_1]\n\nSend the reports to [EMAIL_1] or to [EMAIL_2], says [NAME_1]."
        );
        assert!(prepared.system.starts_with("You summarise"));
        assert_eq!(
            prepared.sent_text(),
            prepared.user,
            "what is listed is the text of the request, without the fixed instruction"
        );
        assert_eq!(
            prepared.mask.show("[EMAIL_1], [EMAIL_2]"),
            "reports@contoso.example, anna@other.example"
        );
    }

    #[test]
    fn a_message_on_the_never_send_list_is_held_back() {
        let (conn, id) = mailbox();
        db::set_setting(
            &conn,
            "ai_never_send",
            r#"[{"kind":"domain","value":"contoso.example"}]"#,
        )
        .unwrap();
        let prepared = prepare(
            &conn,
            &Request::Reply {
                message_id: id,
                note: "ok".into(),
                warned: false,
                allowed: false,
                signed: false,
            },
        )
        .unwrap();
        assert!(prepared
            .held
            .unwrap()
            .starts_with("contoso.example is on your never-send list"));
        assert_eq!(prepared.user, "");
        db::set_setting(&conn, "ai_never_send", "[]").unwrap();
        let reply = prepare(
            &conn,
            &Request::Reply {
                message_id: 2,
                note: "tell Laurence ok".into(),
                warned: false,
                allowed: false,
                signed: false,
            },
        )
        .unwrap();
        assert!(
            !reply.user.contains("Katy") && !reply.user.contains("Laurence"),
            "the writer's name and a name in the note are hidden: {}",
            reply.user
        );
    }

    #[test]
    fn a_warned_message_is_held_back_and_a_warned_earlier_one_is_left_out() {
        let (conn, id) = mailbox();
        assert!(prepare(
            &conn,
            &Request::Summary {
                message_id: id,
                warned: true,
                allowed: false
            }
        )
        .unwrap()
        .held
        .is_some());
        // The first message now holds a sign-in code: the later one is still summarised, without it.
        conn.execute(
            "UPDATE messages SET subject = 'Your verification code' WHERE id = 1",
            [],
        )
        .unwrap();
        let prepared = prepare(
            &conn,
            &Request::Summary {
                message_id: id,
                warned: false,
                allowed: false,
            },
        )
        .unwrap();
        assert!(prepared.held.is_none());
        assert!(!prepared.user.contains("Please send your reports"));
        assert!(prepared
            .user
            .contains("1 of the messages in this conversation are left out."));
    }

    #[test]
    fn use_ai_anyway_lifts_a_failed_sender_check_on_the_opened_message() {
        let (conn, id) = mailbox();
        db::set_setting(&conn, "auth_server_1", "mx.example.com").unwrap();
        conn.execute(
            "UPDATE messages SET auth = 'id=mx.example.com;dmarc=fail' WHERE id = ?1",
            [id],
        )
        .unwrap();
        // Held back even when the app shows no warning (warnings switched off), and with one.
        assert!(prepare(
            &conn,
            &Request::Summary {
                message_id: id,
                warned: false,
                allowed: false
            }
        )
        .unwrap()
        .held
        .is_some());
        assert!(prepare(
            &conn,
            &Request::Summary {
                message_id: id,
                warned: true,
                allowed: false
            }
        )
        .unwrap()
        .held
        .is_some());
        // "Use AI anyway" lifts it for this message.
        assert!(prepare(
            &conn,
            &Request::Summary {
                message_id: id,
                warned: true,
                allowed: true
            }
        )
        .unwrap()
        .held
        .is_none());
    }

    #[test]
    fn a_note_and_recipients_are_masked_too() {
        let (conn, _) = mailbox();
        let prepared = prepare(
            &conn,
            &Request::Draft {
                account_id: 1,
                to: "Mona Kane <mona@example.org>".into(),
                note: "ask her to call 044 123 45 67".into(),
                signed: true,
            },
        )
        .unwrap();
        assert!(prepared.user.contains("The user's name: [NAME_1]\nThe user's address: [EMAIL_1]\nTo: [NAME_2] [NAME_3] <[EMAIL_2]>"), "{}", prepared.user);
        assert!(prepared.user.contains("ask her to call [PHONE_1]"));
        assert_eq!(
            prepared.mask.show("Hi [NAME_2],\n\n[NAME_1]"),
            "Hi Mona,\n\nKaty"
        );
        assert!(
            prepared.system.contains("without a name"),
            "a signature follows, so no name at the end"
        );
    }

    #[test]
    fn a_question_is_answered_from_the_mail_that_matches_and_may_be_sent() {
        let (conn, _) = mailbox();
        for id in [1, 2] {
            let (subject, plain): (String, String) = conn.query_row("SELECT m.subject, b.plain FROM messages m JOIN bodies b ON b.message_id = m.id WHERE m.id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            conn.execute("INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (?1, ?2, 'Laurence', '', ?3)", params![id, subject, plain]).unwrap();
        }
        assert_eq!(
            keywords("When are the expense reports due?"),
            ["expense", "reports", "due"]
        );
        let ask = |question: &str, plan: SearchPlan| Request::Ask {
            question: question.into(),
            plan,
        };
        // The question's words find nothing; the plan's words do.
        assert!(prepare(
            &conn,
            &ask("Whom do I ring about it?", SearchPlan::default())
        )
        .unwrap()
        .held
        .is_some());
        let planned = prepare(
            &conn,
            &ask(
                "Whom do I ring about it?",
                SearchPlan {
                    words: vec!["Call".into(), "unclear".into()],
                    ..Default::default()
                },
            ),
        )
        .unwrap();
        assert_eq!(
            planned.sources.iter().map(|m| m.id).collect::<Vec<_>>(),
            [2]
        );
        // A sender that matches narrows; one that matches nobody is dropped; a time outside the mail finds nothing.
        let from = |from: &str| SearchPlan {
            from: from.into(),
            ..Default::default()
        };
        assert_eq!(
            prepare(&conn, &ask("expense reports", from("Laurence")))
                .unwrap()
                .sources
                .len(),
            2
        );
        assert_eq!(
            prepare(&conn, &ask("expense reports", from("Nobody")))
                .unwrap()
                .sources
                .len(),
            2
        );
        assert!(prepare(
            &conn,
            &ask(
                "expense reports",
                SearchPlan {
                    after: "2020-01-01".into(),
                    ..Default::default()
                }
            )
        )
        .unwrap()
        .held
        .is_some());
        let prepared = prepare(
            &conn,
            &ask(
                "Where do I send the expense reports?",
                SearchPlan::default(),
            ),
        )
        .unwrap();
        assert!(prepared.held.is_none());
        assert_eq!(prepared.sources.len(), 2);
        assert!(prepared
            .user
            .starts_with("The question: Where do I send the expense reports?"));
        assert!(
            prepared.user.contains("[1] From: [NAME_1]")
                && prepared.user.contains("[2] From: [NAME_1]")
        );
        assert!(prepared.user.contains("[EMAIL_1]") && !prepared.user.contains("contoso.example"));

        db::set_setting(&conn, "ai_never_send", r#"[{"kind":"account","value":1}]"#).unwrap();
        let prepared = prepare(
            &conn,
            &ask(
                "Where do I send the expense reports?",
                SearchPlan::default(),
            ),
        )
        .unwrap();
        assert!(prepared
            .held
            .unwrap()
            .starts_with("No mail on this computer that may be sent"));
        assert!(
            prepare(&conn, &ask("what about the weather", SearchPlan::default()))
                .unwrap()
                .held
                .is_some()
        );
    }

    #[test]
    fn a_search_plan_is_read_from_what_a_model_answers() {
        let plan = read_plan(
            r#"{"words": ["payout", "Auszahlung", " transfer "], "from": "Stripe", "after": "2026-11-01", "before": "next week"}"#,
        );
        assert_eq!(
            plan,
            SearchPlan {
                words: vec!["payout".into(), "Auszahlung".into(), "transfer".into()],
                from: "Stripe".into(),
                after: "2026-11-01".into(),
                before: String::new(),
                ..Default::default()
            }
        );
        assert_eq!(read_plan("Sure! Here is the search:\n```json\n{\"words\": [\"receipts\"]}\n```\nHope it helps.").words, ["receipts"]);
        assert_eq!(read_plan("I cannot help with that."), SearchPlan::default());
        assert_eq!(
            read_plan(r#"{"words": "not a list"}"#),
            SearchPlan::default()
        );
        assert_eq!(
            read_plan(&format!(
                r#"{{"words": [{}]}}"#,
                vec![r#""w""#; 20].join(",")
            ))
            .words
            .len(),
            8
        );
    }

    #[test]
    fn a_long_message_gives_the_lines_around_the_match() {
        let text = format!(
            "{}The payout arrives on Thursday.{}",
            "Intro. ".repeat(100),
            " Outro.".repeat(100)
        );
        let cut = passage(&text, &["PAYOUT".into()], 80);
        assert!(
            cut.starts_with("… ")
                && cut.ends_with(" …")
                && cut.contains("The payout arrives on Thursday."),
            "{cut}"
        );
        assert_eq!(passage("Short.", &["payout".into()], 80), "Short.");
        assert!(passage(&text, &["absent".into()], 80).starts_with("Intro. Intro."));
    }

    #[test]
    fn notes_on_the_people_in_a_request_go_with_it() {
        let (conn, id) = mailbox();
        db::set_contact_notes(
            &conn,
            "laurence@contoso.example",
            &[
                "Handles expenses".into(),
                "Reach him at l.g@contoso.example".into(),
            ],
        )
        .unwrap();
        let reply = prepare(
            &conn,
            &Request::Reply {
                message_id: id,
                note: "ok".into(),
                warned: false,
                allowed: false,
                signed: false,
            },
        )
        .unwrap();
        assert!(
            reply
                .user
                .contains("Remembered about [NAME_1]:\n- Handles expenses\n- Reach him at [EMAIL_"),
            "notes are masked like the rest: {}",
            reply.user
        );
        assert_eq!(
            reply.user.matches("Remembered about [NAME").count(),
            1,
            "one block for two messages of the same sender"
        );
        let draft = prepare(
            &conn,
            &Request::Draft {
                account_id: 1,
                to: "Laurence <laurence@contoso.example>, mona@example.org".into(),
                note: "hello".into(),
                signed: false,
            },
        )
        .unwrap();
        assert!(draft.user.contains("- Handles expenses"));
        let other = prepare(
            &conn,
            &Request::Draft {
                account_id: 1,
                to: "mona@example.org".into(),
                note: "hello".into(),
                signed: false,
            },
        )
        .unwrap();
        assert!(!other.user.contains("Handles expenses"));
    }

    #[test]
    fn plain_http_is_only_for_a_server_on_this_computer() {
        assert_eq!(
            endpoint("https://api.example.com/v1/").unwrap().as_str(),
            "https://api.example.com/v1/chat/completions"
        );
        assert_eq!(
            endpoint("http://localhost:11434/v1").unwrap().as_str(),
            "http://localhost:11434/v1/chat/completions"
        );
        assert!(endpoint("http://127.0.0.1:8080/v1").is_ok());
        assert!(endpoint("http://api.example.com/v1")
            .unwrap_err()
            .0
            .contains("https://"));
        assert!(endpoint("api.example.com").is_err());
        assert!(endpoint("file:///etc/passwd").is_err());
    }

    #[test]
    fn a_draft_answer_is_split_into_subject_and_text() {
        assert_eq!(
            split_subject("Subject: September receipts\n\nHi Laurence,\nThanks."),
            (
                Some("September receipts".into()),
                "Hi Laurence,\nThanks.".into()
            )
        );
        assert_eq!(
            split_subject("Hi Laurence,\nThanks."),
            (None, "Hi Laurence,\nThanks.".into())
        );
    }

    #[test]
    fn a_rewrite_carries_the_whole_mail_and_the_conversation_it_answers() {
        let (conn, id) = mailbox();
        let alone = prepare(
            &conn,
            &Request::Rewrite {
                text: "see you soon".into(),
                instruction: "Shorter".into(),
                context: String::new(),
                message_id: None,
                warned: false,
                allowed: false,
            },
        )
        .unwrap();
        assert!(
            alone.user.ends_with("The part to change:\n\nsee you soon")
                && !alone.user.contains("for context only"),
            "{}",
            alone.user
        );
        let reply = prepare(
            &conn,
            &Request::Rewrite {
                text: "see you soon".into(),
                instruction: "Shorter".into(),
                context: "Thanks for the report, see you soon".into(),
                message_id: Some(id),
                warned: false,
                allowed: false,
            },
        )
        .unwrap();
        assert!(reply.user.contains("The whole mail being written, for context only:\n\nThanks for the report, see you soon\n\nThe part to change:\n\nsee you soon"), "{}", reply.user);
        assert!(
            reply
                .user
                .contains("The conversation this mail answers, for context only:\n\nFrom: "),
            "{}",
            reply.user
        );
        // A message the rules hold back is left out, and the rewrite still goes.
        db::set_setting(
            &conn,
            "ai_never_send",
            r#"[{"kind":"domain","value":"contoso.example"}]"#,
        )
        .unwrap();
        let held = prepare(
            &conn,
            &Request::Rewrite {
                text: "see you soon".into(),
                instruction: "Shorter".into(),
                context: "Thanks, see you soon".into(),
                message_id: Some(id),
                warned: false,
                allowed: false,
            },
        )
        .unwrap();
        assert!(
            held.held.is_none() && !held.user.contains("The conversation this mail answers"),
            "{}",
            held.user
        );
    }

    #[test]
    fn a_long_text_is_cut_by_letters_and_by_bytes() {
        assert_eq!(clip("abcdef", 4, 100), "abcd");
        assert_eq!(
            clip("漢字漢字", 10, 7),
            "漢字",
            "three bytes a letter: two fit in seven bytes, and none is cut in half"
        );
        assert_eq!(clip("short", 10, 100), "short");
    }

    #[test]
    fn a_rewrite_is_read_from_json_and_may_be_empty_to_delete() {
        assert_eq!(
            read_rewrite(r#"{"text": "See you soon."}"#),
            "See you soon."
        );
        assert_eq!(
            read_rewrite("```json\n{\"text\": \"\"}\n```"),
            "",
            "an empty text removes the part"
        );
        assert_eq!(
            read_rewrite("See you soon."),
            "See you soon.",
            "a model that ignores the format is read as it is"
        );
    }

    #[test]
    fn a_written_mail_is_read_from_json_with_what_to_remember() {
        let answer = r#"Here it is: {"subject": "September receipts", "text": "Hi Laurence,\n\nThanks.", "remember": [{"about": "recipient", "note": "Handles expenses"}]}"#;
        assert_eq!(
            read_written(answer),
            (
                Some("September receipts".into()),
                "Hi Laurence,\n\nThanks.".into(),
                vec![("recipient".into(), "Handles expenses".into())],
                vec![]
            )
        );
        assert_eq!(
            read_written(
                r#"{"text": "Hi.", "forget": [{"about": "writer", "note": "Likes trains"}]}"#
            ),
            (
                None,
                "Hi.".into(),
                vec![],
                vec![("writer".into(), "Likes trains".into())]
            )
        );
        // A model that ignores the format is read as before, and remembers nothing.
        assert_eq!(
            read_written("Subject: Receipts\n\nHi Laurence,\nThanks."),
            (
                Some("Receipts".into()),
                "Hi Laurence,\nThanks.".into(),
                vec![],
                vec![]
            )
        );
        assert_eq!(
            read_written("Hi {name}, thanks."),
            (None, "Hi {name}, thanks.".into(), vec![], vec![])
        );
    }

    #[test]
    fn what_a_draft_says_to_remember_is_kept_once_and_used_next_time() {
        let (conn, id) = mailbox();
        let reply = prepare(
            &conn,
            &Request::Reply {
                message_id: id,
                note: "ok".into(),
                warned: false,
                allowed: false,
                signed: false,
            },
        )
        .unwrap();
        assert!(
            reply.system.contains("\"remember\""),
            "the memory is on unless switched off"
        );
        let written = reply.written.as_ref().unwrap();
        let notes = || {
            vec![
                ("recipient".to_string(), "  Handles   expenses ".to_string()),
                ("writer".to_string(), "Signs off with Cheers".to_string()),
                ("writer".to_string(), "A third note".to_string()),
            ]
        };
        let (added, _) = remember(&conn, written, notes(), vec![]).unwrap();
        assert_eq!(
            added,
            [
                Remembered {
                    about: "laurence@contoso.example".into(),
                    note: "Handles expenses".into()
                },
                Remembered {
                    about: ABOUT_YOU.into(),
                    note: "Signs off with Cheers".into()
                }
            ]
        );
        assert!(
            remember(&conn, written, notes(), vec![])
                .unwrap()
                .0
                .is_empty(),
            "nothing is proposed twice"
        );
        // E4: proposed notes join the memory when kept.
        for r in &added {
            keep_note(&conn, &r.about, &r.note).unwrap();
        }
        assert!(
            remember(&conn, written, notes(), vec![])
                .unwrap()
                .0
                .is_empty(),
            "nothing is added twice"
        );
        // A note the user's instruction shows to be untrue is dropped, when it is named word for word; anything else is left alone.
        let (new, gone) = remember(
            &conn,
            written,
            vec![("recipient".into(), "Moved to sales".into())],
            vec![
                ("recipient".into(), "handles  expenses".into()),
                ("recipient".into(), "Something never kept".into()),
            ],
        )
        .unwrap();
        assert_eq!(
            (new.len(), gone),
            (
                1,
                vec![Remembered {
                    about: "laurence@contoso.example".into(),
                    note: "Handles expenses".into()
                }]
            )
        );
        keep_note(&conn, "laurence@contoso.example", "Moved to sales").unwrap();
        assert_eq!(
            db::contact_notes(&conn, "laurence@contoso.example").unwrap(),
            ["Moved to sales"]
        );
        remember(
            &conn,
            written,
            vec![("recipient".into(), "Handles expenses".into())],
            vec![("recipient".into(), "Moved to sales".into())],
        )
        .unwrap();
        keep_note(&conn, "laurence@contoso.example", "Handles expenses").unwrap();
        // The next reply and the next new mail carry both.
        let next = prepare(
            &conn,
            &Request::Reply {
                message_id: id,
                note: "ok".into(),
                warned: false,
                allowed: false,
                signed: false,
            },
        )
        .unwrap();
        assert!(
            next.user
                .contains("Remembered about the user:\n- Signs off with Cheers")
                && next.user.contains("- Handles expenses"),
            "{}",
            next.user
        );
        let draft = prepare(
            &conn,
            &Request::Draft {
                account_id: 1,
                to: "mona@example.org".into(),
                note: "hello".into(),
                signed: false,
            },
        )
        .unwrap();
        assert!(
            draft.user.contains("- Signs off with Cheers")
                && !draft.user.contains("Handles expenses")
        );
        // To several people, a note about "the recipient" has no owner.
        let several = prepare(
            &conn,
            &Request::Draft {
                account_id: 1,
                to: "mona@example.org, laurence@contoso.example".into(),
                note: "hello".into(),
                signed: false,
            },
        )
        .unwrap();
        assert!(remember(
            &conn,
            several.written.as_ref().unwrap(),
            vec![("recipient".into(), "Likes tea".into())],
            vec![]
        )
        .unwrap()
        .0
        .is_empty());
        // Switched off, the model is not asked and nothing is added; what is there is still used.
        db::set_setting(&conn, "ai_memory", "off").unwrap();
        let off = prepare(
            &conn,
            &Request::Reply {
                message_id: id,
                note: "ok".into(),
                warned: false,
                allowed: false,
                signed: false,
            },
        )
        .unwrap();
        assert!(!off.system.contains("remember") && off.user.contains("- Handles expenses"));
        let (new, gone) = remember(
            &conn,
            off.written.as_ref().unwrap(),
            vec![("writer".into(), "Another".into())],
            vec![("writer".into(), "Signs off with Cheers".into())],
        )
        .unwrap();
        assert!(new.is_empty() && gone.is_empty());
    }

    /// A server that answers one request with `status` and `body`, and hands back what it was sent.
    async fn serve_once(
        status: &'static str,
        body: &'static str,
    ) -> (String, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = format!(
            "http://127.0.0.1:{}/v1",
            listener.local_addr().unwrap().port()
        );
        let got = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            // Headers, then as many bytes as Content-Length says.
            loop {
                let n = stream.read(&mut chunk).await.unwrap();
                request.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&request).to_string();
                if let Some((head, sent)) = text.split_once("\r\n\r\n") {
                    let length: usize = head
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse().unwrap())
                        })
                        .unwrap_or(0);
                    if sent.len() >= length || n == 0 {
                        break;
                    }
                }
            }
            stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
            String::from_utf8_lossy(&request).to_string()
        });
        (server, got)
    }

    #[tokio::test]
    async fn chat_sends_the_key_the_model_and_both_texts_and_reads_the_answer() {
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
        let (server, got) = serve_once(
            "200 OK",
            r#"{"choices":[{"message":{"role":"assistant","content":" A short summary. "}}]}"#,
        )
        .await;
        let config = Config {
            server,
            model: "small-model".into(),
            on: true,
            no_thinking: false,
        };
        assert_eq!(
            chat(&config, Some("secret-key"), "Summarise.", "The mail.")
                .await
                .unwrap(),
            "A short summary."
        );
        let request = got.await.unwrap();
        assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1"));
        assert!(request
            .to_lowercase()
            .contains("authorization: bearer secret-key"));
        assert!(
            request.contains(r#""model":"small-model""#)
                && request.contains("Summarise.")
                && request.contains("The mail.")
        );
    }

    #[test]
    fn a_server_and_model_count_as_entered_while_the_ai_switch_is_off() {
        let conn = crate::store::open_in_memory().unwrap();
        for (key, value) in [("ai_server", "https://other.example/v1"), ("ai_model", "other")] {
            db::set_setting(&conn, key, value).unwrap();
        }
        let config = Config::load(&conn).unwrap();
        assert!(config.entered(), "the settings show the model as set up");
        assert!(!config.complete(), "mail is still sent only with AI on");
        assert_eq!(config.missing(), Some("AI is off. Turn it on at the top of this page first."));
    }

    #[test]
    fn the_model_server_is_the_one_the_user_entered() {
        let conn = crate::store::open_in_memory().unwrap();
        for (key, value) in [
            ("ai_consent", "yes"),
            ("ai_server", "https://other.example/v1"),
            ("ai_model", "other"),
        ] {
            db::set_setting(&conn, key, value).unwrap();
        }
        let config = Config::load(&conn).unwrap();
        assert!(config.complete());
        assert_eq!(config.server, "https://other.example/v1");
        assert_eq!(config.host(), "other.example");
        assert_eq!(config.listed_model(), "other");
    }

    #[tokio::test]
    async fn chat_says_what_the_server_refused() {
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
        let (server, _got) = serve_once(
            "401 Unauthorized",
            r#"{"error":{"message":"Incorrect API key provided."}}"#,
        )
        .await;
        let error = chat(
            &Config {
                server,
                model: "m".into(),
                on: true,
                no_thinking: false,
            },
            None,
            "s",
            "u",
        )
        .await
        .unwrap_err();
        assert_eq!(
            error.0,
            "The model server refused the key. It said: Incorrect API key provided."
        );
    }
}
