//! The only file that knows Rig: the connection to the user's model server, and the loop in which
//! a model calls tools until it has an answer. Every request of the loop leaves through `Line`,
//! which lists it and can stop it.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use rig_agent::run::{AgentRun, AgentRunStep, InvalidToolCallAction, ModelTurn, ModelTurnOutcome, PendingToolCall, PromptError, TurnPolicy};
use rig_core::completion::{CompletionRequest, CompletionResponse, ToolDefinition};
use rig_core::error::ProviderError;
use rig_core::message::{AssistantContent, Message, ToolName, UserContent};
use rig_core::providers::openai::wire::{Auth, BodyRewrite, Dialect, Quirks};
use rig_core::providers::openai::OpenAIConfig;
use rig_core::tool::{ToolErrorKind, ToolExecutionError, ToolOutput, ToolResult};
use rig_reqwest::reqwest;
use serde_json::{json, Value};

use super::answer::Hidden;
use super::run::Line;
use super::service::{endpoint, Config, Failed};
use crate::error::{Error, Result};

/// The most requests one question takes.
pub(super) const STEPS: usize = 12;
/// Ends the last of them. It has no tools, and the calls so far are plain text in it: some servers
/// let a model call a tool although the request forbids it, and others refuse calls without tools.
const LAST: &str = "This is the last request: you cannot call a tool any more. Answer the question now, in the language it was asked in, from what you have found above, and say what is still open.";
const UNREADABLE: &str = "The model server's answer could not be read.";

/// Something a model can call while it works.
pub(super) struct Tool {
    pub(super) name: &'static str,
    /// What it does and when to use it, for the model.
    pub(super) about: String,
    /// Its inputs, as a JSON schema.
    pub(super) inputs: Value,
}

/// What a model is to do, and with which tools.
pub(super) struct Task<'t> {
    /// What the list of requests calls it.
    pub(super) kind: &'t str,
    pub(super) subject: &'t str,
    pub(super) instruction: &'t str,
    pub(super) question: &'t str,
    pub(super) tools: Vec<Tool>,
    /// Given when the user looks at every request before it leaves: what is hidden in it.
    pub(super) review: Option<Hiding<'t>>,
}

/// Tells what the placeholders of a question stand for so far.
pub(super) type Hiding<'t> = &'t (dyn Fn() -> Vec<Hidden> + Sync);

/// What a model answered.
#[derive(Debug, PartialEq)]
pub(super) struct Worked {
    pub(super) text: String,
    /// It had to answer, because it had no request left to look further.
    pub(super) cut: bool,
}

/// Lets the model work until it answers. `call` runs a tool by its name; its error goes back to
/// the model, which can correct itself.
pub(super) async fn work<F: std::future::Future<Output = Result<String>>>(
    line: &Line<'_>,
    task: Task<'_>,
    call: impl FnMut(String, Value) -> F,
) -> Result<String> {
    Ok(work_checked(line, task, |_| None, call).await?.text)
}

/// Like `work`, and gives an answer back once when `check` objects to it. The first answer holds
/// when the model has no second one.
pub(super) async fn work_checked<F: std::future::Future<Output = Result<String>>>(
    line: &Line<'_>,
    mut task: Task<'_>,
    check: impl Fn(&str) -> Option<String>,
    mut call: impl FnMut(String, Value) -> F,
) -> Result<Worked> {
    let tools = std::mem::take(&mut task.tools).into_iter().map(definition).collect::<Result<Vec<_>>>()?;
    let mut asking = Asking { line, task, tools, step: 0 };
    let (text, said) = asking.until_answered(AgentRun::new(asking.task.question), &mut call).await?;
    let Some(objection) = check(&text).filter(|_| asking.step < STEPS) else {
        return Ok(Worked { text, cut: asking.step == STEPS });
    };
    let second = asking.until_answered(AgentRun::new(objection).with_history(said), &mut call).await;
    let cut = asking.step == STEPS;
    match second {
        Ok((text, _)) => Ok(Worked { text, cut }),
        // Unless the user stopped it.
        Err(_) => line.stop.or(std::future::ready(Ok(Worked { text, cut }))).await,
    }
}

