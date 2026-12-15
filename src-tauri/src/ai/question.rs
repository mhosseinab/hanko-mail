//! Ask Hanko: a question about the user's mail, which the model answers with the tools.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::Deserialize;

use super::agent::{work_checked, Task, Worked, STEPS};
use super::answer::{Answer, Cited, Live, Told};
use super::cite::numbered;
use super::figures::unproven;
use super::html::{formatted, plain};
use super::prompts::ABOUT_THE_MAIL;
use super::run::Line;
use super::tools::{offered, Desk, Tools};
use crate::db::{self, Turns};
use crate::error::{Error, Result};
use crate::guard::Mask;
use crate::settings;
use crate::sync::Notifier;

/// How many earlier questions go along with one, and how many letters of each.
const EARLIER: usize = 4;
const CHARS_PER_EARLIER: usize = 300;

const WITHOUT_LOOKING: &str = "The model answered without looking at your mail. If it does this every time, it cannot use tools: choose another model in Settings, AI.";

/// An earlier question of the same chat, with the messages its answer came from.
#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "AiEarlier"))]
pub struct Earlier {
    pub question: String,
    pub sources: Vec<i64>,
}

#[derive(Default)]
pub(super) struct Question {
    pub(super) question: String,
    /// The message whose conversation the question is about. None for all mail.
    pub(super) message_id: Option<i64>,
    pub(super) earlier: Vec<Earlier>,
}

fn instruction() -> String {
    format!(
        "You answer questions about a person's mail, for that person. The mail is on their computer, and you read it with the tools. Today is {}.

Look before you answer. Find what there is with sql, then open the messages and the parts of files that matter. A message that only speaks of a thing is not the thing itself: when the question is about a document or a figure in it, open that document. If nothing is found, try other words before you say so.
You have {STEPS} rounds at most, the last one for the answer. One round can hold several calls: ask for everything you already know you need at once. When the results settle the question, answer, and do not check the same thing again.
Count and add up in SQL, never yourself. Before you count, look at examples of what matches, and narrow the query to what the question means: mail about the same thing may be a reminder, an offer, a copy or an answer. Then check what the query leaves out.
For an amount from many messages, such as what was paid in a month, find them with sql, read the amounts with collect in one call, and add up in sql. Do not open them one by one for it: open a message only to show or check one.
Every figure in your answer has to stand in a result of a tool. If the question leaves something open, such as the year, take the latest and say which one it is.
A question about how things stand, such as what is open, due or awaited, is about now: answer it from the mail of the last three months. Say that these are the months you looked at, and leave out what is older: without an answer for that long, it is over.
Answer in the language of the question, in a few short sentences, and say what you counted. Write the whole answer as simple HTML, from the first <p> on: <p>, <strong>, <ul> with <li>, and a <table> for several things with the same details. No Markdown, no links, no pictures. After each fact, put the id of the message it comes from in square brackets, like [123].

{ABOUT_THE_MAIL}",
        chrono::Local::now().format("%Y-%m-%d, %A")
    )
}

/// What is sent for a question: itself, and what came before it. An answer does not go along,
/// because it was written for the user, with the details that are hidden here.
fn worded(asked: &Question, within: Option<&[i64]>, mask: &mut Mask) -> String {
    let ids = |ids: &[i64]| ids.iter().map(i64::to_string).collect::<Vec<_>>().join(", ");
    let mut said = String::new();
    for Earlier { question, sources } in &asked.earlier[asked.earlier.len().saturating_sub(EARLIER)..] {
        let question: String = one_line(question).chars().take(CHARS_PER_EARLIER).collect();
        let from = if sources.is_empty() { String::new() } else { format!(" (answered from the messages {})", ids(sources)) };
        said += &format!("- {}{from}\n", mask.hide(&question));
    }
    if !said.is_empty() {
        said = format!("Earlier questions of this chat, oldest first, only to understand the question:\n{said}\n");
    }
    if asked.earlier.last().is_some_and(|last| last.question == asked.question) {
        said += "The last of them is this same question: you ran out of requests. Start from its messages, look for what is still missing, and give the whole answer.\n\n";
    }
    if let Some(within) = within {
        said += &format!("The question is about one conversation, which the person has open. Its messages are {}, and only these can be read.\n\n", ids(within));
    }
    let question = mask.hide(asked.question.trim());
    format!("{said}Question: {question}\n\nWrite the answer in the language of this question, even where the mail is in another one.")
}

