//! "Send to": post a message's subject, sender and date (and its text, if you choose) as JSON to
//! a web address you added, such as a Zapier, n8n or Slack incoming webhook. Only addresses you
//! entered, only over HTTPS with the usual certificate checks, only when you choose Send after
//! seeing exactly what goes.

use std::time::Duration;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::{db, settings};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub url: String,
}

/// The places you added ("send_to_places"), each with an HTTPS address.
pub fn places(conn: &Connection) -> Result<Vec<Place>> {
    Ok(settings::send_to_places::<Place>(conn)?.into_iter().filter(|p| checked_url(&p.url).is_ok()).collect())
}

/// A new "send_to_places" is saved only when every place in it has a usable address. The error
/// never repeats the list: an address can hold the webhook's secret.
pub fn check_setting(key: &str, value: &str) -> Result<()> {
    let usable = |list: Vec<Place>| list.iter().all(|p| checked_url(&p.url).is_ok());
    match key != settings::SEND_TO_PLACES || serde_json::from_str(value).is_ok_and(usable) {
        true => Ok(()),
        false => Err(Error("A Send to place needs an https:// address without a user name or password in it.".into())),
    }
}

/// The address of the place chosen, if it is one of yours, and the text to post, if it is still
/// exactly what the preview showed.
pub fn ready(conn: &Connection, message_id: i64, url: &str, include_text: bool, shown: &str) -> Result<(reqwest::Url, String)> {
    let place = places(conn)?.into_iter().find(|p| p.url == url).ok_or(Error("That place is no longer in Settings.".into()))?;
    let body = payload(conn, message_id, include_text)?;
    if body != shown {
        return Err(Error("The message changed after the preview. Look at it again, then send.".into()));
    }
    Ok((checked_url(&place.url)?, body))
}

/// An address may be used: HTTPS, with a host, and no user name or password in it.
pub fn checked_url(url: &str) -> Result<reqwest::Url> {
    let u = reqwest::Url::parse(url.trim()).map_err(|_| Error("That is not a web address.".into()))?;
    if u.scheme() != "https" || u.host_str().is_none_or(str::is_empty) || !u.username().is_empty() || u.password().is_some() {
        return Err(Error("Use an https:// address without a user name or password in it.".into()));
    }
    Ok(u)
}

/// Exactly what is sent, as the preview shows it.
pub fn payload(conn: &Connection, message_id: i64, include_text: bool) -> Result<String> {
    let m = db::message_for_export(conn, message_id)?.ok_or(Error("This message no longer exists.".into()))?;
    let date = chrono::DateTime::from_timestamp(m.date, 0).map(|d| d.to_rfc3339()).unwrap_or_default();
    let mut body = serde_json::json!({ "subject": m.subject, "from": m.from, "date": date });
    if include_text {
        body["text"] = serde_json::Value::String(m.text);
    }
    Ok(serde_json::to_string_pretty(&body)?)
}

pub async fn post(target: reqwest::Url, body: String) -> Result<()> {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(20)).user_agent("HankoMail").build()?;
    let answer = client.post(target).header("Content-Type", "application/json").body(body).send().await.map_err(|e| crate::error::send_failed("The place", e))?;
    if !answer.status().is_success() {
        return Err(Error(format!("The place said no ({}).", answer.status())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_addresses_without_credentials_are_used() {
        assert!(checked_url("https://hooks.example/in/1").is_ok());
        assert!(checked_url("http://hooks.example/in/1").is_err());
        assert!(checked_url("https://user:pw@hooks.example/").is_err());
        assert!(checked_url("ftp://x.example").is_err());
        assert!(checked_url("not a url").is_err());
    }

    #[test]
    fn the_payload_has_the_text_only_when_asked() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, subject, from_name, from_address, date) VALUES (1, 1, 'Launch', 'Lena', 'lena@work.example', 0);
             INSERT INTO bodies (message_id, plain) VALUES (1, 'Hi Ann');
             INSERT INTO settings (key, value) VALUES ('send_to_places', '[{\"name\":\"n8n\",\"url\":\"https://n8n.example/hook\"},{\"name\":\"bad\",\"url\":\"http://x.example\"}]');",
        )
        .unwrap();
        let without = payload(&conn, 1, false).unwrap();
        assert!(without.contains("\"from\": \"Lena <lena@work.example>\"") && without.contains("1970-01-01T00:00:00+00:00") && !without.contains("Hi Ann"), "{without}");
        assert!(payload(&conn, 1, true).unwrap().contains("\"text\": \"Hi Ann\""));
        assert_eq!(places(&conn).unwrap().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["n8n"]);
    }

    fn stored_with_an_old_place_first() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, subject, from_name, from_address, date, preview) VALUES (1, 1, 'Launch', 'Lena', 'lena@work.example', 0, 'Hi');
             INSERT INTO settings (key, value) VALUES ('send_to_places', '[{\"name\":\"Old\",\"url\":\"http://old.example/in\"},{\"name\":\"Slack\",\"url\":\"https://hooks.slack.example/T0\"}]');",
        )
        .unwrap();
        conn
    }

    #[test]
    fn it_goes_to_the_place_chosen_or_nowhere() {
        let conn = stored_with_an_old_place_first();
        let shown = payload(&conn, 1, false).unwrap();
        let (to, body) = ready(&conn, 1, "https://hooks.slack.example/T0", false, &shown).unwrap();
        assert_eq!((to.as_str(), body.as_str()), ("https://hooks.slack.example/T0", shown.as_str()));
        assert!(ready(&conn, 1, "http://old.example/in", false, &shown).is_err());
        assert!(ready(&conn, 1, "https://elsewhere.example/in", false, &shown).is_err());
    }

    #[test]
    fn nothing_goes_that_the_preview_did_not_show() {
        let conn = stored_with_an_old_place_first();
        let shown = payload(&conn, 1, true).unwrap();
        conn.execute("INSERT INTO bodies (message_id, plain) VALUES (1, 'Hi Ann, the whole long text')", []).unwrap();
        let refused = ready(&conn, 1, "https://hooks.slack.example/T0", true, &shown).unwrap_err();
        assert!(refused.0.contains("Look at it again"), "{}", refused.0);
    }

    #[test]
    fn only_usable_places_are_saved_and_the_error_keeps_the_address_secret() {
        assert!(check_setting("send_to_places", r#"[{"name":"Slack","url":"https://hooks.slack.example/T0/secret"}]"#).is_ok());
        assert!(check_setting("send_to_places", "[]").is_ok());
        let bad = check_setting("send_to_places", r#"[{"name":"Old","url":"http://old.example/in/secret"}]"#).unwrap_err();
        assert!(!bad.0.contains("secret"), "{}", bad.0);
        assert!(check_setting("send_to_places", r#"[{"name":1,"url":"https://a.example/"}]"#).is_err());
        assert!(check_setting("send_to_places", "not json").is_err());
        assert!(check_setting("list_density", "http://anything").is_ok());
    }

    #[tokio::test]
    async fn a_place_that_does_not_answer_is_not_named_by_its_address() {
        let to = checked_url("https://127.0.0.1:1/services/T0/secret-token").unwrap();
        let failed = post(to, "{}".into()).await.unwrap_err();
        assert!(!failed.0.contains("secret-token"), "{}", failed.0);
    }
}