/// A question on its way, with the requests it took so far.
struct Asking<'a, 't> {
    line: &'a Line<'a>,
    task: Task<'t>,
    tools: Vec<ToolDefinition>,
    step: usize,
}

impl Asking<'_, '_> {
    /// The answer, and all that was said up to it.
    async fn until_answered<F: std::future::Future<Output = Result<String>>>(
        &mut self,
        run: AgentRun,
        call: &mut impl FnMut(String, Value) -> F,
    ) -> Result<(String, Vec<Message>)> {
        let mut run = run.max_turns(STEPS - self.step);
        loop {
            match run.next_step().map_err(unfinished)? {
                AgentRunStep::CallModel { prompt, history, .. } => {
                    let turn = self.ask(prompt, history).await?;
                    let mut outcome = run.model_response(turn).map_err(unfinished)?;
                    while let ModelTurnOutcome::NeedsResolution(wrong) = outcome {
                        let answer = InvalidToolCallAction::skip(format!("There is no tool {}.", wrong.tool_name));
                        outcome = run.resolve_invalid_tool_call(answer).map_err(unfinished)?;
                    }
                }
                AgentRunStep::CallTools { calls } => {
                    for wanted in calls {
                        let answer = match wanted {
                            PendingToolCall::Execute(wanted) => {
                                let done = match call(wanted.name().to_string(), wanted.arguments()).await {
                                    Ok(text) => ToolResult::success(ToolOutput::text(text)),
                                    Err(error) => ToolResult::failed(ToolExecutionError::new(ToolErrorKind::Other, error.0)),
                                };
                                wanted.answer(done)
                            }
                            PendingToolCall::Malformed(wanted) => wanted.answer(None),
                            _ => return Err(Error(UNREADABLE.into())),
                        };
                        run.answer(answer).map_err(unfinished)?;
                    }
                }
                AgentRunStep::Done(response) => {
                    return match response.output().trim() {
                        "" => Err(Error(UNREADABLE.into())),
                        text => Ok((text.to_string(), response.messages().to_vec())),
                    }
                }
            }
        }
    }

    /// One request of the loop.
    async fn ask(&mut self, prompt: Arc<Message>, history: Vec<Arc<Message>>) -> Result<ModelTurn> {
        let Asking { line, task, tools, step } = self;
        let mut sent = history.iter().chain([&prompt]).map(|message| said(message)).collect::<Vec<_>>().join("\n\n");
        *step += 1;
        let request = if *step == STEPS && !tools.is_empty() {
            sent = format!("{sent}\n\n{LAST}");
            CompletionRequest::new(sent.clone())
        } else {
            CompletionRequest::new(prompt).messages(history).tools(tools.clone())
        };
        let request = request.preamble(task.instruction.to_string());
        if let Some(hidden) = task.review {
            line.review(task.instruction, &sent, hidden()).await?;
        }
        let response = line.send(task.kind, task.subject, &sent, complete(&line.config, line.key.as_deref(), request)).await?;
        let names: BTreeSet<String> = tools.iter().map(|tool| tool.name.to_string()).collect();
        let policy = TurnPolicy::new(names, None, None).map_err(|error| unusable(&error))?;
        Ok(ModelTurn::new(response.head(), response.choice.clone(), response.usage, policy, response.raw.clone()))
    }
}

/// One request without tools.
pub(super) async fn ask_once(line: &Line<'_>, task: Task<'_>) -> Result<String> {
    work(line, task, |_, _| std::future::ready(Err(Error(UNREADABLE.into())))).await
}

fn definition(tool: Tool) -> Result<ToolDefinition> {
    let name = ToolName::new(tool.name).map_err(|error| unusable(&error))?;
    Ok(ToolDefinition::new(name, tool.about, tool.inputs))
}

