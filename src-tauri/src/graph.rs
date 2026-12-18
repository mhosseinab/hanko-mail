//! Outlook's categories over Microsoft Graph, since Outlook's IMAP does not carry them, and
//! the reports that tell Outlook's junk filter a message is not junk.
//! Messages are matched by their Message-ID header (internetMessageId in Graph).
//! A failure here never stops the account's mail: the caller reports it and syncs on.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::Value;

use crate::db;
use crate::error::{Error, Result};
use crate::sessions::graph_secret;
use crate::state::AppState;

pub(crate) const ME: &str = "https://graph.microsoft.com/v1.0/me";
/// Pages of 100 read per category at most. Past that the picture is partial, and nothing
/// is cleared on the strength of it.
const MAX_PAGES: usize = 50;

pub(crate) fn http() -> Result<reqwest::Client> {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    Ok(reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()?)
}

/// A string inside an OData filter.
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The Message-ID as HankoMail stores it, without its angle brackets.
pub(crate) fn header_key(internet_id: &str) -> String {
    internet_id
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .to_string()
}

async fn get(client: &reqwest::Client, token: &str, url: &str) -> Result<Value> {
    let response = client.get(url).bearer_auth(token).send().await?;
    if !response.status().is_success() {
        return Err(Error(format!(
            "Outlook refused to list categories ({}).",
            response.status()
        )));
    }
    Ok(response.json().await?)
}

/// Outlook's master list plus every label used here: a category set from this app need not
/// be on the master list, and leaving it out would clear it on the next reconcile.
fn names_to_read(master: &Value, local: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let master = master["value"].as_array().into_iter().flatten();
    for name in master
        .filter_map(|m| m["displayName"].as_str())
        .chain(local.iter().map(String::as_str))
    {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            names.push(name.to_string());
        }
    }
    names
}

/// Every message carrying a category, by Message-ID, with all its categories. None when
/// there were too many to read.
async fn pull(
    client: &reqwest::Client,
    token: &str,
    local: &[String],
) -> Result<Option<HashMap<String, Vec<String>>>> {
    let master = get(
        client,
        token,
        &format!("{ME}/outlook/masterCategories?$select=displayName"),
    )
    .await?;
    let mut pages = Vec::new();
    for name in names_to_read(&master, local) {
        let filter = format!("categories/any(c:c eq {})", literal(&name));
        let mut url = reqwest::Url::parse_with_params(
            &format!("{ME}/messages"),
            [
                ("$filter", filter.as_str()),
                ("$select", "internetMessageId,categories"),
                ("$top", "100"),
            ],
        )
        .map_err(|e| Error(e.to_string()))?
        .to_string();
        let mut read = 0;
        loop {
            let page = get(client, token, &url).await?;
            let next = page["@odata.nextLink"].as_str().map(String::from);
            pages.push(page);
            read += 1;
            match next {
                Some(_) if read >= MAX_PAGES => return Ok(None),
                Some(next) => url = next,
                None => break,
            }
        }
    }
    Ok(Some(collect(&pages)))
}

fn collect(pages: &[Value]) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    for item in pages.iter().filter_map(|p| p["value"].as_array()).flatten() {
        let (Some(id), Some(names)) = (
            item["internetMessageId"].as_str(),
            item["categories"].as_array(),
        ) else {
            continue;
        };
        let names = names
            .iter()
            .filter_map(|n| n.as_str().map(String::from))
            .collect();
        out.insert(header_key(id), names);
    }
    out
}

/// Give every copy of a message in the mailbox these categories.
async fn push(
    client: &reqwest::Client,
    token: &str,
    header: &str,
    categories: &[String],
) -> Result<()> {
    let filter = format!("internetMessageId eq {}", literal(&format!("<{header}>")));
    let url = reqwest::Url::parse_with_params(
        &format!("{ME}/messages"),
        [("$filter", filter.as_str()), ("$select", "id")],
    )
    .map_err(|e| Error(e.to_string()))?;
    let found = get(client, token, url.as_str()).await?;
    for item in found["value"].as_array().into_iter().flatten() {
        let Some(id) = item["id"].as_str() else {
            continue;
        };
        let response = client
            .patch(format!("{ME}/messages/{id}"))
            .bearer_auth(token)
            .json(&serde_json::json!({ "categories": categories }))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(Error(format!(
                "Outlook refused the categories ({}).",
                response.status()
            )));
        }
    }
    Ok(())
}

/// The queued operations that this module sends to Outlook, and IMAP replay leaves alone.
pub(crate) fn over_graph(kind: &str) -> bool {
    kind == db::GRAPH_CATEGORIES || kind == db::GRAPH_NOT_JUNK
}

