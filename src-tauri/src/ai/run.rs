//! Sending a request to the model: it is listed with its exact text as it leaves, can be stopped
//! while it runs, and its answer is taken apart and checked before anything is shown.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::Connection;

use super::agent::{ask_once, Task};
use super::answer::{Answer, Hidden, Review, Told};
use super::lookup::looked_up;
use super::memory::remember;
use super::prompts::{prepare, Prepared, Request};
use super::service::{Config, Failed};
use super::skeleton;
use super::stop::Stop;
use super::text::{read_rewrite, read_written};
use crate::db::{self, Db, Turns};
use crate::error::{Error, Result};
use crate::guard;
use crate::model::AiRequest;
use crate::state::AppState;

/// The way to the user's model server for one call of the interface, which may take several requests.
pub(super) struct Line<'a> {
    pub(super) state: &'a AppState,
    pub(super) stop: Stop<'a>,
    pub(super) config: Config,
    pub(super) key: Option<String>,
    sent: Mutex<Tally>,
    pub(super) persist: bool,
    progress: Mutex<Option<super::Step>>,
    /// How many requests the user was to look at.
    reviews: AtomicI64,
    tell: Option<&'a (dyn Fn(Told) + Sync)>,
    /// The model thinks only at the first request of a question.
    pub(super) only_to_plan: bool,
}

/// What a call has sent so far.
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Tally {
    pub(super) requests: i64,
    /// The latest entry in the list of requests.
    pub(super) request_id: i64,
    pub(super) took_ms: i64,
    pub(super) reported_window: Option<usize>,
}

impl<'a> Line<'a> {
    pub(super) fn new(state: &'a AppState, stop: Stop<'a>, config: Config, key: Option<String>) -> Self {
        Line { state, stop, config, key, sent: Mutex::default(), persist: false, progress: Mutex::default(), reviews: AtomicI64::new(0), tell: None, only_to_plan: false }
    }

    /// The same line, whose steps and requests are told to `tell`.
    pub(super) fn telling(self, tell: &'a (dyn Fn(Told) + Sync)) -> Line<'a> {
        Line { tell: Some(tell), ..self }
    }

    /// The same line, on which the model thinks only at the first request of a question.
    pub(super) fn thinking_only_to_plan(self) -> Line<'a> {
        Line { only_to_plan: true, ..self }
    }

    pub(super) fn persisting(self, persist: bool) -> Self {
        Self { persist, ..self }
    }

    pub(super) fn status(&self, text: &str) {
        let latest = self.progress.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let (Some(tell), Some(step)) = (self.tell, latest) {
            tell(Told::Step(super::Step { status: Some(text.into()), ..step }));
        }
    }

    pub(super) fn tell(&self, told: Told) {
        if let Told::Step(step) = &told {
            *self.progress.lock().unwrap_or_else(PoisonError::into_inner) = Some(step.clone());
        }
        if let Some(tell) = self.tell { tell(told) }
    }

    /// Shows a request to the user, and waits until they let it go.
    pub(super) async fn review(&self, instruction: &str, text: &str, hidden: Vec<Hidden>) -> Result<()> {
        let number = self.reviews.fetch_add(1, Ordering::Relaxed) + 1;
        if self.stop.may(number) {
            return Ok(());
        }
        self.tell(Told::Review(Review {
            scan: None,
            token: self.stop.token.clone(),
            number,
            host: self.config.host(),
            instruction: instruction.into(),
            text: text.into(),
            hidden,
        }));
        self.stop.allowed(number).await
    }

    pub(super) async fn scan_review(&self, stage: &str, text: &str, pictures: &[String]) -> Result<bool> {
        if self.tell.is_none() { return Ok(false) }
        let number = self.reviews.fetch_add(1, Ordering::Relaxed) + 1;
        self.stop.scan(number, || self.tell(Told::Review(Review {
            token: self.stop.token.clone(), number, host: self.config.host(),
            instruction: String::new(), text: text.into(), hidden: Vec::new(),
            scan: Some(super::answer::Scan {
                stage: stage.into(), model: self.config.listed_model(), pictures: pictures.to_vec(),
            }),
        }))).await
    }