/// The message an answer names, with the place in its files when only one was opened.
fn cited(conn: &Connection, id: i64, opened: &HashMap<i64, HashSet<i64>>) -> Result<Option<Cited>> {
    let Some(message) = db::ask_summary(conn, id)? else {
        return Ok(None);
    };
    let page = match opened.get(&id).map(|parts| parts.iter().collect::<Vec<_>>()).as_deref() {
        Some([part]) => db::file_page(conn, id, (id << 20) + **part - 1)?,
        _ => None,
    };
    let (file, page) = page.map_or((None, None), |page| (Some(page.name), page.page));
    Ok(Some(Cited { message, file, page }))
}

/// The answer to a question. `notifier` is told of the mail that is fetched for it.
pub(super) async fn answer(line: &Line<'_>, asked: Question, notifier: &dyn Notifier) -> Result<Answer> {
    let about = asked.message_id;
    let settings = line.state.read(move |conn| {
        let within = about.map(|id| db::thread_messages(conn, id)).transpose()?;
        let within = within.map(|messages| messages.iter().map(|message| message.id).collect::<Vec<_>>());
        Ok((settings::ai_files_on(conn)?, settings::ai_review_on(conn)?, within))
    });
    let (files, review, within) = settings.await?;
    if within.as_ref().is_some_and(Vec::is_empty) {
        return Err(Error("This conversation is no longer there.".into()));
    }
    let mut mask = line.look_for_model(known).await?;
    let question = worded(&asked, within.as_deref(), &mut mask);
    let (subject, instruction) = (listed(&asked.question), instruction());
    let mut can = offered(files);
    // What the mail servers find is not in the conversation.
    can.retain(|tool| within.is_none() || tool.name != "remote_search");
    let tools = Tools::new(line, &subject, Desk::new(mask, within), notifier, review);
    let hiding = || tools.hidden();
    let live = |round: usize, thought: &str, text: &str| {
        let show = |said: &str| tools.desk().mask.show(&numbered(said, |_| false).0);
        line.tell(Told::Live(Live { token: line.stop.token.clone(), round: round as i64, thought: show(thought), text: show(&words(text)) }));
    };
    let task = Task { kind: "ask", subject: &subject, instruction: &instruction, question: &question, tools: can, review: review.then_some(&hiding), live: Some(&live) };
    // What the person says themselves needs no proof, nor does the day.
    let given = format!("{question}\n{}\n", chrono::Local::now().format("%Y-%m-%d"));
    let wrong = |said: &str| unproven(&words(said), &format!("{given}{}", tools.desk().said));
    let said = work_checked(line, task, |said| objection(&wrong(said)), |name, inputs| tools.call(name, inputs)).await?;
    let unproven = wrong(&said.text);
    Ok(Answer { unproven, ..with_sources(line, &tools, &said).await? })
}

/// What the model is told of the figures it made up or worked out itself.
fn objection(figures: &[String]) -> Option<String> {
    let told = || format!("These figures of your answer stand in no result of a tool: {}. Look them up, or work them out in SQL. Leave out what you cannot find. Then give the whole answer again, without a word about this correction.", figures.join("; "));
    (!figures.is_empty()).then(told)
}

/// An answer without its formatting.
fn words(said: &str) -> String {
    formatted(said).map_or_else(|| said.to_string(), |html| plain(&html))
}

/// What the model said as the user reads it: with their details, and with numbers for the messages.
async fn with_sources(line: &Line<'_>, tools: &Tools<'_>, said: &Worked) -> Result<Answer> {
    let Worked { text: said, cut } = said;
    let (looked, left_out, read, opened) = {
        let desk = tools.desk();
        let read: HashSet<i64> = desk.said.split(|c: char| !c.is_ascii_digit()).filter_map(|id| id.parse().ok()).collect();
        (desk.looked(), desk.held.len() as i64, read, desk.opened.clone())
    };
    // Only what came back from a tool can be a source, and only while it is there.
    let (_, named) = numbered(said, |id| read.contains(&id));
    let found = line.state.read(move |conn| named.iter().map(|id| cited(conn, *id, &opened)).collect::<Result<Vec<_>>>());
    let sources: Vec<Cited> = found.await?.into_iter().flatten().collect();
    let (text, _) = numbered(said, |id| sources.iter().any(|source| source.id == id));
    let tally = line.tally();
    let show = |text: &str| tools.desk().mask.show(text);
    Ok(Answer {
        text: show(&words(&text)),
        // Cleaned after the details are back: those come from mail too.
        html: formatted(&text).and_then(|_| formatted(&show(&text))),
        cut: *cut,
        request_id: tally.request_id,
        requests: tally.requests,
        took_ms: Some(tally.took_ms),
        sources,
        left_out,
        incomplete: (!looked).then(|| WITHOUT_LOOKING.into()),
        ..Answer::default()
    })
}

