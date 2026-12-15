//! Reads the lists a model answers with: whether one is whole, and which message a line names.

use serde_json::Value;

use super::text::objects;

/// Whether an answer holds the start of this list but not the whole of it.
pub(super) fn broke_off(answer: &str, list: &str) -> bool {
    answer.contains(&format!("\"{list}\"")) && !objects(answer).iter().any(|object| object.get(list).is_some_and(Value::is_array))
}

/// The number of a message as a model writes it: 1, "1" or "[1]". 0 when there is none.
pub(super) fn source_of(value: Option<&Value>) -> usize {
    match value {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as usize,
        Some(Value::String(text)) => text.trim_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0),
        _ => 0,
    }
}
