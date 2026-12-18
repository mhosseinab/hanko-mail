//! What the assistant's commands return and its events tell: an answer, the steps on the way to it,
//! and a request the user is to look at first.

use serde::Serialize;

use super::memory::Remembered;
use crate::guard::Mask;
use crate::model::MessageSummary;

/// A message an answer is drawn from, and the page of a file attached to it when that was sent too.
#[derive(Debug, Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiSource")
)]
pub struct Cited {
    #[serde(flatten)]
    pub message: MessageSummary,
    pub file: Option<String>,
    pub page: Option<u32>,
}

impl std::ops::Deref for Cited {
    type Target = MessageSummary;

    fn deref(&self) -> &MessageSummary {
        &self.message
    }
}

/// One thing the model does for a question, told when it begins, while it goes on and when it ends.
#[derive(Debug, Default, Clone, PartialEq, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "AiStep"))]
pub struct Step {
    /// The token of the question.
    pub token: String,
    /// 1 is the first step of the question.
    pub n: i64,
    #[cfg_attr(test, ts(type = "\"sql\" | \"open\" | \"remote_search\" | \"collect\" | \"skill\""))]
    pub tool: String,
    /// The words it looks for, or the subject of what it opened. Empty when there are none.
    pub about: String,
    /// Of `total` messages, how many were read so far. Only for "collect".
    pub read: i64,
    pub total: i64,
    /// What it found, in a few words, once it is done: how many rows a search gave. None for others.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub found: Option<String>,
    pub done: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub saved: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub phase: Option<String>,
}

/// Only for the active preview, never included in the chat or request history.
#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Scan {
    #[cfg_attr(test, ts(type = "\"probe\" | \"send\" | \"confirm\""))]
    pub stage: String,
    pub model: String,
    pub pictures: Vec<String>,
}

/// A request that waits until the user has looked at it.
#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "AiReview"))]
pub struct Review {
    /// The token of the question.
    pub token: String,
    /// 1 is the first request of the question.
    pub number: i64,
    pub host: String,
    pub instruction: String,
    pub text: String,
    pub hidden: Vec<Hidden>,
    // Separate permission for one image check, document or proposed transaction.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional, inline))]
    pub scan: Option<Scan>,
}

/// What the model has thought and written so far in one request, as the user may read it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "AiLive"))]
pub struct Live {
    /// The token of the question.
    pub token: String,
    /// 1 is the first request of the question.
    pub round: i64,
    pub thought: String,
    pub text: String,
}

/// What the interface is told while a question is answered.
pub(super) enum Told {
    Step(Step),
    Review(Review),
    Live(Live),
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiAnswer")
)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub text: String,
    /// The same with its paragraphs, lists and tables, when the model gave it some: no attributes, links or pictures.
    pub html: Option<String>,
    /// The subject of a new mail.
    pub subject: Option<String>,
    /// The entry in the list of requests.
    pub request_id: i64,
    /// Why nothing was sent.
    pub held: Option<String>,
    /// Only a warning held it back: it can go when the user allows it for this message.
    pub can_allow: bool,
    /// The messages an answer is drawn from; "[1]" in the text is the first of them.
    pub sources: Vec<Cited>,
    /// What was added to the memory with this answer, so the user sees it and can take it back.
    pub remembered: Vec<Remembered>,
    /// What was dropped from the memory with this answer, because the user's note showed it to be no longer true.
    pub forgotten: Vec<Remembered>,
    /// How long the model took to answer, in milliseconds. None when nothing was sent now.
    pub took_ms: Option<i64>,
    /// How many requests were sent for it.
    pub requests: i64,
    /// How many messages a question came across that may not be sent, so the answer is without them.
    pub left_out: i64,
    /// Why the answer is not whole: "Stopped." or the error. None when it is.
    pub incomplete: Option<String>,
    /// The model had no request left to look further: the question can go on.
    pub cut: bool,
    /// The figures of an answer that stand in nothing the model read.
    pub unproven: Vec<String>,
}

/// What each placeholder in a text stands for. It never leaves this computer.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiHidden")
)]
pub struct Hidden {
    pub placeholder: String,
    pub value: String,
}

impl Hidden {
    pub(super) fn list(mask: &Mask) -> Vec<Hidden> {
        mask.hidden()
            .iter()
            .map(|(placeholder, value)| Hidden {
                placeholder: placeholder.clone(),
                value: value.clone(),
            })
            .collect()
    }
}
