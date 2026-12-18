//! Outlook's own search over Microsoft Graph, for words its IMAP server cannot search for:
//! it takes plain English letters only. It gives the Message-IDs of the messages found.

use std::collections::HashSet;

use serde_json::Value;

use crate::error::{send_failed, Error, Result};
use crate::graph::{header_key, http, ME};
use crate::sessions::{graph_secret_for, AccountOwner};
use crate::state::AppState;

/// Pages of 100: Graph finds 1,000 messages at most.
const MAX_PAGES: usize = 10;

/// The Message-IDs, without brackets, of the messages in the account that hold all the words.
pub(crate) async fn message_ids(state: &AppState, owner: &AccountOwner, words: &[String]) -> Result<HashSet<String>> {
    let token = graph_secret_for(state, owner).await?;
    let client = http()?;
    let search = format!("\"{}\"", query(words).replace('"', "\\\""));
    let params = [("$search", search.as_str()), ("$select", "internetMessageId"), ("$top", "100")];
    let mut url = reqwest::Url::parse_with_params(&format!("{ME}/messages"), params).map_err(|e| Error(e.to_string()))?.to_string();
    let mut found = HashSet::new();
    for _ in 0..MAX_PAGES {
        owner.check()?;
        // The address of the request holds the words: an error leaves it out.
        let response = client.get(&url).bearer_auth(&token).send().await.map_err(|e| send_failed("Outlook", e))?;
        if !response.status().is_success() {
            return Err(Error(format!("Outlook refused the search ({}).", response.status())));
        }
        let page: Value = response.json().await.map_err(|e| send_failed("Outlook", e))?;
        add(&page, &mut found);
        match page["@odata.nextLink"].as_str() {
            Some(next) => url = next.to_string(),
            None => break,
        }
    }
    Ok(found)
}

/// The words as Outlook's search: each one, or each phrase, must be in the message.
fn query(words: &[String]) -> String {
    words.iter().map(|word| format!("\"{word}\"")).collect::<Vec<_>>().join(" AND ")
}

fn add(page: &Value, found: &mut HashSet<String>) {
    let messages = page["value"].as_array().into_iter().flatten();
    found.extend(messages.filter_map(|message| message["internetMessageId"].as_str()).map(header_key));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_must_be_in_the_message() {
        assert_eq!(query(&["Zürich".to_string(), "march 2026".to_string()]), "\"Zürich\" AND \"march 2026\"");
    }

    #[test]
    fn pages_become_message_ids_without_brackets() {
        let page = serde_json::json!({ "value": [{ "internetMessageId": "<a@x>" }, { "id": "no header" }, { "internetMessageId": "b@x" }] });
        let mut found = std::collections::HashSet::new();
        add(&page, &mut found);
        assert_eq!(found, std::collections::HashSet::from(["a@x".to_string(), "b@x".to_string()]));
    }
}