    pub(super) async fn open(state: &'a AppState, stop: Stop<'a>) -> Result<Line<'a>> {
        let config = state.read(Config::load).await?;
        if !config.complete() {
            return Err(Error(
                "Switch the AI features on and choose a model in Settings, AI first.".into(),
            ));
        }
        let only_to_plan = state.read(super::service::thinks_only_to_plan).await?;
        let key = stop.or(config.key()).await?;
        let line = Line::new(state, stop, config, key);
        Ok(if only_to_plan { line.thinking_only_to_plan() } else { line })
    }

    fn sent(&self) -> MutexGuard<'_, Tally> {
        self.sent.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn restore(&self, previous: Tally) {
        *self.sent() = previous;
    }

    pub(super) fn tally(&self) -> Tally {
        *self.sent()
    }

    /// Runs a long read for what a model asks to see; it ends early for the caller when stopped. It
    /// has a connection of its own: a query of a model may take seconds, and the mail list must not wait for it.
    pub(super) async fn look_for_model<T: Send + 'static>(&self, read: impl FnOnce(Turns) -> Result<T> + Send + 'static) -> Result<T> {
        look(&self.stop, &self.state.asking, read).await
    }

    /// Runs one request, which sends `text`. It is listed before it leaves, so that a text that left
    /// stays in the list when no answer arrives; the time it took is added when one does.
    pub(super) async fn send<T>(
        &self,
        kind: &str,
        subject: &str,
        text: &str,
        request: impl std::future::Future<Output = std::result::Result<T, Failed>>,
    ) -> Result<T> {
        self.stop.or(async { Ok(()) }).await?; // one that was stopped is not listed
        let before = self.tally();
        let request_id = self.list(kind, subject, text).await?;
        *self.sent() = Tally { requests: before.requests + 1, request_id, ..before };
        let started = std::time::Instant::now();
        // It may be stopped while it waits to be listed: then nothing leaves.
        let mut began = false;
        let talking = async {
            began = true;
            Ok(request.await)
        };
        let failed = match self.stop.or(talking).await {
            Ok(Ok(answer)) => {
                let took_ms = started.elapsed().as_millis() as i64;
                self.state.write(move |conn| db::ai_request_answered(conn, request_id, took_ms)).await?;
                self.sent().took_ms += took_ms;
                return Ok(answer);
            }
            Ok(Err(failed)) => failed,
            Err(error) => Failed { error, left: began },
        };
        if !failed.left {
            self.state.write(move |conn| db::unlist_ai_request(conn, request_id)).await?;
            *self.sent() = before;
        }
        if let Some(window) = super::agent::reported_window(&failed.error) {
            let mut tally = self.sent();
            tally.reported_window = Some(tally.reported_window.unwrap_or(window).min(window));
        }
        Err(failed.error)
    }

    async fn list(&self, kind: &str, subject: &str, user: &str) -> Result<i64> {
        let listed = AiRequest {
            kind: kind.into(),
            subject: subject.into(),
            host: self.config.host(),
            result: "sent".into(),
            model: self.config.listed_model(),
            ..Default::default()
        };
        let user = user.to_string();
        self.state.write(move |conn| db::log_ai_request(conn, crate::now(), &listed, &user)).await
    }
}

async fn look<T: Send + 'static>(stop: &Stop<'_>, db: &Db, read: impl FnOnce(Turns) -> Result<T> + Send + 'static) -> Result<T> {
    let db = db.clone();
    stop.or(async { tokio::task::spawn_blocking(move || read(Turns::Shared(&db))).await? }).await
}

/// Send a request of the interface and list it. One the rules hold back is listed too, and
/// nothing is sent. `edited` is the text as the user changed it in the preview. `tell` is told what
/// the model does for a reply that looks facts up.
pub(super) async fn run(
    state: &AppState,
    request: &Request,
    edited: Option<&str>,
    token: Option<String>,
    tell: &(dyn Fn(Told) + Sync),
) -> Result<Answer> {
    let stop = state.ai_calls.start(token);
    let (request, edited) = (request.clone(), edited.map(String::from));
    let prepared = match state.write(move |conn| ready(conn, &request, edited.as_deref())).await? {
        Ok(prepared) => prepared,
        Err(held) => return Ok(held),
    };
    answer(&Line::open(state, stop).await?.telling(tell), prepared).await
}

/// The request as it goes, or the answer that says why it is held back.
pub(super) fn ready(
    conn: &Connection,
    request: &Request,
    edited: Option<&str>,
) -> Result<std::result::Result<Prepared, Answer>> {
    settled(conn, prepare(conn, request)?, edited)
}