/// A message as the list of requests shows it.
fn said(message: &Message) -> String {
    let parts: Vec<String> = match message {
        Message::System { content } => vec![content.clone()],
        Message::User { content } => content
            .iter()
            .flat_map(|part| match part {
                UserContent::ToolResult(result) => result.content.iter().map(|part| part.to_text("(image)")).collect(),
                part => part.as_text().map(|text| vec![text.to_string()]).unwrap_or_default(),
            })
            .collect(),
        Message::Assistant(message) => message
            .content
            .iter()
            .filter_map(|part| match part {
                AssistantContent::ToolCall(call) => Some(format!("{} {}", call.function.name, Value::from(call.function.arguments.clone()))),
                part => part.as_text().map(str::to_string),
            })
            .collect(),
    };
    parts.join("\n\n")
}

fn unfinished(error: PromptError) -> Error {
    match error {
        PromptError::MaxTurns { max_turns, .. } => Error(format!("The model found no answer in {max_turns} steps.")),
        error => unusable(&error),
    }
}

fn unusable(error: &dyn std::fmt::Display) -> Error {
    Error(format!("The model server's answer could not be used: {error}"))
}

/// One request that holds no mail, so it is not listed, and its answer.
pub(super) async fn chat(config: &Config, key: Option<&str>, system: &str, user: &str) -> Result<String> {
    let request = CompletionRequest::new(user).preamble(system.to_string());
    let response = complete(config, key, request).await.map_err(|failed| failed.error)?;
    let text: String = response.choice.iter().filter_map(AssistantContent::as_text).collect();
    match text.trim() {
        "" => Err(Error(UNREADABLE.into())),
        text => Ok(text.to_string()),
    }
}

/// One request and its answer.
async fn complete(config: &Config, key: Option<&str>, request: CompletionRequest) -> std::result::Result<CompletionResponse, Failed> {
    complete_within(Duration::from_secs(120), config, key, request).await
}

async fn complete_within(time: Duration, config: &Config, key: Option<&str>, request: CompletionRequest) -> std::result::Result<CompletionResponse, Failed> {
    let unsent = |error| Failed { error, left: false };
    endpoint(&config.server).map_err(unsent)?;
    let client = reqwest::Client::builder()
        .timeout(time)
        .user_agent("HankoMail")
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| unsent(error.into()))?;
    let mut quirks = Quirks::openai();
    quirks.auth = Auth::OptionalBearer;
    // Sends the instruction as one text: not every server takes it in parts.
    quirks.rewrite = BodyRewrite::Perplexity;
    let request = match config.no_thinking {
        true => request.additional_params(json!({ "reasoning": { "enabled": false } })),
        false => request,
    };
    OpenAIConfig::with_key(&Dialect::gateway("hankomail", "", "").with_quirks(quirks), key.unwrap_or_default())
        .with_base_url(config.server.trim())
        .connect(rig_reqwest::ReqwestClient::from(client))
        .chat(config.model.as_str())
        .call(request)
        .await
        .map_err(failed)
}

/// Why there is no answer, in the server's own words where it gave some: they say more than a
/// status number, such as which model it does not know.
fn failed(error: ProviderError) -> Failed {
    let Some(status) = error.provider_response_status().filter(|status| !status.is_success()) else {
        return match &error {
            ProviderError::Http(why) if caused(&**why, reqwest::Error::is_timeout) => {
                Failed { left: !never_left(&**why), error: Error("The model server took too long to answer.".into()) }
            }
            ProviderError::Http(why) => Failed { left: !never_left(&**why), error: Error(format!("Could not reach the model server: {why}")) },
            _ => Failed { left: true, error: Error(UNREADABLE.into()) },
        };
    };
    let what = match status.as_u16() {
        401 | 403 => "The model server refused the key.".to_string(),
        404 => "The model server does not know this address or this model.".to_string(),
        _ => format!("The model server answered {status}."),
    };
    let body = error.provider_response_json().ok().flatten().unwrap_or_default();
    let said: String = body["error"]["message"].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect();
    let error = Error(if said.is_empty() { what } else { format!("{what} It said: {said}") });
    Failed { error, left: true }
}

