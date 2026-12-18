//! The only file that knows Rig: the connection to the user's model server, and the loop in which
//! a model calls tools until it has an answer. Every request of the loop leaves through `Line`,
//! which lists it and can stop it.

mod compact;
mod retry;
pub(super) use compact::{context_error, excerpt, reported_window, Memory};

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rig_agent::run::{AgentRun, AgentRunStep, InvalidToolCallAction, ModelTurn, ModelTurnOutcome, PendingToolCall, PromptError, TurnPolicy};
use rig_core::completion::{CompletionRequest, CompletionResponse, ToolDefinition};
use rig_core::error::ProviderError;
use rig_core::message::{AssistantContent, Message, ToolName, UserContent};
use rig_core::operation::Completion;
use rig_core::providers::openai::wire::{Auth, BodyRewrite, Dialect, Quirks};
use rig_core::DynModel;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::tool::{ToolErrorKind, ToolExecutionError, ToolOutput, ToolResult};
use rig_reqwest::reqwest;
use serde_json::Value;

pub(super) use super::task::{Task, Tool, Worked};
use super::reasoning;
use super::run::Line;
use super::service::{endpoint, Config, Failed};
use crate::error::{Error, Result};

/// The most planning rounds one question takes.
pub(super) const STEPS: usize = 12;
/// Ends the last of them. It has no tools, and the calls so far are plain text in it: some servers
/// let a model call a tool although the request forbids it, and others refuse calls without tools.
const LAST: &str = "This is the last request: you cannot call a tool any more. Answer the question now, in the language it was asked in, from what you have found above, and say what is still open.";
/// Ends an older message the model opened, which goes along shortened.
const SHORTENED: &str = "(Shortened: open it again to read all of it.)";
const UNREADABLE: &str = "The model server's answer could not be read.";

/// Lets the model work until it answers. `call` runs a tool by its name; its error goes back to
/// the model, which can correct itself.
pub(super) async fn work<F: std::future::Future<Output = Result<String>>>(
    line: &Line<'_>,
    task: Task<'_>,
    call: impl FnMut(String, Value) -> F,
) -> Result<String> {
    Ok(work_remembering(line, task, |_| None, call, None).await?.text)
}