/// What tells Outlook a message is not junk. The IMAP move takes it to the Inbox, so Graph
/// is not asked to move it as well.
fn not_junk_report() -> Value {
    serde_json::json!({ "IsMessageMoveRequested": false, "ReportAction": "notJunk" })
}

/// Report every copy of a message as not junk, which teaches Outlook's filter.
async fn report_not_junk(client: &reqwest::Client, token: &str, header: &str) -> Result<()> {
    let filter = format!("internetMessageId eq {}", literal(&format!("<{header}>")));
    let url = reqwest::Url::parse_with_params(
        &format!("{ME}/messages"),
        [("$filter", filter.as_str()), ("$select", "id")],
    )
    .map_err(|e| Error(e.to_string()))?;
    let found = get(client, token, url.as_str()).await?;
    for item in found["value"].as_array().into_iter().flatten() {
        let Some(id) = item["id"].as_str() else {
            continue;
        };
        let response = client
            .post(format!("{ME}/messages/{id}/reportMessage"))
            .bearer_auth(token)
            .json(&not_junk_report())
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(Error(format!("Outlook refused the report ({}).", response.status())));
        }
    }
    Ok(())
}

/// Send the account's queued category changes, then take Outlook's categories in.
/// Returns whether any message changed here.
pub(crate) async fn sync_account(state: &AppState, account_id: i64) -> Result<bool> {
    let token = graph_secret(state, account_id).await?;
    let client = http()?;
    let ops = state.read(move |conn| db::due_ops(conn, account_id, crate::now())).await?;
    for op in ops.into_iter().filter(|op| over_graph(&op.kind)) {
        let id = op.payload["id"].as_i64().unwrap_or(0);
        if op.kind == db::GRAPH_NOT_JUNK {
            let header = state.read(move |conn| db::message_header(conn, id)).await.ok().flatten();
            let result = match header {
                Some(header) => report_not_junk(&client, &token, &header).await,
                None => Ok(()),
            };
            state
                .write(move |conn| match result {
                    Err(e) if op.attempts < 5 => db::fail_op(conn, op.id, &e.0),
                    _ => db::remove_op(conn, op.id).map(|_| ()),
                })
                .await?;
            continue;
        }
        let (header, categories) = state
            .read(move |conn| {
                let header = db::message_header(conn, id).ok().flatten();
                Ok((header, db::categories_of(conn, id).unwrap_or_default()))
            })
            .await?;
        let result = match header {
            Some(header) => push(&client, &token, &header, &categories).await,
            None => Ok(()), // gone, or never had a Message-ID: nothing to match it by
        };
        state
            .write(move |conn| match result {
                Err(e) if op.attempts < 5 => db::fail_op(conn, op.id, &e.0),
                _ => db::remove_op(conn, op.id).map(|_| ()),
            })
            .await?;
    }
    let local: Vec<String> = state
        .read(db::list_labels)
        .await?
        .into_iter()
        .map(|label| label.name)
        .collect();
    match pull(&client, &token, &local).await? {
        Some(by_header) => state.write_in_turns(move |db| db::reconcile_categories(db, account_id, &by_header)).await,
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_named_here_are_read_back_even_when_outlook_has_no_such_master_category() {
        let master =
            serde_json::json!({ "value": [{ "displayName": "Red" }, { "displayName": "Work" }] });
        let local = ["work".to_string(), "Made here".to_string()];
        assert_eq!(names_to_read(&master, &local), ["Red", "Work", "Made here"]);
    }

    #[test]
    fn filter_strings_double_their_quotes() {
        assert_eq!(literal("Red"), "'Red'");
        assert_eq!(literal("Kate's"), "'Kate''s'");
    }

    #[test]
    fn pages_become_categories_by_message_id_without_brackets() {
        let pages = [
            serde_json::json!({ "value": [
                { "internetMessageId": "<a@x>", "categories": ["Red", "Blue"] },
                { "categories": ["no id"] },
            ]}),
            serde_json::json!({ "value": [{ "internetMessageId": "b@x", "categories": [] }] }),
        ];
        let got = collect(&pages);
        assert_eq!(got.len(), 2);
        assert_eq!(got["a@x"], ["Red", "Blue"]);
        assert!(got["b@x"].is_empty());
    }

    #[test]
    fn not_junk_is_reported_without_moving_the_message_which_imap_moves() {
        assert_eq!(
            not_junk_report(),
            serde_json::json!({ "IsMessageMoveRequested": false, "ReportAction": "notJunk" })
        );
    }

    #[test]
    fn imap_replay_leaves_what_graph_sends() {
        assert!(over_graph(db::GRAPH_CATEGORIES));
        assert!(over_graph(db::GRAPH_NOT_JUNK));
        assert!(!over_graph("move"));
    }
}
