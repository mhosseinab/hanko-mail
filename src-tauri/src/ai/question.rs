//! Ask Hanko: a question about the user's mail, which the model answers with the tools.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::Deserialize;

use super::agent::{work_remembering, Memory, Task, Worked, STEPS};
use super::answer::{Answer, Cited, Live, Told};
use super::cite::numbered;
use super::figures::unsupported;
use super::html::{formatted, plain};
use super::prompts::ABOUT_THE_MAIL;
use super::resume::{Scope, INTERRUPTED};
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

/// An earlier question of the same chat, with the messages its answer came from.
#[derive(Debug, Default, Deserialize, serde::Serialize, Clone, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "AiEarlier"))]
pub struct Earlier {
    pub question: String,
    pub sources: Vec<i64>,
}

#[derive(Default, PartialEq, Deserialize, serde::Serialize)]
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
For open tasks and unanswered requests, start with the last three months and say which period you checked. Respect any period the user specifies.
For an English financial report, income and expense breakdown, or tax summary over a period, call financial_report alone. For calendar quarters use Q1 Jan-Mar, Q2 Apr-Jun, Q3 Jul-Sep, Q4 Oct-Dec. If the year is missing use the latest such quarter that has started. Choose payment dates by default or invoice dates when requested. This report only summarizes amounts on documents. Never treat it as a tax return, decide deductibility or estimate tax owed.
For an English question asking how much all current subscriptions cost each month, always call recurring_costs as your first and only tool. It searches all allowed mail, checks receipts, separates annual renewals and returns the final answer per currency itself.
For other questions about subscription costs, look back at least a year for annual renewals. Search for receipts, invoices, payments, plan changes and cancellations as well as subscriptions, in the languages of the mail. Collect the service, plan, billing period, amount, currency and status. Join the collected messages to mail by id for account and date. Count each active plan once at its latest confirmed price. Check for duplicate receipts across accounts, separate paid plans, cancellations and free trials. Use SQL for a monthly total per currency. Show less frequent charges and their monthly equivalents separately, with sources. State what is uncertain or missing.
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
    } else {
        said += "Search all allowed mail across all accounts and folders. Only narrow to one account, folder or conversation if the question asks for it. Earlier sources do not limit this search. For a search by body text, check for missing text (text IS NULL) in the relevant period. Use remote_search if it could change the answer, then search again with sql. Say what you could not check.\n\n";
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

#[cfg(test)]
pub(super) async fn answer(line: &Line<'_>, asked: Question, notifier: &dyn Notifier) -> Result<Answer> {
    ask(line, asked, notifier, None).await
}

/// Each attempt has a fresh line and review decisions, even for an existing question.
pub(super) async fn ask(line: &Line<'_>, asked: Question, notifier: &dyn Notifier, resume: Option<String>) -> Result<Answer> {
    line.stop.begin_question()?;
    let result = run(line, asked, notifier, resume).await;
    if line.persist && !line.state.ai_calls.paused.contains(&line.stop.token) {
        super::resume::discard(line.state, line.stop.token.clone()).await?;
    }
    result
}

async fn run(line: &Line<'_>, asked: Question, notifier: &dyn Notifier, resume: Option<String>) -> Result<Answer> {
    let about = asked.message_id;
    let settings = line.state.read(move |conn| {
        let within = about.map(|id| db::thread_messages(conn, id)).transpose()?;
        let within = within.map(|messages| messages.iter().map(|message| message.id).collect::<Vec<_>>());
        Ok((settings::ai_files_on(conn)?, settings::ai_review_on(conn)?, within, super::prompts::never_send(conn)?))
    });
    let (files, review, within, never) = settings.await?;
    if within.as_ref().is_some_and(Vec::is_empty) {
        return Err(Error("This conversation is no longer there.".into()));
    }
    let scope = Scope { asked, within, files, never, server: line.config.server.clone(), model: line.config.model.clone() };
    let shelf = &line.state.ai_calls.paused;
    let mut desk = match resume.as_deref() {
        Some(token) => {
            let names = line.look_for_model(|db| db.turn(db::known_names)).await?;
            let mut desk = Desk::recover(line, token, &scope).await?;
            desk.refresh_names(names);
            desk
        }
        None => Desk::new(line.look_for_model(known).await?, scope.within.clone()),
    };
    desk.can_pause = true;
    let question = worded(&scope.asked, scope.within.as_deref(), &mut desk.mask);
    let subject = listed(&scope.asked.question);
    let tools = Tools::new(line, &subject, desk, notifier, review).saving(&scope);
    if resume.is_some() {
        tools.recheck().await?;
    }
    let result = Box::pin(finish(line, &tools, &scope, &subject, question, resume.is_some())).await;
    if let Err(error) = result {
        line.stop.or(std::future::ready(Ok(()))).await?;
        if error.0 != "Stopped." {
            if super::agent::context_error(&error) { tools.desk().reduce_memory() }
            let saved = tools.save_step().await;
            let desk = std::mem::take(&mut *tools.desk());
            shelf.save(line, scope, desk, line.persist && saved.is_ok());
            saved?;
        }
        return Err(Error(error.0.strip_prefix(INTERRUPTED).unwrap_or(&error.0).into()));
    }
    result
}

async fn finish(line: &Line<'_>, tools: &Tools<'_>, scope: &Scope, subject: &str, question: String, resumed: bool) -> Result<Answer> {
    let instruction = instruction();
    let mut can = offered(scope.files);
    // What the mail servers find is not in the conversation.
    can.retain(|tool| scope.within.is_none() || !matches!(tool.name, "remote_search" | super::tools::RECURRING | super::tools::FINANCIAL));
    let hiding = || tools.hidden();
    let live = |round: usize, thought: &str, text: &str| {
        let show = |said: &str| tools.desk().mask.show(&numbered(said, |_| false).0);
        line.tell(Told::Live(Live { token: line.stop.token.clone(), round: round as i64, thought: show(thought), text: show(&words(text)) }));
    };
    // What the person says themselves needs no proof, nor does the day.
    let given = format!("{question}\n{}\n", chrono::Local::now().format("%Y-%m-%d"));
    let wrong = |said: &str| unsupported(&words(said), &given, &tools.desk().evidence);
    let check = |said: &str| objection(&wrong(said), !tools.desk().uncollected.is_empty());
    let said = if let Some(text) = Box::pin(tools.resume()).await? {
        Worked { text, cut: false }
    } else {
        let recall = || tools.desk().summary();
        let memory = Memory { goal: &question, recall: &recall };
        let prompt = if resumed { format!("{question}\n\n{}", recall()) } else { question.clone() };
        let task = Task { kind: "ask", subject, instruction: &instruction, question: &prompt, tools: can, review: tools.review.then_some(&hiding), live: Some(&live) };
        work_remembering(line, task, check, |name, inputs| Box::pin(tools.call(name, inputs)), Some(memory)).await?
    };
    tools.answering();
    let unproven = wrong(&said.text);
    Ok(Answer { unproven, ..with_sources(line, tools, &said).await? })
}

/// A single opportunity to repair incomplete totals and unsupported figures.
fn objection(figures: &[String], partial: bool) -> Option<String> {
    let mut why = String::new();
    if partial {
        why += "The collection was partial. Check what was missed, collect the missing facts and recalculate in SQL. If gaps remain, label the subtotal as partial and explain what is missing. ";
    }
    if !figures.is_empty() {
        why += &format!("These figures of your answer stand in no result of a tool: {}. Look them up, or work them out in SQL. Leave out what you cannot find. ", figures.join("; "));
    }
    (!why.is_empty()).then(|| why + "Then give the whole answer again, without a word about this correction.")
}

/// An answer without its formatting.
fn words(said: &str) -> String {
    formatted(said).map_or_else(|| said.to_string(), |html| plain(&html))
}

/// What the model said as the user reads it: with their details, and with numbers for the messages.
async fn with_sources(line: &Line<'_>, tools: &Tools<'_>, said: &Worked) -> Result<Answer> {
    let Worked { text: said, cut } = said;
    let (incomplete, left_out, read, opened) = {
        let desk = tools.desk();
        let read = desk.read.clone();
        (desk.incomplete(), desk.held.len() as i64, read, desk.opened.clone())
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
        incomplete,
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
    use super::super::tools::WITHOUT_LOOKING;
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
    async fn all_mail_includes_other_accounts_and_folders_but_keeps_the_exclusions() {
        let conn = mailbox();
        conn.execute_batch("INSERT INTO accounts (id, address, display_name, kind) VALUES (2, 'second@example.org', 'Katy Reid', 'pop3');
            INSERT INTO folders (id, account_id, path, name, role) VALUES (20, 2, 'Archive', 'Archive', 'archive');
            UPDATE messages SET account_id = 2 WHERE id = 3;
            UPDATE message_folders SET folder_id = 20 WHERE message_id = 3;").unwrap();
        let state = AppState::new(conn);
        let (server, got) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id, account FROM mail WHERE id IN (1, 3, 9, 11, 12, 14) ORDER BY id" })),
            _ => Says::Text("Both messages [1, 3].".into()),
        }).await;
        let result = answer(&line(&state, &server, "t"), asked("Which messages?"), &Silent).await.unwrap();
        assert_eq!(result.sources.iter().map(|m| m.account_id).collect::<Vec<_>>(), [1, 2]);
        let sent = sent(&got);
        assert!(sent.contains("2 rows.") && !sent.contains("second@example.org"));
        assert!(sent.contains("all allowed mail across all accounts and folders"));
    }

    #[tokio::test]
    async fn all_mail_warns_even_when_the_model_ignores_an_unreachable_account() {
        let state = AppState::new(mailbox());
        let (server, _) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id FROM mail WHERE id = 1" })),
            1 => Says::Calls("remote_search", json!({ "words": ["boat"] })),
            _ => Says::Text("Only one [1].".into()),
        }).await;
        let result = answer(&line(&state, &server, "t"), asked("Which boats?"), &Silent).await.unwrap();
        assert!(result.incomplete.is_some_and(|why| why.contains("folders") && !why.contains('@')));
    }

    #[tokio::test]
    async fn all_mail_reports_pending_downloads_until_the_same_search_finishes() {
        use crate::server_search::tests::{mailbox, server};

        for repeat in [false, true] {
            let state = mailbox(205).await;
            state.write(|conn| db::set_setting(conn, "ai_preview", "off")).await.unwrap();
            state.interactive.lock().await.insert(1, server(1..=205).await.0);
            let searches = if repeat { 2 } else { 1 };
            let (model, _) = model(move |n, _| match n {
                n if n < searches => Says::Calls("remote_search", json!({ "words": ["nine"] })),
                n if n == searches => Says::Calls("sql", json!({ "query": "SELECT count(*) FROM mail WHERE words MATCH 'nine'" })),
                _ => Says::Text("Done.".into()),
            }).await;
            let result = answer(&line(&state, &model, "t"), asked("Which boats?"), &Silent).await.unwrap();
            assert_eq!(result.incomplete.is_some(), !repeat);
        }
    }

    #[tokio::test]
    async fn all_mail_requires_a_successful_lookup_even_after_a_skill_or_failed_query() {
        let state = AppState::new(mailbox());
        let (server, _) = model(|n, _| match n {
            0 => Says::Calls("skill", json!({ "name": "sum_over_messages" })),
            1 => Says::Calls("sql", json!({ "query": "SELECT id FROM nonexistent" })),
            _ => Says::Text("Nothing due.".into()),
        }).await;
        let result = answer(&line(&state, &server, "t"), asked("What is due?"), &Silent).await.unwrap();
        assert!(result.incomplete.is_some());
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

#[cfg(test)]
mod recurring_tests {
    use serde_json::json;

    use super::*;
    use crate::ai::evaluation::{add, empty, Mail, LENA};
    use crate::ai::fake_model::{line, model, Says};
    use crate::state::AppState;
    use crate::sync::Silent;

    async fn costs(rules: serde_json::Value) -> Answer {
        let conn = empty();
        let today = chrono::Local::now().date_naive();
        for (id, age, body) in [
            (1, 31, "Flute monthly subscription paid EUR 6."),
            (2, 1, "Flute monthly subscription paid 8,30 €. Tax EUR 1.20."),
            (3, 1, "Payment receipt for Flute EUR 8.30."),
            (4, 2, "Books monthly subscription paid EUR 5.85."),
            (5, 3, "Storage subscription paid USD 99.99 annually."),
            (6, 9, "Movies subscription paid EUR 12 per month."),
            (7, 0, "Movies subscription cancelled."),
            (8, 0, "News subscription free trial, EUR 10 monthly afterwards."),
            (9, 0, "Private monthly subscription EUR 500."),
            (10, 0, "Payment receipt for Chess EUR 4.99."),
        ] {
            let day = (today - chrono::Days::new(age)).to_string();
            add(&conn, Mail { id, thread: "bills", day: &day, from: LENA, to: "Katy Reid", subject: "Receipt", body, folder: if id == 9 { 12 } else { 10 } });
        }
        conn.execute_batch("INSERT INTO accounts (id, address, display_name, kind) VALUES (2, 'work@example.org', 'Katy Reid', 'imap');
            INSERT INTO folders (id, account_id, path, name, role) VALUES (20, 2, 'Archive', 'Archive', 'archive');
            UPDATE messages SET account_id = 2 WHERE id IN (3,4);
            UPDATE message_folders SET folder_id = 20 WHERE message_id IN (3,4);").unwrap();
        let state = AppState::new(conn);
        let (server, got) = model(move |n, _| match n {
            0 => Says::Calls("recurring_costs", json!({"terms":["flute"]})),
            1 => Says::Text(rules.to_string()),
            _ => Says::Text("I guessed EUR 500.".into()),
        }).await;
        let asked = Question { question: "HOW MUSH I PAY FOR MY SUBSCRIPTIONS EVERY MONTH".into(), ..Question::default() };
        let result = answer(&line(&state, &server, "t"), asked, &Silent).await.unwrap();
        let sent = got.texts().join(" ");
        assert!(sent.contains("Books") && !sent.contains("Private monthly") && !sent.contains("@example.org") && !sent.contains("Katy"));
        result
    }

    #[tokio::test]
    async fn executes_price_selections_and_plan_groups_locally_across_mailboxes() {
        let result = costs(json!({"rules":[
            {"plan":"Flute","ids":[1,2],"kind":"monthly","price":1},
            {"plan":"Flute","ids":[3],"kind":"copy"},
            {"plan":"Books","ids":[4],"kind":"monthly","price":1},
            {"plan":"Storage","ids":[5],"kind":"annual","price":1},
            {"plan":"Movies","ids":[6],"kind":"monthly","price":1},
            {"plan":"Movies","ids":[7],"kind":"cancelled"},
            {"plan":"News","ids":[8],"kind":"trial"},
            {"plan":"Chess","ids":[10],"kind":"possible","price":1}
        ]})).await;
        assert!(result.text.contains("EUR 14.15") && result.text.contains("USD 8.33") && result.text.contains("EUR 4.99"), "{}", result.text);
        assert!(result.sources.iter().any(|m| m.account_id == 2 && m.id == 4));
        assert!(result.sources.iter().any(|m| m.account_id == 1 && m.id == 2));
        assert!(result.incomplete.is_none() && result.unproven.is_empty());
        assert_eq!(result.requests, 2);
    }

    #[tokio::test]
    async fn invalid_selections_and_missing_rules_cannot_become_a_total() {
        let result = costs(json!({"rules":[
            {"plan":"Flute","ids":[2,9],"kind":"monthly","price":500},
            {"plan":"Chess","ids":[10],"kind":"monthly","price":1}
        ]})).await;
        assert!(result.incomplete.is_some());
        assert!(!result.text.contains("500") && !result.text.contains("Confirmed monthly"));
    }
}

#[cfg(test)]
mod recovery_tests {
    use serde_json::json;

    use super::*;
    use crate::ai::evaluation::{add, empty, Mail, LENA};
    use crate::ai::fake_model::{line, model, Says};
    use crate::state::AppState;
    use crate::sync::Silent;

    #[tokio::test]
    async fn rechecks_an_ignored_recurring_receipt_even_after_a_long_header() {
        let conn = empty();
        let body = format!("{}Music monthly plan paid EUR 6.99, renews next month.", "header ".repeat(200));
        let day = chrono::Local::now().date_naive().to_string();
        add(&conn, Mail { id: 1, thread: "bills", day: &day, from: LENA, to: "Katy Reid", subject: "Receipt", body: &body, folder: 10 });
        let state = AppState::new(conn);
        let (server, got) = model(|n, _| match n {
            0 => Says::Calls("recurring_costs", json!({"terms":[]})),
            1 => Says::Text(json!({"rules":[], "ignore":[1]}).to_string()),
            _ => Says::Text(json!({"rules":[{"plan":"Music","ids":[1],"kind":"monthly","price":1}]}).to_string()),
        }).await;
        let asked = Question { question: "Monthly subscription costs?".into(), ..Question::default() };
        let result = answer(&line(&state, &server, "t"), asked, &Silent).await.unwrap();
        assert_eq!(result.requests, 3);
        assert!(got.texts()[2].contains("Music monthly"));
        assert!(result.text.contains("EUR 6.99") && result.incomplete.is_none());
    }
}

#[cfg(test)]
mod plan_tests {
    use serde_json::json;

    use super::*;
    use crate::ai::evaluation::{add, empty, Mail, LENA};
    use crate::ai::fake_model::{line, model, Says};
    use crate::state::AppState;
    use crate::sync::Silent;

    #[tokio::test]
    async fn separate_paid_accounts_and_an_old_cancellation_of_an_annual_plan() {
        let conn = empty();
        for (id, age, body) in [
            (1, 21, "Flute monthly subscription paid EUR 4."),
            (2, 1, "Flute monthly subscription paid EUR 8."),
            (3, 170, "Books annual subscription paid EUR 120."),
            (4, 90, "Books subscription cancelled."),
            (5, 5, "Music monthly subscription paid EUR 15."),
            (6, 5, "Music receipt EUR 15."),
        ] {
            let day = (chrono::Local::now().date_naive() - chrono::Days::new(age)).to_string();
            add(&conn, Mail { id, thread: "bills", day: &day, from: LENA, to: "Katy Reid", subject: "Receipt", body, folder: 10 });
        }
        conn.execute_batch("INSERT INTO accounts (id, address, display_name, kind) VALUES (2, 'work@example.org', 'Katy Reid', 'imap');
            INSERT INTO folders (id, account_id, path, name, role) VALUES (20, 2, 'Archive', 'Archive', 'archive');
            UPDATE messages SET account_id = 2 WHERE id IN (2,6);
            UPDATE message_folders SET folder_id = 20 WHERE message_id IN (2,6);").unwrap();
        let state = AppState::new(conn);
        let (server, _) = model(|n, _| match n {
            0 => Says::Calls("recurring_costs", json!({"terms":[]})),
            _ => Says::Text(json!({"rules":[
                {"plan":"Flute","ids":[1,2],"kind":"monthly","price":1},
                {"plan":"Books","ids":[3],"kind":"annual","price":1},
                {"plan":"Books","ids":[4],"kind":"cancelled"},
                {"plan":"Music","ids":[5,6],"kind":"monthly","price":1}
            ]}).to_string()),
        }).await;
        let asked = Question { question: "Monthly subscription costs?".into(), ..Question::default() };
        let result = answer(&line(&state, &server, "t"), asked, &Silent).await.unwrap();
        assert!(result.text.contains("EUR 27.00") && !result.text.contains("Books") && result.text.matches("Music").count() == 1, "{}", result.text);
    }
}