/// Like `work`, and gives an answer back once when `check` objects to it. The first answer holds
/// when the model has no second one.
pub(super) async fn work_remembering<F: std::future::Future<Output = Result<String>>>(
    line: &Line<'_>,
    mut task: Task<'_>,
    check: impl Fn(&str) -> Option<String>,
    mut call: impl FnMut(String, Value) -> F,
    memory: Option<Memory<'_>>,
) -> Result<Worked> {
    let budget = compact::history_budget(line, &task);
    let tools = std::mem::take(&mut task.tools).into_iter().map(definition).collect::<Result<Vec<_>>>()?;
    let mut asking = Asking { line, task, tools, step: 0, budget, memory };
    let (text, said) = asking.until_answered(AgentRun::new(asking.task.question), &mut call).await?;
    let Some(objection) = check(&text).filter(|_| asking.step < STEPS) else {
        return Ok(Worked { text, cut: asking.step == STEPS });
    };
    let second = asking.until_answered(AgentRun::new(objection).with_history(said), &mut call).await;
    let cut = asking.step == STEPS;
    match second {
        Ok((text, _)) => Ok(Worked { text, cut }),
        Err(error) if error.0.starts_with(super::resume::INTERRUPTED) => Err(error),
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
    budget: usize,
    memory: Option<Memory<'t>>,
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
                                // A finished calculation is already the answer. Rewriting it can
                                // lose a qualification or change the sum.
                                let name = wanted.name().to_string();
                                let final_answer = matches!(name.as_str(), super::tools::RECURRING | super::tools::FINANCIAL);
                                let result = call(name, wanted.arguments()).await;
                                if final_answer {
                                    return Ok((result?, Vec::new()));
                                }
                                let done = match result {
                                    Ok(text) => ToolResult::success(ToolOutput::text(text)),
                                    Err(error) if error.0.starts_with(super::resume::INTERRUPTED) => return Err(error),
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
        let Asking { line, task, tools, step, budget, memory } = self;
        let history = shortened(history, has_results(&prompt));
        let parts = history.iter().chain([&prompt]).flat_map(|message| parts(message)).collect::<Vec<_>>();
        let compactable = task.kind == "ask" && !tools.is_empty() && !history.is_empty();
        *step += 1;
        let round = *step;
        let quiet = line.config.no_thinking || (line.only_to_plan && (round > 1 || tools.is_empty()));
        let config = Config { server: line.config.server.clone(), model: line.config.model.clone(), no_thinking: quiet, on: line.config.on };
        let mut retried = false;
        let mut retry = retry::Backoff::default();
        let response = loop {
            let short = if compactable { compact::with_memory(&parts, *budget, *memory) } else { None };
            let compacted = short.is_some();
            if compacted { line.status("Using a shorter history…") }
            let mut sent = short.unwrap_or_else(|| parts.join("\n\n"));
            let smaller = compact::RETRY.min(sent.len().saturating_sub(task.question.len()) / 3);
            // Flatten the view only. Rig keeps the real calls paired with their results.
            let request = if round == STEPS && !tools.is_empty() {
                sent = format!("{sent}\n\n{LAST}");
                CompletionRequest::new(sent.clone())
            } else if compacted {
                CompletionRequest::new(sent.clone()).tools(tools.clone())
            } else {
                CompletionRequest::new(prompt.clone()).messages(history.clone()).tools(tools.clone())
            }.preamble(task.instruction.to_string());
            if let Some(hidden) = task.review {
                line.review(task.instruction, &sent, hidden()).await?;
            }
            let live = task.live.map(|tell| move |thought: &str, text: &str| tell(round, thought, text));
            let send = attempt(Duration::from_secs(120), &config, line.key.as_deref(), request, live.as_ref(), &mut retry);
            match line.send(task.kind, task.subject, &sent, send).await {
                Err(_) if task.kind == "ask" && retry.wait(line).await? => continue,
                Err(error) if compactable && !retried && smaller >= 256 && context_error(&error) => {
                    *budget = smaller;
                    retried = true;
                }
                other => break other?,
            }
        };
        let names: BTreeSet<String> = tools.iter().map(|tool| tool.name.to_string()).collect();
        let policy = TurnPolicy::new(names, None, None).map_err(|error| unusable(&error))?;
        Ok(ModelTurn::new(response.head(), response.choice.clone(), response.usage, policy, response.raw.clone()))
    }
}

fn has_results(message: &Message) -> bool {
    matches!(message, Message::User { content } if content.iter().any(|part| matches!(part, UserContent::ToolResult(_))))
}

/// The history with each message opened before the latest round cut to its start.
fn shortened(history: Vec<Arc<Message>>, prompt_has_results: bool) -> Vec<Arc<Message>> {
    let latest = if prompt_has_results { None } else { history.iter().rposition(|message| has_results(message)) };
    history.into_iter().enumerate().map(|(at, message)| match (&*message, Some(at) == latest) {
        (Message::User { content }, false) if has_results(&message) => {
            let content = content.iter().map(|part| match part {
                UserContent::ToolResult(result) if result.name.as_str() == "open" => {
                    let text: String = result.content.iter().map(|part| part.to_text("(image)")).collect();
                    match compact::older_message(&text, SHORTENED) {
                        Some(text) => UserContent::ToolResult(rig_core::message::ToolResult { content: vec![rig_core::message::ToolResultContent::text(text)], ..result.clone() }),
                        None => part.clone(),
                    }
                }
                part => part.clone(),
            }).collect();
            Arc::new(Message::User { content })
        }
        _ => message,
    }).collect()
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
fn parts(message: &Message) -> Vec<String> {
    match message {
        Message::System { content } => vec![content.clone()],
        Message::User { content } => content.iter().flat_map(|part| match part {
            UserContent::ToolResult(result) => result.content.iter().map(|part| part.to_text("(image)")).collect(),
            part => part.as_text().map(|text| vec![text.to_string()]).unwrap_or_default(),
        }).collect(),
        Message::Assistant(message) => message.content.iter().filter_map(|part| match part {
            AssistantContent::ToolCall(call) => Some(format!("{} {}", call.function.name, Value::from(call.function.arguments.clone()))),
            part => part.as_text().map(str::to_string),
        }).collect(),
    }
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
    let mut retry = retry::Backoff::default();
    let response = attempt(Duration::from_secs(120), config, key, request, None::<&fn(&str, &str)>, &mut retry).await.map_err(|failed| failed.error)?;
    let text: String = response.choice.iter().filter_map(AssistantContent::as_text).collect();
    match text.trim() {
        "" => Err(Error(UNREADABLE.into())),
        text => Ok(text.to_string()),
    }
}

/// Only for the scan workflow after its dedicated preview. Images stay out of
/// request history and never enter a tool loop, a follow-up or a retry.
pub(super) async fn images(line: &Line<'_>, subject: &str, prompt: &str, pictures: &[String]) -> Result<String> {
    use rig_core::message::{DocumentSourceKind, Image, ImageMediaType};
    let mut content = vec![UserContent::text(prompt)];
    content.extend(pictures.iter().map(|png| UserContent::Image(Image {
        data: DocumentSourceKind::Base64(png.clone()),
        media_type: Some(ImageMediaType::PNG),
        ..Default::default()
    })));
    let request = CompletionRequest::new(Message::User { content });
    let send = async {
        let (model, request, _) = connected(Duration::from_secs(60), false, &line.config, line.key.as_deref(), request)?;
        model.call(request).await.map_err(failed)
    };
    let reply = line.send("ask", subject, prompt, send).await?;
    Ok(reply.choice.iter().filter_map(AssistantContent::as_text).collect())
}

/// A single transport attempt. Refusals of thinking options use their own
/// fallback. Other retries return to ask() for a fresh listing and preview.
async fn attempt(
    time: Duration, config: &Config, key: Option<&str>, request: CompletionRequest,
    live: Option<&impl Fn(&str, &str)>, retry: &mut retry::Backoff,
) -> std::result::Result<CompletionResponse, Failed> {
    loop {
        let (model, sent, way) = connected(time, live.is_some(), config, key, request.clone())?;
        let done = match live {
            Some(tell) => stream_once(model, sent, tell).await,
            None => model.call(sent).await,
        };
        match done {
            Err(error) if refused(config, way, &error) => continue,
            Err(error) => {
                if let Some(status) = error.provider_response_status() {
                    let after = error.provider_response_headers().and_then(|h| h.get("retry-after")).map(|v| v.to_str().unwrap_or(""));
                    retry.schedule(Some(status.as_u16()), after, error.provider_response_body().unwrap_or_default());
                } else if let ProviderError::Http(why) = &error {
                    if caused(&**why, reqwest::Error::is_connect) && retry::transient_connection(&**why) { retry.schedule(None, None, "") }
                }
                return Err(failed(error));
            }
            Ok(response) => return Ok(response),
        }
    }
}

async fn stream_once(model: DynModel<Completion>, request: CompletionRequest, live: &impl Fn(&str, &str)) -> std::result::Result<CompletionResponse, ProviderError> {
    use futures::StreamExt;
    use rig_core::streaming::{Item, StreamEvent};
    let mut stream = model.stream(request)?;
    let (mut thought, mut text, mut told) = (String::new(), String::new(), std::time::Instant::now());
    while let Some(item) = stream.next().await {
        match item? {
            Item::Event(StreamEvent::Text { text: more, .. }) => text += &more,
            Item::Event(StreamEvent::Reasoning { text: more, .. }) => thought += &more,
            _ => continue,
        }
        if told.elapsed() >= Duration::from_millis(100) {
            live(&thought, &text);
            told = std::time::Instant::now();
        }
    }
    live(&thought, &text);
    stream.finish().await
}

/// True when the server refused the request over how it asked about thinking, so it is to be
/// sent again the next way.
fn refused(config: &Config, way: usize, error: &ProviderError) -> bool {
    let status = error.provider_response_status().map_or(0, |status| status.as_u16());
    reasoning::refused(&config.server, &config.model, way, status, error.provider_response_body().unwrap_or_default())
}

/// Keep transport connections between rounds. Keys and model choices are
/// supplied separately on every request. Streams only time out on silence.
fn http_client(time: Duration, stream: bool) -> reqwest::Result<reqwest::Client> {
    static STREAM: OnceLock<reqwest::Client> = OnceLock::new();
    static REQUEST: OnceLock<reqwest::Client> = OnceLock::new();
    let pool = if stream { &STREAM } else { &REQUEST };
    let standard = time == Duration::from_secs(120);
    if let Some(client) = pool.get().filter(|_| standard) {
        return Ok(client.clone());
    }
    let builder = reqwest::Client::builder().user_agent("HankoMail").redirect(reqwest::redirect::Policy::none());
    let client = if stream { builder.read_timeout(time) } else { builder.timeout(time) }.build()?;
    if standard { let _ = pool.set(client.clone()); }
    Ok(client)
}

/// The model server, the request as it is to go there, and the way it asks about thinking.
fn connected(time: Duration, stream: bool, config: &Config, key: Option<&str>, request: CompletionRequest) -> std::result::Result<(DynModel<Completion>, CompletionRequest, usize), Failed> {
    let unsent = |error| Failed { error, left: false };
    endpoint(&config.server).map_err(unsent)?;
    let client = http_client(time, stream).map_err(|error| unsent(error.into()))?;
    let mut quirks = Quirks::openai();
    quirks.auth = Auth::OptionalBearer;
    // Sends the instruction as one text: not every server takes it in parts.
    quirks.rewrite = BodyRewrite::Perplexity;
    let (way, adds) = reasoning::way(&config.server, &config.model, config.no_thinking);
    let request = match adds {
        Some(adds) => request.additional_params(adds),
        None => request,
    };
    let server = OpenAIConfig::with_key(&Dialect::gateway("hankomail", "", "").with_quirks(quirks), key.unwrap_or_default())
        .with_base_url(config.server.trim())
        .connect(rig_reqwest::ReqwestClient::from(client));
    let model = match way == reasoning::RESPONSES {
        true => server.responses(config.model.as_str()).erase(),
        false => server.chat(config.model.as_str()).erase(),
    };
    Ok((model, request, way))
}

/// Why there is no answer, in the server's own words where it gave some: they say more than a
/// status number, such as which model it does not know.
fn failed(error: ProviderError) -> Failed {
    let Some(status) = error.provider_response_status().filter(|status| !status.is_success()) else {
        return match &error {
            ProviderError::Http(why) => {
                let left = !caused(&**why, |error| error.is_connect() || error.is_builder());
                let message = if caused(&**why, reqwest::Error::is_timeout) {
                    "The model server took too long to answer.".into()
                } else {
                    format!("Could not reach the model server: {why}")
                };
                Failed { left, error: Error(message) }
            }
            _ => Failed { left: true, error: Error(UNREADABLE.into()) },
        };
    };
    let body = error.provider_response_json().ok().flatten().unwrap_or_default();
    let error = compact::refusal(status.as_u16(), &status.to_string(), body);
    Failed { error, left: true }
}

/// True when the connection's own error, somewhere below this one, is of that kind.
fn caused(error: &(dyn std::error::Error + 'static), kind: impl Fn(&reqwest::Error) -> bool) -> bool {
    std::iter::successors(Some(error), |error| error.source()).filter_map(|error| error.downcast_ref()).any(kind)
}

#[cfg(test)]
mod tests {
    use super::super::fake_model::{line, model, Got, Says};
    use super::*;
    use serde_json::json;
    use crate::state::AppState;

    async fn complete(config: &Config, key: Option<&str>, request: CompletionRequest) -> std::result::Result<CompletionResponse, Failed> {
        complete_within(Duration::from_secs(120), config, key, request).await
    }

    async fn complete_within(time: Duration, config: &Config, key: Option<&str>, request: CompletionRequest) -> std::result::Result<CompletionResponse, Failed> {
        attempt(time, config, key, request, None::<&fn(&str, &str)>, &mut retry::Backoff::default()).await
    }

    async fn streamed(config: &Config, key: Option<&str>, request: CompletionRequest, live: impl Fn(&str, &str)) -> std::result::Result<CompletionResponse, Failed> {
        streamed_within(Duration::from_secs(120), config, key, request, live).await
    }

    async fn streamed_within(silence: Duration, config: &Config, key: Option<&str>, request: CompletionRequest, live: impl Fn(&str, &str)) -> std::result::Result<CompletionResponse, Failed> {
        attempt(silence, config, key, request, Some(&live), &mut retry::Backoff::default()).await
    }

    async fn work_checked<F: std::future::Future<Output = Result<String>>>(
        line: &Line<'_>,
        task: Task<'_>,
        check: impl Fn(&str) -> Option<String>,
        call: impl FnMut(String, Value) -> F,
    ) -> Result<Worked> {
        work_remembering(line, task, check, call, None).await
    }

    fn state() -> AppState {
        AppState::new(super::super::evaluation::empty())
    }

    async fn worked(state: &AppState, says: impl Fn(usize, &str) -> Says + Send + Sync + 'static) -> (Result<String>, Got, Vec<String>) {
        let (server, got) = model(says).await;
        let mut called = Vec::new();
        let tool = Tool { name: "look", about: "Looks.".into(), inputs: json!({ "type": "object", "properties": { "at": { "type": "string" } } }) };
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the question", tools: vec![tool], review: None, live: None };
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
    async fn an_answer_is_told_while_it_is_written_and_comes_whole_at_the_end() {
        let state = state();
        let (server, got) = model(|n, _| match n {
            0 => Says::Calls("look", json!({ "at": "mail" })),
            _ => Says::Text("It is in the mail.".into()),
        })
        .await;
        let told = std::sync::Mutex::new(Vec::new());
        let live = |round: usize, thought: &str, text: &str| told.lock().unwrap().push(format!("{round}|{thought}|{text}"));
        let tool = Tool { name: "look", about: "Looks.".into(), inputs: json!({ "type": "object", "properties": { "at": { "type": "string" } } }) };
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the question", tools: vec![tool], review: None, live: Some(&live) };
        let done = work(&line(&state, &server, "t"), task, |_, _| async { Ok("three rows".into()) }).await;
        assert_eq!(done.unwrap(), "It is in the mail.");
        assert!(got.bodies.lock().unwrap().iter().all(|body| body["stream"] == true));
        let told = told.into_inner().unwrap();
        assert_eq!(told.last().unwrap(), "2|Thinking it over.|It is in the mail.");
        assert!(told.iter().any(|told| told.starts_with("1|Thinking it over.|")), "{told:?}");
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
    async fn the_model_thinks_at_every_request_unless_the_user_chose_otherwise() {
        let (done, got, _) = worked(&state(), |n, _| if n < 2 { Says::Calls("look", json!({})) } else { Says::Text("Two.".into()) }).await;
        assert_eq!(done.unwrap(), "Two.");
        assert!(got.bodies.lock().unwrap().iter().all(|body| body.get("reasoning").is_none()));
    }

    #[tokio::test]
    async fn chosen_so_the_model_thinks_out_its_plan_and_not_on_each_request_after() {
        let state = state();
        let (server, got) = model(|n, _| if n < 2 { Says::Calls("look", json!({})) } else { Says::Text("Two.".into()) }).await;
        let tool = Tool { name: "look", about: "Looks.".into(), inputs: json!({ "type": "object", "properties": {} }) };
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the question", tools: vec![tool], review: None, live: None };
        let done = work(&line(&state, &server, "t").thinking_only_to_plan(), task, |_, _| async { Ok("three rows".into()) }).await;
        assert_eq!(done.unwrap(), "Two.");
        let bodies = got.bodies.lock().unwrap();
        assert!(bodies[0].get("reasoning").is_none(), "{}", bodies[0]);
        assert_eq!(bodies.len(), 3);
        for later in &bodies[1..] {
            assert_eq!(later["reasoning"], json!({ "enabled": false, "effort": "none" }));
        }
    }

    #[tokio::test]
    async fn a_message_opened_rounds_ago_goes_along_shortened_and_the_latest_whole() {
        let state = state();
        let (server, got) = model(|n, _| if n < 3 { Says::Calls("open", json!({ "id": n })) } else { Says::Text("Two.".into()) }).await;
        let tool = Tool { name: "open", about: "Opens.".into(), inputs: json!({ "type": "object", "properties": {} }) };
        let rows = Tool { name: "sql", about: "Rows.".into(), inputs: json!({ "type": "object", "properties": {} }) };
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the question", tools: vec![tool, rows], review: None, live: None };
        let done = work(&line(&state, &server, "t"), task, |_, inputs| async move { Ok(format!("message {inputs} {} the end", "word ".repeat(1000))) }).await;
        assert_eq!(done.unwrap(), "Two.");
        let bodies = got.bodies.lock().unwrap();
        let results: Vec<&str> = bodies[3]["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| m["content"].as_str().unwrap()).collect();
        assert_eq!(results.len(), 3);
        for old in &results[..2] {
            assert!(old.len() < 1600 && !old.ends_with("the end") && old.ends_with(SHORTENED), "{old}");
        }
        assert!(results[0].starts_with("message {\"id\":0}"), "{}", results[0]);
        assert!(results[2].ends_with("the end"));
    }

    #[tokio::test]
    async fn a_single_request_has_no_tools() {
        let state = state();
        let (server, got) = model(|_, _| Says::Text(" Two. ".into())).await;
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the text", tools: Vec::new(), review: None, live: None };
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
        let task = Task { kind: "ask", subject: "the subject", instruction: "the instruction", question: "the question", tools: vec![tool], review: None, live: None };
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
                "reasoning": { "enabled": false, "effort": "none" },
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

    /// A server that sends its answer as a stream, a few letters at a time with `pause` between,
    /// or the head and then nothing when `text` is empty.
    async fn slow_stream(text: &'static str, pause: Duration) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let _ = stream.read(&mut [0u8; 8192]).await;
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await;
            if text.is_empty() {
                std::future::pending::<()>().await;
            }
            let chunk = |delta: serde_json::Value, end: serde_json::Value| format!("data: {}\n\n", json!({ "object": "chat.completion.chunk", "id": "c", "model": "small", "choices": [{ "index": 0, "delta": delta, "finish_reason": end }] }));
            for part in text.as_bytes().chunks(3) {
                let _ = stream.write_all(chunk(json!({ "content": std::str::from_utf8(part).unwrap() }), serde_json::Value::Null).as_bytes()).await;
                tokio::time::sleep(pause).await;
            }
            let _ = stream.write_all((chunk(json!({}), json!("stop")) + "data: [DONE]\n\n").as_bytes()).await;
        });
        address
    }

    #[tokio::test]
    async fn a_streamed_answer_that_keeps_coming_is_not_cut_off_however_long_it_takes() {
        // 8 parts with 150 ms between them: about 1.2 s in all, where 400 ms of silence is too long.
        let server = slow_stream("It is in the mail.....", Duration::from_millis(150)).await;
        let done = streamed_within(Duration::from_millis(400), &at(&server), None, request(), |_, _| ()).await;
        assert_eq!(done.ok().unwrap().text(), "It is in the mail.....");
    }

    #[tokio::test]
    async fn a_stream_that_goes_silent_is_said_to_take_too_long() {
        let server = slow_stream("", Duration::ZERO).await;
        let failed = streamed_within(Duration::from_millis(300), &at(&server), None, request(), |_, _| ()).await.err().unwrap();
        assert_eq!(failed.error.0, "The model server took too long to answer.");
        assert!(failed.left);
    }

    const TOOLS_NEED_NO_EFFORT: &str = "Function tools with reasoning_effort are not supported for this model in /v1/chat/completions. To use function tools, use /v1/responses or set reasoning_effort to 'none'.";

    #[tokio::test]
    async fn a_server_that_asks_for_its_responses_endpoint_gets_it_and_after_that_at_once() {
        let state = state();
        let (done, got, called) = worked(&state, |n, _| match n {
            0 => Says::Refuses(TOOLS_NEED_NO_EFFORT),
            1 => Says::Calls("look", json!({ "at": "mail" })),
            _ => Says::Text("Three.".into()),
        })
        .await;
        assert_eq!(done.unwrap(), "Three.");
        assert_eq!(called, [r#"look {"at":"mail"}"#]);
        assert_eq!(*got.paths.lock().unwrap(), ["/v1/chat/completions", "/v1/responses", "/v1/responses"]);
        let bodies = got.bodies.lock().unwrap();
        for later in &bodies[1..] {
            assert_eq!(later["store"], false, "nothing is kept on the server");
            assert!(later.get("reasoning_effort").is_none() && later.get("reasoning").is_none(), "thinking as chosen: {later}");
        }
        assert_eq!(bodies[1]["tools"][0]["name"], "look");
        assert!(bodies[2]["input"].to_string().contains("three rows"), "{}", bodies[2]);
    }

    #[tokio::test]
    async fn a_server_without_the_responses_endpoint_it_named_is_asked_without_thinking() {
        let (server, got) = model(|n, _| match n {
            0 => Says::Refuses(TOOLS_NEED_NO_EFFORT),
            1 => Says::NotHere("Not found."),
            _ => Says::Text("hello".into()),
        })
        .await;
        assert_eq!(complete(&at(&server), None, request()).await.ok().unwrap().text(), "hello");
        assert_eq!(*got.paths.lock().unwrap(), ["/v1/chat/completions", "/v1/responses", "/v1/chat/completions"]);
        assert_eq!(got.bodies.lock().unwrap()[2]["reasoning_effort"], "none");
    }

    #[tokio::test]
    async fn a_server_that_knows_neither_way_to_leave_out_thinking_gets_neither() {
        let (server, got) = model(|n, _| match n {
            0 => Says::Refuses("Unrecognized request argument supplied: reasoning"),
            1 => Says::Refuses("Unsupported parameter: 'reasoning_effort' is not supported with this model."),
            _ => Says::Text("hello".into()),
        })
        .await;
        assert_eq!(complete(&at(&server), None, request()).await.ok().unwrap().text(), "hello");
        assert_eq!(complete(&at(&server), None, request()).await.ok().unwrap().text(), "hello");
        let bodies = got.bodies.lock().unwrap();
        assert_eq!(bodies.len(), 4);
        assert!(bodies[0].get("reasoning").is_some() && bodies[1]["reasoning_effort"] == "none", "{bodies:?}");
        for last in &bodies[2..] {
            assert!(last.get("reasoning").is_none() && last.get("reasoning_effort").is_none(), "{last}");
        }
    }

    #[tokio::test]
    async fn a_streamed_request_is_asked_again_too_and_without_thinking_when_so_chosen() {
        let (server, got) = model(|n, _| if n == 0 { Says::Refuses(TOOLS_NEED_NO_EFFORT) } else { Says::Text("hello there".into()) }).await;
        let told = std::sync::Mutex::new(String::new());
        let done = streamed(&at(&server), None, request(), |_, text| *told.lock().unwrap() = text.to_string()).await;
        assert_eq!(done.ok().unwrap().text(), "hello there");
        assert_eq!(*told.lock().unwrap(), "hello there");
        assert_eq!(got.paths.lock().unwrap()[1], "/v1/responses");
        assert_eq!(got.bodies.lock().unwrap()[1]["reasoning"], json!({ "effort": "none" }));
    }

    #[tokio::test]
    async fn a_refusal_for_another_reason_is_not_asked_again() {
        let (server, got) = model(|_, _| Says::Refuses("The model `small` does not exist.")).await;
        let failed = complete(&at(&server), None, request()).await.err().unwrap();
        assert!(failed.error.0.ends_with("It said: The model `small` does not exist."), "{}", failed.error.0);
        assert_eq!(got.bodies.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn responsiveness_successive_model_requests_reuse_the_connection() {
        use tokio::io::AsyncWriteExt;
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let config = at(&format!("http://{}/v1", listener.local_addr().unwrap()));
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let body = r#"{"choices":[{"message":{"content":"yes"},"finish_reason":"stop"}]}"#;
            let response = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            let mut opened = 1;
            for _ in 0..2 {
                if socket.peek(&mut [0]).await.unwrap() == 0 {
                    socket = listener.accept().await.unwrap().0;
                    opened += 1;
                }
                crate::ai::fake_model::read(&mut socket).await;
                socket.write_all(response.as_bytes()).await.unwrap();
            }
            opened
        });
        for _ in 0..2 {
            assert_eq!(complete(&config, None, request()).await.ok().unwrap().text(), "yes");
        }
        assert_eq!(server.await.unwrap(), 1);
    }

    async fn large_history(state: &AppState, refuses: Option<&'static str>) -> (Result<String>, Got, Vec<usize>) {
        let (server, got) = model(move |n, _| match n {
            0 => Says::Calls("lookup", json!({ "at": 1 })),
            1 => Says::Calls("lookup", json!({ "at": 2 })),
            2 if refuses.is_some() => Says::Refuses(refuses.unwrap()),
            3 if refuses == Some("context_length_exceeded") => Says::Refuses("context_length_exceeded"),
            _ => Says::Text("EUR 88 [32].".into()),
        }).await;
        let tool = Tool { name: "lookup", about: "Looks.".into(), inputs: json!({ "type": "object" }) };
        let task = Task { kind: "ask", subject: "subject", instruction: "instruction", question: "My question in full?",
            tools: vec![tool], review: None, live: Some(&|_, _, _| {}) };
        let mut calls = Vec::new();
        let done = work(&line(state, &server, "t"), task, |_, args| {
            let at = args["at"].as_u64().unwrap() as usize;
            calls.push(at);
            async move {
                Ok(if at == 1 { "The table collected_1 (message, amount) has 160 rows.".to_string() }
                    else { format!("From [32] [EMAIL_1] EUR 88\n{}\nOnly rows 1 to 25 of 160 fit.", "بررسی ".repeat(6000)) })
            }
        }).await;
        (done, got, calls)
    }

    #[tokio::test]
    async fn compact_history_preserves_evidence_and_recovers_without_repeating_tools() {
        let state = state();
        let (done, got, calls) = large_history(&state, Some("This model's maximum context length is 4096 tokens")).await;
        assert_eq!(calls, [1, 2]);
        assert_eq!(done.unwrap(), "EUR 88 [32].");
        let bodies = got.bodies.lock().unwrap();
        assert_eq!(bodies.len(), 4);
        for body in &bodies[2..] {
            let text = body["messages"].to_string();
            assert!(text.len() < 26000, "oversized history of {} bytes", text.len());
            for keep in ["My question in full?", "collected_1", "[32] [EMAIL_1] EUR 88", "of 160 fit.", "hortened"] {
                assert!(text.contains(keep), "missing {keep}");
            }
            assert_eq!(body["tools"][0]["function"]["name"], "lookup");
        }
        assert!(bodies[3].to_string().len() < bodies[2].to_string().len() / 2);
        assert_eq!(listed(&state).len(), 4);
    }

    #[tokio::test]
    async fn compact_history_retries_an_overflow_only_once_and_no_other_failure() {
        for (error, expected) in [("context_length_exceeded", 4), ("rate limit reached", 3)] {
            let (done, got, calls) = large_history(&state(), Some(error)).await;
            assert!(done.unwrap_err().0.contains(error));
            assert_eq!(got.texts().len(), expected);
            assert_eq!(calls, [1, 2]);
        }
    }

    #[tokio::test]
    async fn compact_history_never_cuts_a_tool_free_extraction_request() {
        let state = state();
        let (server, got) = model(|_, _| Says::Refuses("context_length_exceeded")).await;
        let question = "one document ".repeat(3000);
        let task = Task { kind: "ask", subject: "subject", instruction: "instruction", question: &question,
            tools: Vec::new(), review: None, live: None };
        assert!(ask_once(&line(&state, &server, "t"), task).await.is_err());
        assert_eq!(got.texts(), [question]);
    }

    #[tokio::test]
    async fn compact_history_does_not_swallow_interrupted_tools_even_during_repair() {
        let state = state();
        for repair in [false, true] {
            let (server, got) = model(move |n, _| match (n, repair) {
                (0, true) => Says::Text("Draft".into()),
                (0, false) | (1, true) => Says::Calls("collect", json!({})),
                _ => Says::Text("Unexpected".into()),
            }).await;
            let tool = Tool { name: "collect", about: "Collects.".into(), inputs: json!({ "type": "object" }) };
            let task = Task { kind: "ask", subject: "subject", instruction: "instruction", question: "Question?",
                tools: vec![tool], review: None, live: None };
            let interrupted = super::super::resume::INTERRUPTED;
            let result = work_checked(&line(&state, &server, "t"), task, |_| Some("Check again".into()),
                |_, _| async { Err(Error(format!("{interrupted}offline"))) }).await;
            assert_eq!(result.err().unwrap().0, format!("{interrupted}offline"));
            assert_eq!(got.texts().len(), if repair { 2 } else { 1 });
        }
    }

    async fn busy_server(status: &'static str) -> String {
        use tokio::io::AsyncWriteExt;
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        tokio::spawn(async move {
            for code in [status, "200 OK"] {
                let (mut socket, _) = listener.accept().await.unwrap();
                crate::ai::fake_model::read(&mut socket).await;
                let body = if code == "200 OK" {
                    r#"{"choices":[{"message":{"content":"yes"},"finish_reason":"stop"}]}"#
                } else {
                    r#"{"error":{"message":"Temporary overload"}}"#
                };
                let head = format!("HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                socket.write_all((head + body).as_bytes()).await.unwrap();
            }
        });
        address
    }

    #[tokio::test]
    async fn recovery_retries_the_failed_extraction_with_a_fresh_preview() {
        let state = state();
        let server = busy_server("429 Too Many Requests").await;
        let reviews = std::sync::Mutex::new(Vec::new());
        let tell = |event| if let crate::ai::answer::Told::Review(r) = event {
            reviews.lock().unwrap().push(r.text);
            state.ai_calls.allow(&r.token, Some(r.number));
        };
        let task = Task { kind: "ask", subject: "batch", instruction: "instruction", question: "Masked [EMAIL_1]",
            tools: Vec::new(), review: Some(&Vec::new), live: None };
        let result = ask_once(&line(&state, &server, "q").telling(&tell), task).await;
        assert_eq!(result.unwrap(), "yes");
        assert_eq!(*reviews.lock().unwrap(), ["Masked [EMAIL_1]", "Masked [EMAIL_1]"]);
        assert_eq!(listed(&state).len(), 2);
    }

    #[tokio::test]
    async fn recovery_accounts_for_small_windows_and_tool_definitions_before_sending() {
        let state = state();
        let (server, got) = model(|n, _| if n == 0 { Says::Calls("look", json!({})) } else { Says::Text("done".into()) }).await;
        let mut line = line(&state, &server, "q");
        line.config.model = "local-4k".into();
        let tool = Tool { name: "look", about: "spec".repeat(300), inputs: json!({"type":"object"}) };
        let task = Task { kind: "ask", subject: "subject", instruction: &"rules ".repeat(100), question: "Original question",
            tools: vec![tool], review: None, live: None };
        work(&line, task, |_, _| async { Ok("text".repeat(2200)) }).await.unwrap();
        let bodies = got.bodies.lock().unwrap();
        assert_eq!(bodies.len(), 2);
        let sent = bodies[1].to_string();
        assert!(sent.contains("Original question") && sent.contains("Shortened history"));
        assert!(sent.len() < 6144, "expected room for the reply, sent {} bytes", sent.len());
    }

    #[tokio::test]
    async fn recovery_leaves_long_retry_after_for_manual_resume() {
        let state = state();
        let server = busy_server("503 Service Unavailable\r\nRetry-After: 120").await;
        let task = Task { kind: "ask", subject: "batch", instruction: "instruction", question: "Masked [EMAIL_1]",
            tools: Vec::new(), review: None, live: None };
        let result = ask_once(&line(&state, &server, "q"), task).await;
        assert!(result.unwrap_err().0.contains("503"));
        assert_eq!(listed(&state).len(), 1);
    }
}
