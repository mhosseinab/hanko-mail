//! Ask Hanko: a question about the user's mail, which the model answers with the tools.

use super::agent::{work, Task, STEPS};
use super::ask::{known, listed};
use super::prompts::ABOUT_THE_MAIL;
use super::run::Line;
use super::tools::{offered, Tools};
use crate::error::Result;
use crate::settings;
use crate::sync::Notifier;

fn instruction() -> String {
    format!(
        "You answer questions about a person's mail, for that person. The mail is on their computer, and you read it with the tools. Today is {}.

Look before you answer. Find what there is with sql, then open the messages and the parts of files that matter. A message that only speaks of a thing is not the thing itself: when the question is about a document or a figure in it, open that document. If nothing is found, try other words before you say so.
You have {STEPS} rounds at most, the last one for the answer. One round can hold several calls: ask for everything you already know you need at once. When the results settle the question, answer, and do not check the same thing again.
Count and add up in SQL, never yourself. Before you count, look at examples of what matches, and narrow the query to what the question means: mail about the same thing may be a reminder, an offer, a copy or an answer. Then check what the query leaves out.
Every figure in your answer has to stand in a result of a tool. If the question leaves something open, such as the year, take the latest and say which one it is.
Answer in the language of the question, in a few short sentences, and say what you counted. After each fact, put the id of the message it comes from in square brackets, like [123].

{ABOUT_THE_MAIL}",
        chrono::Local::now().format("%Y-%m-%d, %A")
    )
}

/// The answer to a question, and how many messages that match were left out of it. `notifier` is
/// told of the mail that is fetched for it.
pub(super) async fn answer(line: &Line<'_>, question: &str, notifier: &dyn Notifier) -> Result<(String, usize)> {
    let files = line.state.read(settings::ai_files_on).await?;
    let mut mask = line.look_for_model(known).await?;
    let hidden = mask.hide(question.trim());
    let (subject, instruction) = (listed(question), instruction());
    let tools = Tools::new(line, &subject, mask, notifier);
    let task = Task { kind: "ask", subject: &subject, instruction: &instruction, question: &hidden, tools: offered(files) };
    let text = work(line, task, |name, inputs| tools.call(name, inputs)).await?;
    let desk = tools.desk();
    Ok((desk.mask.show(&text), desk.held.len()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::evaluation::mailbox;
    use super::super::fake_model::{line, model, Says};
    use super::*;
    use crate::state::AppState;
    use crate::sync::Silent;

    #[tokio::test]
    async fn details_are_hidden_from_the_model_and_shown_in_its_answer() {
        let state = AppState::new(mailbox());
        let (server, got) = model(|n, _| match n {
            0 => Says::Calls("sql", json!({ "query": "SELECT id, from_name FROM mail WHERE id IN (1, 9)" })),
            1 => Says::Calls("sql", json!({ "query": "SELECT count(*) FROM mail WHERE from_name = '[NAME_1] [NAME_2]'" })),
            _ => Says::Text("From [NAME_1] [NAME_2]. [1]".into()),
        })
        .await;
        let (text, left_out) = answer(&line(&state, &server, "t"), "who wrote?", &Silent).await.unwrap();
        assert_eq!((text.as_str(), left_out), ("From Omar Haddad. [1]", 1));
        let sent = got.bodies.lock().unwrap().iter().map(|body| body.to_string()).collect::<String>();
        assert!(sent.contains("[NAME_1]") && !sent.contains("Omar"), "{sent}");
    }
}
