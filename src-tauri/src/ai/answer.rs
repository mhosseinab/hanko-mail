//! What the assistant's commands return: what a search found, an answer with its quotes checked,
//! and what reading every matching message would send.

use serde::Serialize;

use super::memory::Remembered;
use super::prompts::SearchPlan;
use crate::guard::Mask;
use crate::model::MessageSummary;

/// What a question's search found on this computer. Nothing was sent for it.
#[derive(Debug, Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiFound")
)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// The plan as it was used: a filter that let nothing through may have been dropped.
    pub plan: SearchPlan,
    /// How many messages match, each counted once: also those held back and those with no text here. Not limited to the ones listed.
    pub total: i64,
    /// At most 50: newest first to list, count or find the latest, best match first otherwise.
    pub messages: Vec<MessageSummary>,
    /// Of the messages looked at for an answer, how many the rules keep back.
    pub held_back: i64,
    /// Messages inside the filters whose text is not on this computer, so words cannot find them.
    pub without_text: i64,
    /// Messages inside the filters with an attached file whose text is not here: not read yet, or it cannot be read.
    pub files_unread: i64,
    /// The filters that were dropped because nothing matched, in this order.
    #[cfg_attr(test, ts(type = "(\"from\" | \"to\" | \"dates\")[]"))]
    pub loosened: Vec<&'static str>,
    /// How many of `total` were found by meaning only. Meaning is used to answer and to list, so 0 for the rest.
    pub by_meaning: i64,
    /// Why meaning was not used although it is on; the words answered. A sentence without a full stop.
    pub meaning_failed: Option<String>,
}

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

/// A quote the model gave for something it said.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiCheck")
)]
pub struct Check {
    /// The number of the message it cites; 1 is the first of the sources.
    pub source: usize,
    pub quote: String,
    /// True when the quote stands in the text of that message as it was sent.
    pub confirmed: bool,
}

/// One line of a table drawn from mail.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiRow")
)]
pub struct Row {
    /// The number of the message it comes from; 0 when the model named none that was sent.
    pub source: usize,
    pub what: String,
    /// A plain decimal number, such as "1234.50". None when it could not be read.
    pub amount: Option<String>,
    /// A three-letter code, such as "CHF".
    pub currency: Option<String>,
    /// A day as YYYY-MM-DD.
    pub due: Option<String>,
    pub quote: String,
    /// True when the quote stands in that message as it was sent and holds the amount.
    pub confirmed: bool,
}

/// The sum of the confirmed rows in one currency.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiTotal")
)]
pub struct Total {
    /// Empty for amounts whose currency is not known.
    pub currency: String,
    pub amount: String,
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
    /// The subject of a new mail.
    pub subject: Option<String>,
    /// The entry in the list of requests.
    pub request_id: i64,
    /// Why nothing was sent.
    pub held: Option<String>,
    /// The messages an answer is drawn from; "[1]" in the text is the first of them.
    pub sources: Vec<Cited>,
    /// What was added to the memory with this answer, so the user sees it and can take it back.
    pub remembered: Vec<Remembered>,
    /// What was dropped from the memory with this answer, because the user's note showed it to be no longer true.
    pub forgotten: Vec<Remembered>,
    /// How long the model took to answer, in milliseconds. None when nothing was sent now.
    pub took_ms: Option<i64>,
    /// The quotes given for the answer, each looked up in the message it cites.
    pub checks: Vec<Check>,
    /// The table of an "extract" question, by due date; rows without one come last.
    pub rows: Vec<Row>,
    /// The sums of the confirmed rows, one for each currency.
    pub totals: Vec<Total>,
    /// How many messages the answer rests on.
    pub read: i64,
    /// How many matching messages may be read: without those held back and those with no text here.
    pub matching: i64,
    /// How many requests were sent for it.
    pub requests: i64,
    /// Why the answer is not whole: "Stopped." or the error. None when it is.
    pub incomplete: Option<String>,
}

/// What each placeholder in a text stands for. It never leaves this computer.
#[derive(Debug, Serialize)]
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

/// What reading every matching message would send, for the user to agree to first.
#[derive(Debug, Serialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "AiReadAll")
)]
#[serde(rename_all = "camelCase")]
pub struct ReadAll {
    pub host: String,
    /// The fixed instructions that go with the requests.
    pub instruction: String,
    /// The messages that would be read, in the order they are numbered.
    pub ids: Vec<i64>,
    /// How many requests it takes. Very many facts may need a few more, to shorten them.
    pub requests: i64,
    /// Matching messages the rules keep back.
    pub held_back: i64,
    /// Matching messages that have no text on this computer to send.
    pub without_text: i64,
    /// The text of every request that holds mail, in order.
    pub text: String,
    pub hidden: Vec<Hidden>,
}
