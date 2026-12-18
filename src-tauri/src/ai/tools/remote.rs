//! The tool that searches the mail servers for messages whose text is not on this computer yet.

use serde::Deserialize;
use serde_json::{json, Value};

use super::super::agent::Tool;
use super::{read, Tools};
use crate::error::{Error, Result};
use crate::server_search::{search, Found};

pub(super) fn tool() -> Tool {
    Tool {
        name: "remote_search",
        about: "Searches the user's mail servers and downloads the text of the messages found there, so that sql and open can read it. \
                Older messages are listed in mail with their sender, date and subject, but their text is empty (NULL) and their words are not searched until it is downloaded. \
                Search with sql first. If older messages could change the answer, use this even when sql found some matches. \
                It tells only how many texts were downloaded: look for them with sql afterwards."
            .into(),
        inputs: json!({
            "type": "object",
            "properties": {
                "words": {
                    "type": "array",
                    "items": { "type": "string" },
                    "minItems": 1,
                    "description": "Words or phrases that all stand in the message, such as [\"invoice\", \"Brightwater\"]. Words only, in any language: no operators. The fewer, the more is found.",
                },
            },
            "required": ["words"],
        }),
    }
}

#[derive(Deserialize)]
struct Inputs {
    words: Vec<String>,
}

/// The words of a call, for the user.
pub(super) fn words(inputs: &Value) -> String {
    inputs["words"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
}

pub(super) async fn run(tools: &Tools<'_>, inputs: Value) -> Result<String> {
    let Inputs { words } = read(inputs)?;
    let words: Vec<String> = words.iter().map(|word| tools.desk().mask.show(word)).collect();
    let searching = search(tools.line.state, &words, None, tools.notifier);
    let found = tools.line.stop.or(searching).await;
    let mut desk = tools.desk();
    let gap = match &found {
        Ok(report) if !report.failed.is_empty() => Some("Some accounts or folders could not be searched."),
        Ok(report) if report.left > 0 => Some("Some matching messages still need to be downloaded."),
        Ok(_) => None,
        Err(_) => Some("The mail server search failed."),
    };
    if let Some(why) = gap {
        desk.incomplete.insert(words, why.into());
    } else {
        desk.incomplete.remove(&words);
    }
    // An address or an error of a server can name somebody.
    match found {
        Ok(mut found) => {
            if found.fetched > 0 {
                desk.looked = false;
            }
            found.failed = found.failed.iter().map(|why| desk.mask.hide(why)).collect();
            Ok(told(found))
        }
        Err(error) => Err(Error(desk.mask.hide(&error.0))),
    }
}

/// What was found, in words for the model.
fn told(Found { fetched, left, failed }: Found) -> String {
    let mut said = match fetched {
        0 => "No other message with these words was found on the mail servers.".to_string(),
        1 => "The text of 1 message was downloaded. Search again with sql.".to_string(),
        _ => format!("The text of {fetched} messages was downloaded. Search again with sql."),
    };
    if left > 0 {
        said += &format!(" {left} more match and are still to be downloaded: call remote_search again with the same words to get them.");
    }
    if !failed.is_empty() {
        said = format!("These accounts could not be searched, so say that something may be missing: {} {said}", failed.join(" "));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::super::super::fake_model::line;
    use super::super::{tests::said, Desk};
    use super::*;
    use crate::guard::Mask;
    use crate::server_search::tests::{mailbox, real_mailbox, server};
    use crate::sync::Silent;

    #[test]
    fn the_model_is_told_how_many_texts_came_and_nothing_of_them() {
        let nothing = told(Found::default());
        assert!(nothing.starts_with("No other message"), "{nothing}");
        assert_eq!(told(Found { fetched: 1, ..Found::default() }), "The text of 1 message was downloaded. Search again with sql.");
        let more = told(Found { fetched: 200, left: 30, failed: Vec::new() });
        assert!(more.starts_with("The text of 200 messages was downloaded. Search again with sql. 30 more match"), "{more}");
        let missing = told(Found { failed: vec!["a@b.example: No answer.".into()], ..Found::default() });
        assert!(missing.starts_with("These accounts could not be searched, so say that something may be missing: a@b.example: No answer. No other message"), "{missing}");
    }

    #[tokio::test]
    async fn the_servers_are_searched_for_the_hidden_words_themselves() {
        let state = mailbox(3).await;
        let (session, heard) = server(2..=3).await;
        state.interactive.lock().await.insert(1, session);
        let line = line(&state, "http://localhost", "t");
        let mut mask = Mask::default();
        assert_eq!(mask.hide("lena@vogt.example"), "[EMAIL_1]");
        let tools = Tools::new(&line, "", Desk::new(mask, None), &Silent, false);
        let found = tools.call("remote_search".into(), json!({ "words": ["[EMAIL_1]", "nine"] })).await;
        assert_eq!(said(found), "The text of 2 messages was downloaded. Search again with sql.");
        assert!(heard.lock().unwrap().iter().any(|said| said == "UID SEARCH TEXT \"lena@vogt.example\" TEXT \"nine\""));
        let read = tools.call("sql".into(), json!({ "query": "SELECT count(*) FROM mail WHERE words MATCH 'nine'" })).await;
        let read = said(read);
        assert!(read.contains("[2]"), "{read}");
    }

    #[tokio::test]
    async fn a_text_on_a_real_server_can_be_found_and_read_once_it_is_downloaded() {
        let Some((state, _, _alone)) = real_mailbox().await else { return };
        let id: i64 = state
            .read(|conn| Ok(conn.query_row("SELECT id FROM messages WHERE subject LIKE '%xpense%' AND from_name LIKE 'Laurence%'", [], |r| r.get(0))?))
            .await
            .unwrap();
        let line = line(&state, "http://localhost", "t");
        let tools = Tools::new(&line, "", Desk::new(Mask::default(), None), &Silent, false);
        let open = || tools.call("open".into(), json!({ "message": id }));
        let find = || tools.call("sql".into(), json!({ "query": "SELECT id FROM mail WHERE words MATCH '\"updated instructions\"'" }));
        assert!(said(open().await).contains("not on this computer yet"));
        assert!(!said(find().await).contains(&format!("[{id}]")));
        let found = said(tools.call("remote_search".into(), json!({ "words": ["updated instructions", "Laurence"] })).await);
        assert_eq!(found, "The text of 1 message was downloaded. Search again with sql.");
        let listed = said(find().await);
        assert!(listed.contains(&format!("[{id}]")), "{listed}");
        assert!(said(open().await).contains("updated instructions for expense reports"));
    }

    #[tokio::test]
    async fn an_error_names_nobody() {
        // Katy's account has no connection and no password here, so it cannot be searched.
        let state = mailbox(1).await;
        let line = line(&state, "http://localhost", "t");
        let tools = Tools::new(&line, "", Desk::new(Mask::default(), None), &Silent, false);
        let told = said(tools.call("remote_search".into(), json!({ "words": ["Zürich"] })).await);
        assert!(told.starts_with("These accounts could not be searched, so say that something may be missing: [EMAIL_1]: "), "{told}");
        assert!(!told.contains("katy@example.com"), "{told}");
    }
}