/// True when no connection was made, so nothing left this computer.
fn never_left(error: &(dyn std::error::Error + 'static)) -> bool {
    caused(error, |error| error.is_connect() || error.is_builder())
}

/// True when the connection's own error, somewhere below this one, is of that kind.
fn caused(error: &(dyn std::error::Error + 'static), kind: impl Fn(&reqwest::Error) -> bool) -> bool {
    std::iter::successors(Some(error), |error| error.source()).filter_map(|error| error.downcast_ref()).any(kind)
}

#[cfg(test)]
mod tests {
    use super::super::fake_model::{line, model, Got, Says};
    use super::*;
    use crate::state::AppState;

    fn state() -> AppState {
        AppState::new(super::super::evaluation::empty())
    }

    async fn worked(state: &AppState, says: impl Fn(usize, &str) -> Says + Send + Sync + 'static) -> (Result<String>, Got, Vec<String>) {
        let (server, got) = model(says).await;
        let mut called = Vec::new();
        let tool = Tool { name: "look", about: "Looks.".into(), inputs: json!({ "type": "object", "properties": { "at": { "type": "string" } } }) };
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the question", tools: vec![tool], review: None };
        let done = work(&line(state, &server, "t"), task, |name, inputs| {
            called.push(format!("{name} {inputs}"));
            async move {
                match inputs["at"].as_str() {
                    Some("nothing") => Err(Error("Nothing is there.".into())),
                    _ => Ok("three rows".into()),
                }
            }
        })
        .await;
        (done, got, called)
    }

    fn listed(state: &AppState) -> Vec<String> {
        let conn = state.conn();
        let mut listed = conn.prepare("SELECT kind || '|' || subject || '|' || sent_text FROM ai_requests ORDER BY id").unwrap();
        let texts = listed.query_map([], |row| row.get(0)).unwrap().map(|text| text.unwrap()).collect();
        texts
    }

    #[tokio::test]
    async fn the_model_calls_tools_until_it_answers_and_every_request_is_listed_whole() {
        let state = state();
        let (done, got, called) = worked(&state, |n, _| match n {
            0 => Says::Calls("look", json!({ "at": "nothing" })),
            1 => Says::Calls("look", json!({ "at": "mail" })),
            _ => Says::Text(" Three. ".into()),
        })
        .await;
        assert_eq!(done.unwrap(), "Three.");
        assert_eq!(called, [r#"look {"at":"nothing"}"#, r#"look {"at":"mail"}"#]);
        let bodies = got.bodies.lock().unwrap();
        assert_eq!(bodies[0]["messages"], json!([{ "role": "system", "content": "the instruction" }, { "role": "user", "content": "the question" }]));
        assert_eq!(bodies[0]["tools"][0]["function"]["name"], "look");
        let last = &bodies[2]["messages"];
        assert!(last[3].to_string().contains("Nothing is there.") && last[5].to_string().contains("three rows"), "{last}");
        assert_eq!(
            listed(&state),
            [
                "ask|the subject|the question",
                "ask|the subject|the question\n\nlook {\"at\":\"nothing\"}\n\nNothing is there.",
                "ask|the subject|the question\n\nlook {\"at\":\"nothing\"}\n\nNothing is there.\n\nlook {\"at\":\"mail\"}\n\nthree rows",
            ]
        );
    }

    #[tokio::test]
    async fn a_tool_that_does_not_exist_is_answered_so_and_never_run() {
        let (done, got, called) = worked(&state(), |n, _| if n == 0 { Says::Calls("delete", json!({})) } else { Says::Text("Done.".into()) }).await;
        assert_eq!(done.unwrap(), "Done.");
        assert!(called.is_empty());
        assert!(got.bodies.lock().unwrap()[1].to_string().contains("There is no tool delete."));
    }

    #[tokio::test]
    async fn it_ends_after_a_number_of_steps() {
        let (done, got, _) = worked(&state(), |_, _| Says::Calls("look", json!({ "at": "mail" }))).await;
        assert_eq!(done.unwrap_err().0, "The model found no answer in 12 steps.");
        assert_eq!(got.texts().len(), 12);
    }

    #[tokio::test]
    async fn at_the_last_step_it_has_to_answer_from_what_it_found() {
        let state = state();
        let (done, got, _) = worked(&state, |n, _| if n < 11 { Says::Calls("look", json!({ "at": "mail" })) } else { Says::Text("Three.".into()) }).await;
        assert_eq!(done.unwrap(), "Three.");
        let bodies = got.bodies.lock().unwrap();
        assert!(!bodies[10].to_string().contains("This is the last request") && bodies[10]["tools"][0]["function"]["name"] == "look");
        // Some servers let the model call a tool although it is told not to: there is none to call.
        let last = &bodies[11];
        assert!(last.get("tools").is_none() && last.get("tool_choice").is_none() && last["messages"].as_array().unwrap().len() == 2, "{last}");
        let found = last["messages"][1]["content"].as_str().unwrap();
        assert!(found.starts_with("the question") && found.matches("three rows").count() == 11 && found.ends_with(LAST), "{found}");
        assert_eq!(listed(&state)[11], format!("ask|the subject|{found}"));
    }

    #[tokio::test]
    async fn a_single_request_has_no_tools() {
        let state = state();
        let (server, got) = model(|_, _| Says::Text(" Two. ".into())).await;
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the text", tools: Vec::new(), review: None };
        let done = ask_once(&line(&state, &server, "t"), task).await;
        assert_eq!(done.unwrap(), "Two.");
        let body = &got.bodies.lock().unwrap()[0];
        assert_eq!(body["messages"], json!([{ "role": "system", "content": "the instruction" }, { "role": "user", "content": "the text" }]));
        assert!(body.get("tools").is_none() && body.get("tool_choice").is_none());
        assert_eq!(listed(&state), ["ask|the subject|the text"]);
    }

    #[tokio::test]
    async fn an_answer_without_words_is_an_error() {
        let (done, ..) = worked(&state(), |_, _| Says::Text(" ".into())).await;
        assert_eq!(done.unwrap_err().0, "The model server's answer could not be read.");
    }

    #[tokio::test]
    async fn the_server_s_own_words_come_with_its_error() {
        let state = state();
        let (done, ..) = worked(&state, |_, _| Says::Fails("too\nbusy")).await;
        assert_eq!(done.unwrap_err().0, "The model server answered 500 Internal Server Error. It said: toobusy");
        assert_eq!(listed(&state).len(), 1); // it did leave
    }

    async fn checked(state: &AppState, says: impl Fn(usize, &str) -> Says + Send + Sync + 'static) -> (Result<Worked>, Got) {
        let (server, got) = model(says).await;
        let tool = Tool { name: "look", about: "Looks.".into(), inputs: json!({ "type": "object", "properties": {} }) };
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the question", tools: vec![tool], review: None };
        let check = |text: &str| text.contains("Four").then(|| "Four is wrong.".to_string());
        let done = work_checked(&line(state, &server, "t"), task, check, |_, _| async { Ok("three rows".into()) }).await;
        (done, got)
    }

    fn worked_out(text: &str, cut: bool) -> Worked {
        Worked { text: text.into(), cut }
    }

    #[tokio::test]
    async fn an_answer_with_an_objection_goes_back_once_with_all_that_was_said() {
        let (done, got) = checked(&state(), |n, _| match n {
            0 | 2 => Says::Calls("look", json!({})),
            1 => Says::Text("Four.".into()),
            _ => Says::Text("Three.".into()),
        })
        .await;
        assert_eq!(done.unwrap(), worked_out("Three.", false));
        let bodies = got.bodies.lock().unwrap();
        let again = bodies[2]["messages"].to_string();
        assert!(again.contains("the question") && again.contains("three rows") && again.contains("Four.") && again.contains("Four is wrong."), "{again}");
        assert_eq!((bodies.len(), bodies[2]["tools"][0]["function"]["name"].as_str()), (4, Some("look")));
        drop(bodies);
        // It is not asked a third time.
        let (done, got) = checked(&state(), |_, _| Says::Text("Four.".into())).await;
        assert_eq!((done.unwrap(), got.texts().len()), (worked_out("Four.", false), 2));
    }

    #[tokio::test]
    async fn the_first_answer_holds_when_there_is_no_second() {
        let (done, _) = checked(&state(), |n, _| if n == 0 { Says::Text("Four.".into()) } else { Says::Fails("busy") }).await;
        assert_eq!(done.unwrap(), worked_out("Four.", false));
        let state = std::sync::Arc::new(state());
        let stopping = state.clone();
        let (done, _) = checked(&state, move |n, _| {
            if n == 1 {
                stopping.ai_calls.stop("t");
            }
            Says::Text("Four.".into())
        })
        .await;
        assert_eq!(done.unwrap_err().0, "Stopped.");
    }

    #[tokio::test]
    async fn an_answer_at_the_last_step_is_cut_and_does_not_go_back() {
        let (done, got) = checked(&state(), |n, _| if n < 11 { Says::Calls("look", json!({})) } else { Says::Text("Four.".into()) }).await;
        assert_eq!((done.unwrap(), got.texts().len()), (worked_out("Four.", true), 12));
        // The second answer has only the steps that are left.
        let (done, got) = checked(&state(), |n, _| if n == 5 || n == 11 { Says::Text("Four.".into()) } else { Says::Calls("look", json!({})) }).await;
        assert_eq!((done.unwrap(), got.texts().len()), (worked_out("Four.", true), 12));
        assert!(got.bodies.lock().unwrap()[11].to_string().contains("This is the last request"));
    }

    fn request() -> CompletionRequest {
        CompletionRequest::new("the text").preamble("the instruction".to_string())
    }

    fn at(server: &str) -> Config {
        Config { server: server.into(), model: "small".into(), on: true, no_thinking: true }
    }

    #[tokio::test]
    async fn a_request_is_sent_as_before_rig() {
        let (server, got) = model(|_, _| Says::Text("hello".into())).await;
        assert_eq!(complete(&at(&format!("{server}/")), None, request()).await.ok().unwrap().text(), "hello");
        assert_eq!(
            got.bodies.lock().unwrap()[0],
            json!({
                "model": "small",
                "messages": [{ "role": "system", "content": "the instruction" }, { "role": "user", "content": "the text" }],
                "reasoning": { "enabled": false },
            })
        );
    }

    #[tokio::test]
    async fn it_is_known_whether_a_request_that_failed_has_left() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        for (server, says) in [
            (format!("http://{closed}/v1"), "Could not reach the model server: "),
            ("http://mail.example.com/v1".into(), "Use an https:// address for a server that is not on this computer."),
        ] {
            let failed = complete(&at(&server), None, request()).await.err().unwrap();
            assert!(!failed.left && failed.error.0.starts_with(says), "{}", failed.error.0);
        }
        let (server, _) = model(|_, _| Says::Fails("no")).await;
        assert!(complete(&at(&server), None, request()).await.err().unwrap().left);
    }

    #[tokio::test]
    async fn an_answer_that_takes_too_long_is_said_so() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let _ = stream.read(&mut [0u8; 4096]).await;
            // Some servers begin at once, and then think.
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n").await;
            std::future::pending::<()>().await;
        });
        let failed = complete_within(Duration::from_millis(300), &at(&address), None, request()).await.err().unwrap();
        assert_eq!(failed.error.0, "The model server took too long to answer.");
        assert!(failed.left);
    }
}