/// A prepared request with the user's text in it. One that is held back is listed.
pub(super) fn settled(
    conn: &Connection,
    mut prepared: Prepared,
    edited: Option<&str>,
) -> Result<std::result::Result<Prepared, Answer>> {
    if let Some(reason) = prepared.held {
        let listed = AiRequest {
            kind: prepared.kind.into(),
            subject: prepared.subject,
            result: "held".into(),
            reason: reason.clone(),
            ..Default::default()
        };
        let request_id = db::log_ai_request(conn, crate::now(), &listed, "")?;
        let can_allow = reason == guard::WARNED;
        return Ok(Err(Answer { request_id, held: Some(reason), can_allow, ..Default::default() }));
    }
    if let Some(edited) = edited {
        if edited.trim().is_empty() {
            return Err(Error("There is no text left to send.".into()));
        }
        prepared.replace_text(edited);
    }
    Ok(Ok(prepared))
}

/// Send one prepared request and read what comes back.
pub(super) async fn answer(line: &Line<'_>, mut prepared: Prepared) -> Result<Answer> {
    let (said, left_out) = if prepared.looks_up {
        looked_up(line, &mut prepared).await?
    } else {
        let Prepared { kind, subject, system, user, .. } = &prepared;
        // No review here: the user has seen this one in the preview, if they look at requests.
        (ask_once(line, Task { kind, subject, instruction: system, question: user, tools: Vec::new(), review: None, live: None }).await?, 0)
    };
    let tally = line.tally();
    let read = line.state.write(move |conn| kept_text(conn, &said, &prepared, tally.request_id)).await?;
    Ok(Answer {
        request_id: tally.request_id,
        took_ms: Some(tally.took_ms),
        requests: tally.requests,
        left_out,
        ..read
    })
}

/// The text of an answer; a summary is kept for the next time.
fn kept_text(conn: &Connection, said: &str, prepared: &Prepared, request_id: i64) -> Result<Answer> {
    let read = written_text(conn, said, prepared)?;
    if let Some(message) = prepared.summary_of {
        db::save_ai_summary(conn, message, &read.text, request_id)?;
    }
    Ok(read)
}

