//! Where a request goes and how it asks the model to answer without thinking first. Servers take
//! it in different ways: some refuse a field they do not know, and OpenAI's reasoning models take
//! tools on chat completions only without thinking, and name their Responses endpoint for it. The
//! way a server and model take is learnt from their refusals, and kept until the app closes.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use serde_json::{json, Value};

/// The ways, in the order they are tried:
/// 0. chat completions, with the `reasoning` object only when thinking is to be left out:
///    `enabled` in the way OpenRouter takes it, `effort` in the way other servers do;
/// 1. the Responses endpoint, only once the server named it, where thinking is as chosen;
/// 2. chat completions with `reasoning_effort: "none"`, whatever was chosen;
/// 3. chat completions with neither, for a server that refuses both.
pub(super) const RESPONSES: usize = 1;

static LEARNT: LazyLock<Mutex<HashMap<(String, String), usize>>> = LazyLock::new(Mutex::default);

/// The way to use for this server and model, and what it adds to a request.
pub(super) fn way(server: &str, model: &str, no_thinking: bool) -> (usize, Option<Value>) {
    let way = LEARNT.lock().unwrap().get(&(server.to_string(), model.to_string())).copied().unwrap_or(0);
    let adds = match way {
        0 => no_thinking.then(|| json!({ "reasoning": { "enabled": false, "effort": "none" } })),
        // Kept on the server unless told not to, unlike a chat completion.
        RESPONSES => Some(match no_thinking {
            true => json!({ "store": false, "reasoning": { "effort": "none" } }),
            false => json!({ "store": false }),
        }),
        2 => Some(json!({ "reasoning_effort": "none" })),
        _ => None,
    };
    (way, adds)
}

/// True when the server refused a request sent the way `tried` because of the way, and there is
/// a next one: requests to it go that way from now on.
pub(super) fn refused(server: &str, model: &str, tried: usize, status: u16, said: &str) -> bool {
    let said = said.to_lowercase();
    let about_thinking = matches!(status, 400 | 422) && said.contains("reasoning");
    let next = match tried {
        0 if matches!(status, 400 | 422) && said.contains("/responses") => RESPONSES,
        RESPONSES if status == 404 || about_thinking => 2,
        0 if about_thinking => 2,
        2 if about_thinking => 3,
        _ => return false,
    };
    let mut learnt = LEARNT.lock().unwrap();
    let way = learnt.entry((server.to_string(), model.to_string())).or_insert(0);
    *way = (*way).max(next);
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
        assert_eq!(way(server, "m", false), (2, Some(json!({ "reasoning_effort": "none" }))));
        assert_eq!(way(server, "other", false).0, 0, "learnt by model");
        assert!(refused(server, "m", 2, 422, "reasoning_effort is not supported"));
        assert_eq!(way(server, "m", true), (3, None));
        assert!(!refused(server, "m", 3, 400, "reasoning"));
    }

    #[test]
    fn a_server_that_names_its_responses_endpoint_is_asked_there_and_if_it_has_none_without_thinking() {
        let server = "https://responses.example.com/v1";
        assert!(refused(server, "m", 0, 400, "Function tools with reasoning_effort are not supported. Use /v1/responses or set reasoning_effort to 'none'."));
        assert_eq!(way(server, "m", false), (RESPONSES, Some(json!({ "store": false }))));
        assert_eq!(way(server, "m", true).1.unwrap()["reasoning"], json!({ "effort": "none" }));
        assert!(!refused(server, "m", RESPONSES, 401, "Wrong key."));
        assert!(refused(server, "m", RESPONSES, 404, "Not found."));
        assert_eq!(way(server, "m", false).0, 2);
    }

    #[test]
    fn other_refusals_change_nothing() {
        let server = "https://other.example.com/v1";
        assert!(!refused(server, "m", 0, 400, "The model does not exist."));
        assert!(!refused(server, "m", 0, 404, "No /responses here."));
        assert!(!refused(server, "m", 0, 500, "reasoning failed"));
        assert_eq!(way(server, "m", false).0, 0);
    }

    #[test]
    fn two_requests_refused_at_once_skip_no_way() {
        let server = "https://twice.example.com/v1";
        assert!(refused(server, "m", 0, 400, "reasoning"));
        assert!(refused(server, "m", 0, 400, "reasoning"));
        assert_eq!(way(server, "m", false).0, 2);
    }
}
