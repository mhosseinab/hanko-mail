//! How a request asks the model to answer without thinking first. Servers take it in different
//! ways, and some refuse a field they do not know, or a tool without it; the way a server and
//! model take is learnt from their refusals, and kept until the app closes.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use serde_json::{json, Value};

/// The ways, in the order they are tried:
/// 0. the `reasoning` object, only when thinking is to be left out: `enabled` in the way
///    OpenRouter takes it, `effort` in the way other servers do;
/// 1. `reasoning_effort: "none"`, whatever was chosen: OpenAI's reasoning models take tools on
///    chat completions only without thinking;
/// 2. nothing, for a server that refuses both.
const WAYS: usize = 3;

static LEARNT: LazyLock<Mutex<HashMap<(String, String), usize>>> = LazyLock::new(Mutex::default);

/// The way to use for this server and model, and what it adds to a request.
pub(super) fn way(server: &str, model: &str, no_thinking: bool) -> (usize, Option<Value>) {
    let way = LEARNT.lock().unwrap().get(&(server.to_string(), model.to_string())).copied().unwrap_or(0);
    let adds = match way {
        0 => no_thinking.then(|| json!({ "reasoning": { "enabled": false, "effort": "none" } })),
        1 => Some(json!({ "reasoning_effort": "none" })),
        _ => None,
    };
    (way, adds)
}

/// True when the server refused a request sent the way `tried` because of how it asked about
/// thinking, and there is a next way: requests to it go that way from now on.
pub(super) fn refused(server: &str, model: &str, tried: usize, status: u16, said: &str) -> bool {
    let about_thinking = matches!(status, 400 | 422) && said.to_lowercase().contains("reasoning");
    if !about_thinking || tried + 1 >= WAYS {
        return false;
    }
    let mut learnt = LEARNT.lock().unwrap();
    let way = learnt.entry((server.to_string(), model.to_string())).or_insert(0);
    *way = (*way).max(tried + 1);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_about_thinking_moves_on_one_way_until_none_is_left() {
        let server = "https://ways.example.com/v1";
        assert_eq!(way(server, "m", false), (0, None));
        assert_eq!(way(server, "m", true).1.unwrap()["reasoning"]["effort"], "none");
        assert!(refused(server, "m", 0, 400, "Unknown field: Reasoning"));
        assert_eq!(way(server, "m", false), (1, Some(json!({ "reasoning_effort": "none" }))));
        assert_eq!(way(server, "other", false).0, 0, "learnt by model");
        assert!(refused(server, "m", 1, 422, "reasoning_effort is not supported"));
        assert_eq!(way(server, "m", true), (2, None));
        assert!(!refused(server, "m", 2, 400, "reasoning"));
    }

    #[test]
    fn other_refusals_change_nothing() {
        let server = "https://other.example.com/v1";
        assert!(!refused(server, "m", 0, 400, "The model does not exist."));
        assert!(!refused(server, "m", 0, 500, "reasoning failed"));
        assert_eq!(way(server, "m", false).0, 0);
    }

    #[test]
    fn two_requests_refused_at_once_skip_no_way() {
        let server = "https://twice.example.com/v1";
        assert!(refused(server, "m", 0, 400, "reasoning"));
        assert!(refused(server, "m", 0, 400, "reasoning"));
        assert_eq!(way(server, "m", false).0, 1);
    }
}