/// A summary, a mail or a rewritten text. A written mail is taken apart before the details are
/// put back, so a name with a quote in it cannot break the JSON.
fn written_text(conn: &Connection, said: &str, prepared: &Prepared) -> Result<Answer> {
    let mask = &prepared.mask;
    let Some(written) = &prepared.written else {
        let text = if prepared.kind == "rewrite" { read_rewrite(said) } else { said.to_string() };
        // A translation of the start of a long message says it is not the whole message.
        let incomplete = prepared.partly.then(|| "Only the first part of this message was translated.".to_string());
        // The details are put back before the HTML is rebuilt, so the cleaning covers them too.
        let text = mask.show(&text);
        if let Some(html) = prepared.tags.as_ref().and_then(|tags| skeleton::rebuild(&text, tags)) {
            return Ok(Answer { text: super::html::plain(&html), html: Some(html), incomplete, ..Default::default() });
        }
        return Ok(Answer { text, incomplete, ..Default::default() });
    };
    let (subject, text, notes, forget) = read_written(said);
    let shown = |notes: Vec<(String, String)>| {
        notes.into_iter().map(|(about, note)| (about, mask.show(&note))).collect()
    };
    let (remembered, forgotten) = remember(conn, written, shown(notes), shown(forget))?;
    Ok(Answer {
        text: mask.show(&text),
        subject: subject.map(|subject| mask.show(&subject)),
        remembered,
        forgotten,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::super::evaluation::mailbox;
    use super::super::fake_model::{line, model, Says};
    use super::*;

    fn state() -> AppState {
        AppState::new(mailbox())
    }

    async fn run(state: &AppState, request: &Request, edited: Option<&str>, token: Option<String>) -> Result<Answer> {
        super::run(state, request, edited, token, &|_| ()).await
    }

    fn listed_in(state: &AppState) -> Vec<(AiRequest, String)> {
        let conn = state.conn();
        let list = db::ai_requests(&conn, 50).unwrap();
        list.iter().map(|r| db::ai_request_text(&conn, r.id).unwrap().unwrap()).collect()
    }

    /// A request about the message that names a price.
    fn price(state: &AppState) -> Prepared {
        let request = Request::Summary { message_id: 3, warned: false, allowed: false };
        ready(&state.conn(), &request, None).unwrap().unwrap()
    }

    #[tokio::test]
    async fn a_request_stopped_while_the_database_is_busy_neither_leaves_nor_is_listed() {
        let state = state();
        let (server, got) = model(|_, _| Says::Text("Never asked.".into())).await;
        let prepared = price(&state);
        let line = line(&state, &server, "t");
        let held = state.conn();
        let stopping = async {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            state.ai_calls.stop("t");
            drop(held);
        };
        let (said, ()) = tokio::join!(answer(&line, prepared), stopping);
        assert_eq!(said.unwrap_err().0, "Stopped.");
        assert_eq!((listed_in(&state).len(), got.texts().len(), line.tally()), (0, 0, Tally::default()));
    }

    #[tokio::test]
    async fn what_is_held_back_is_listed_and_not_sent() {
        let state = state();
        let request = Request::Summary { message_id: 9, warned: false, allowed: false };
        let answer = run(&state, &request, None, None).await.unwrap();
        let list = listed_in(&state);
        assert_eq!((list.len(), list[0].0.result.as_str(), list[0].1.as_str()), (1, "held", ""));
        assert_eq!((answer.held.as_deref(), answer.request_id), (Some(list[0].0.reason.as_str()), list[0].0.id));
        // Nothing is listed as sent when the features are off.
        let summary = Request::Summary { message_id: 3, warned: false, allowed: false };
        let error = run(&state, &summary, None, None).await.unwrap_err();
        assert!(error.0.starts_with("Switch the AI features on"));
        assert_eq!(listed_in(&state).len(), 1);
    }

    #[tokio::test]
    async fn only_a_request_held_by_a_warning_can_be_let_go_by_the_user() {
        let state = state();
        for (message_id, warned, can_allow) in [(3, true, true), (9, false, false), (9, true, false), (14, true, false)] {
            let request = Request::Summary { message_id, warned, allowed: false };
            let answer = run(&state, &request, None, None).await.unwrap();
            assert!(answer.held.is_some(), "{message_id}");
            assert_eq!(answer.can_allow, can_allow, "{message_id}: {:?}", answer.held);
        }
        // Let go, the warning no longer holds it; a sign-in code still does.
        let allowed = |message_id| Request::Summary { message_id, warned: true, allowed: true };
        assert!(ready(&state.conn(), &allowed(3), None).unwrap().is_ok());
        assert!(!ready(&state.conn(), &allowed(9), None).unwrap().err().unwrap().can_allow);
    }

    #[tokio::test]
    async fn a_stopped_request_ends_its_connection_and_stays_listed_without_an_answer() {
        let state = state();
        let (server, got) = model(|_, _| Says::Nothing).await;
        let line = line(&state, &server, "t");
        let stopping = async {
            got.until(|got| got.texts().len() == 1).await;
            state.ai_calls.stop("t");
        };
        let (ended, ()) = tokio::join!(answer(&line, price(&state)), stopping);
        assert_eq!(ended.unwrap_err().0, "Stopped.");
        got.until(|got| *got.closed.lock().unwrap() == 1).await;
        let list = listed_in(&state);
        assert_eq!((list.len(), list[0].0.result.as_str(), list[0].0.took_ms), (1, "sent", None));
        assert_eq!(list[0].1, got.texts()[0]);
        // Stopped before it starts: nothing leaves, and nothing is listed.
        assert_eq!(answer(&line, price(&state)).await.unwrap_err().0, "Stopped.");
        assert_eq!((listed_in(&state).len(), got.texts().len()), (1, 1));
    }

    #[tokio::test]
    async fn a_request_that_failed_is_listed_only_when_its_text_left() {
        let state = state();
        let (server, _) = model(|_, _| Says::Fails("Out of memory")).await;
        let failed = line(&state, &server, "t");
        let error = answer(&failed, price(&state)).await.unwrap_err();
        assert!(error.0.contains("Out of memory"), "{}", error.0);
        assert_eq!(listed_in(&state)[0].0.took_ms, None);
        assert_eq!(failed.tally().requests, 1);
        // Nobody listens there, and an address that may not be used.
        let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
        for server in [format!("http://{closed}/v1"), "http://model.example/v1".into()] {
            let unsent = line(&state, &server, "t");
            assert!(answer(&unsent, price(&state)).await.is_err());
            assert_eq!(unsent.tally(), Tally::default());
        }
        assert_eq!(listed_in(&state).len(), 1);
    }
}
