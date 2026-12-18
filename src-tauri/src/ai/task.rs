//! The inputs and output of a task, independent of the model provider.
use serde_json::Value;
use super::answer::Hidden;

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
    /// Given when the answer is to be shown while it is written: told, with the number of the
    /// request, its thought and its text so far.
    pub(super) live: Option<Live<'t>>,
}

pub(super) type Live<'t> = &'t (dyn Fn(usize, &str, &str) + Sync);

/// Tells what the placeholders of a question stand for so far.
pub(super) type Hiding<'t> = &'t (dyn Fn() -> Vec<Hidden> + Sync);

/// What a model answered.
#[derive(Debug, PartialEq)]
pub(super) struct Worked {
    pub(super) text: String,
    /// It had to answer, because it had no request left to look further.
    pub(super) cut: bool,
}