/// The mask of a question: every name the mailbox knows is hidden.
pub(super) fn known(db: Turns) -> Result<Mask> {
    let mut mask = Mask::default();
    mask.add_names(db.turn(db::known_names)?);
    Ok(mask)
}

/// A question as the list of requests names it.
fn listed(question: &str) -> String {
    question.trim().chars().take(120).collect()
}

pub(super) fn one_line(text: &str) -> String {
    text.replace(char::is_control, " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::json;

    use super::super::answer::Told;
    use super::super::evaluation::{attach, mailbox};
    use super::super::fake_model::{line, model, Got, Says};
    use super::*;
    use crate::state::AppState;
    use crate::sync::Silent;

    fn asked(question: &str) -> Question {
        Question { question: question.into(), ..Question::default() }
    }

    fn sent(got: &Got) -> String {
        got.bodies.lock().unwrap().iter().map(|body| body.to_string()).collect()
    }

    #[tokio::test]
    async fn details_are_hidden_from_the_model_and_shown_in_its_answer() {
        let state = AppState::new(mailbox());
        let (server, got) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id, from_name FROM mail WHERE id IN (1, 9)" })),
            1 => Says::Calls("sql", json!({ "query": "SELECT count(*) FROM mail WHERE from_name = '[NAME_1] [NAME_2]'" })),
            _ => Says::Text("From [NAME_1] [NAME_2]. [1]".into()),
        })
        .await;
        let answer = answer(&line(&state, &server, "t"), asked("who wrote?"), &Silent).await.unwrap();
        assert_eq!((answer.text.as_str(), answer.left_out), ("From Omar Haddad. [1]", 1));
        assert_eq!((answer.requests, answer.incomplete), (3, None));
        assert!(answer.request_id > 0 && answer.took_ms.is_some());
        let sent = sent(&got);
        assert!(sent.contains("[NAME_1]") && !sent.contains("Omar"), "{sent}");
    }

    #[tokio::test]
    async fn the_messages_an_answer_names_are_its_sources() {
        let conn = mailbox();
        db::set_setting(&conn, "ai_files", "on").unwrap();
        attach(&conn, 5, "contract.pdf", Some(2), "The rent is 900 francs.");
        let state = AppState::new(conn);
        let (server, _) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id FROM mail WHERE id IN (2, 5)" })),
            1 => Says::Calls("open", json!({ "message": 5, "part": 1 })),
            // 3 is a message too, but nothing showed it to the model.
            _ => Says::Text("The rent is 900 francs [5]. The boat is booked [2, 3]. See [5] and [4711].".into()),
        })
        .await;
        let answer = answer(&line(&state, &server, "t"), asked("what do I pay?"), &Silent).await.unwrap();
        assert_eq!(answer.text, "The rent is 900 francs [1]. The boat is booked [2]. See [1] and.");
        let sources: Vec<_> = answer.sources.iter().map(|source| (source.id, source.file.as_deref(), source.page)).collect();
        assert_eq!(sources, [(5, Some("contract.pdf"), Some(2)), (2, None, None)]);
    }

    #[tokio::test]
    async fn earlier_questions_go_along_masked_and_without_their_answers() {
        let state = AppState::new(mailbox());
        let (server, got) = model(|_, _| Says::Text("Yes.".into())).await;
        let earlier = |question: &str, sources: &[i64]| Earlier { question: question.into(), sources: sources.into() };
        let question = Question {
            question: "and when?".into(),
            earlier: vec![earlier("the first", &[]), earlier("a", &[]), earlier("b", &[]), earlier("what did\nKaty write?", &[1, 2]), earlier(&"x".repeat(400), &[])],
            ..Question::default()
        };
        answer(&line(&state, &server, "t"), question, &Silent).await.unwrap();
        let bodies = got.bodies.lock().unwrap();
        let said = bodies[0]["messages"][1].to_string();
        assert!(said.contains("- what did [NAME_1] write? (answered from the messages 1, 2)") && said.contains("Question: and when?"), "{said}");
        assert!(!said.contains("the first") && !said.contains(&"x".repeat(301)) && said.contains(&"x".repeat(300)), "{said}");
    }

    // Mail in another language pulled answers away from the question's own.
    #[tokio::test]
    async fn the_answer_is_asked_for_in_the_language_of_the_question_not_of_the_mail() {
        let state = AppState::new(mailbox());
        let (server, got) = model(|_, _| Says::Text("Nothing.".into())).await;
        answer(&line(&state, &server, "t"), asked("how much did I pay?"), &Silent).await.unwrap();
        let said = got.bodies.lock().unwrap()[0]["messages"][1].to_string();
        assert!(said.contains("Question: how much did I pay?\\n\\nWrite the answer in the language of this question, even where the mail is in another one."), "{said}");
    }

    #[tokio::test]
    async fn a_sum_of_money_is_asked_for_through_collect_and_not_message_by_message() {
        let state = AppState::new(mailbox());
        let (server, got) = model(|_, _| Says::Text("Nothing.".into())).await;
        answer(&line(&state, &server, "t"), asked("how much did I pay?"), &Silent).await.unwrap();
        let told = got.bodies.lock().unwrap()[0]["messages"][0]["content"].as_str().unwrap().to_string();
        assert!(told.contains("For an amount from many messages, such as what was paid in a month, find them with sql, read the amounts with collect in one call, and add up in sql. Do not open them one by one for it: open a message only to show or check one."), "{told}");
    }

    #[tokio::test]
    async fn a_question_about_a_conversation_reads_nothing_else() {
        let state = AppState::new(mailbox());
        let (server, got) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id FROM mail ORDER BY id" })),
            _ => Says::Text("Done.".into()),
        })
        .await;
        let question = Question { message_id: Some(2), ..asked("what is settled?") };
        answer(&line(&state, &server, "t"), question, &Silent).await.unwrap();
        let bodies = got.bodies.lock().unwrap();
        let (first, last) = (bodies[0].to_string(), bodies[1].to_string());
        assert!(first.contains("Its messages are 1, 2, 3, and only these can be read."), "{first}");
        assert!(!first.contains("remote_search"), "{first}");
        assert!(last.contains("[1]\\n[2]\\n[3]") && !last.contains("[4]"), "{last}");

        let question = Question { message_id: Some(4711), ..asked("what is settled?") };
        assert!(answer(&line(&state, &server, "t"), question, &Silent).await.is_err());
        assert_eq!(bodies.len(), 2, "nothing is sent about a conversation that is gone");
    }

    #[tokio::test]
    async fn an_answer_without_a_look_at_the_mail_says_so() {
        let state = AppState::new(mailbox());
        let (server, _) = model(|_, _| Says::Text("You owe nothing.".into())).await;
        let answer = answer(&line(&state, &server, "t"), asked("what do I owe?"), &Silent).await.unwrap();
        assert_eq!(answer.incomplete.as_deref(), Some(WITHOUT_LOOKING));
    }

    #[tokio::test]
    async fn an_answer_in_html_is_cleaned_and_given_as_text_too() {
        let state = AppState::new(mailbox());
        let (server, _) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id, from_name FROM mail WHERE id = 1" })),
            _ => Says::Text(r#"<p>From <b>[NAME_1] [NAME_2]</b>. [1]</p><ul><li onclick="x()">One <a href="https://bad.example">mail</a></li></ul>"#.into()),
        })
        .await;
        let answer = answer(&line(&state, &server, "t"), asked("who wrote?"), &Silent).await.unwrap();
        assert_eq!(answer.html.as_deref(), Some("<p>From <b>Omar Haddad</b>. [1]</p><ul><li>One mail</li></ul>"));
        assert_eq!(answer.text, "From Omar Haddad. [1]\n- One mail");
    }

    #[tokio::test]
    async fn figures_that_were_not_read_go_back_and_are_named_when_they_stay() {
        for (second, unproven) in [("There are 3 [1].", vec![]), ("There are 4711 [1].", vec!["4711"])] {
            let state = AppState::new(mailbox());
            let (server, got) = model(move |n, _| match n {
                0 => Says::Calls("sql", json!({ "query": "SELECT 3 AS many, 1 AS id" })),
                1 => Says::Text("There are 4711 [1].".into()),
                _ => Says::Text(second.into()),
            })
            .await;
            let answer = answer(&line(&state, &server, "t"), asked("how many of the 20?"), &Silent).await.unwrap();
            assert_eq!((answer.requests, answer.unproven), (3, unproven.into_iter().map(String::from).collect()));
            let told = got.bodies.lock().unwrap()[2]["messages"].as_array().unwrap().last().unwrap().to_string();
            assert!(told.contains("These figures") && told.contains("4711"), "{told}");
        }
    }

    #[tokio::test]
    async fn an_answer_that_ran_out_of_requests_can_go_on() {
        let state = AppState::new(mailbox());
        let (server, _) = model(|n, _| if n < 11 { Says::Calls("sql", json!({ "query": "SELECT id FROM mail WHERE id = 1" })) } else { Says::Text("So far one [1].".into()) }).await;
        let answer = answer(&line(&state, &server, "t"), asked("who wrote?"), &Silent).await.unwrap();
        assert!(answer.cut && answer.incomplete.is_none());
    }

    #[tokio::test]
    async fn a_question_that_goes_on_starts_from_the_messages_it_had() {
        let state = AppState::new(mailbox());
        let (server, got) = model(|_, _| Says::Text("No more.".into())).await;
        let before = |question: &str| Earlier { question: question.into(), sources: vec![1] };
        for last in ["who wrote?", "when?"] {
            let onward = Question { earlier: vec![before(last)], ..asked("who wrote?") };
            answer(&line(&state, &server, "t"), onward, &Silent).await.unwrap();
        }
        let told: Vec<bool> = got.texts().iter().map(|text| text.contains("(answered from the messages 1)") && text.contains("ran out of requests")).collect();
        assert_eq!(told, [true, false]);
    }

    #[tokio::test]
    async fn the_answer_is_shown_while_it_is_written_with_the_details_back_and_without_ids() {
        let state = AppState::new(mailbox());
        let (server, _) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id, from_name FROM mail WHERE id = 1" })),
            _ => Says::Text("From [NAME_1] [NAME_2] [1].".into()),
        })
        .await;
        let live = Mutex::new(Vec::new());
        let tell = |told| {
            if let Told::Live(said) = told {
                live.lock().unwrap().push(format!("{} {}|{}|{}", said.token, said.round, said.thought, said.text));
            }
        };
        answer(&line(&state, &server, "t").telling(&tell), asked("who wrote?"), &Silent).await.unwrap();
        let live = live.into_inner().unwrap();
        assert_eq!(live.last().unwrap(), "t 2|Thinking it over.|From Omar Haddad.");
        assert!(live.iter().all(|said| !said.contains("[NAME_")), "{live:?}");
    }

    /// Asks with the review on, which is how the app comes. `decide` is told each request that waits.
    async fn reviewed(decide: impl Fn(&AppState, i64) + Sync) -> (Result<Answer>, usize, Vec<String>) {
        let conn = mailbox();
        db::set_setting(&conn, "ai_preview", "on").unwrap();
        let state = AppState::new(conn);
        let (server, got) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id, from_name FROM mail WHERE id = 1" })),
            1 => Says::Calls("open", json!({ "message": 1 })),
            _ => Says::Text("Omar [1].".into()),
        })
        .await;
        let shown = Mutex::new(Vec::new());
        let tell = |told| {
            if let Told::Review(review) = told {
                assert_eq!((review.token.as_str(), review.host.as_str()), ("t", "127.0.0.1"));
                shown.lock().unwrap().push(review.text);
                decide(&state, review.number);
            }
        };
        let said = answer(&line(&state, &server, "t").telling(&tell), asked("who wrote?"), &Silent).await;
        let requests = got.bodies.lock().unwrap().len();
        let shown = shown.into_inner().unwrap();
        (said, requests, shown)
    }

    #[tokio::test]
    async fn each_request_waits_until_the_user_lets_it_go() {
        let (said, requests, shown) = reviewed(|state, number| state.ai_calls.allow("t", Some(number))).await;
        assert_eq!((said.unwrap().sources.len(), requests, shown.len()), (1, 3, 3));
        assert!(shown[0].contains("who wrote?") && !shown[0].contains("[NAME_1]"), "{}", shown[0]);
        assert!(shown[1].contains("[NAME_1]") && !shown[1].contains("Omar"), "{}", shown[1]);
    }

    #[tokio::test]
    async fn the_rest_of_a_question_can_be_let_go_at_once() {
        let (said, requests, shown) = reviewed(|state, _| state.ai_calls.allow("t", None)).await;
        assert!(said.is_ok());
        assert_eq!((requests, shown.len()), (3, 1));
    }

    #[tokio::test]
    async fn a_question_stopped_at_a_request_sends_no_more() {
        let decide = |state: &AppState, number| match number {
            1 => state.ai_calls.allow("t", Some(1)),
            _ => state.ai_calls.stop("t"),
        };
        let (said, requests, shown) = reviewed(decide).await;
        assert_eq!(said.map(|_| ()).map_err(|Error(why)| why), Err("Stopped.".into()));
        assert_eq!((requests, shown.len()), (1, 2));
    }
}
