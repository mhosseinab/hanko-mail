//! "Send to": post a message's subject, sender and date (and its text, if you choose) as JSON to
//! a web address you added, such as a Zapier, n8n or Slack incoming webhook. Only addresses you
//! entered, only over HTTPS with the usual certificate checks, only when you choose Send after
//! seeing exactly what goes.

use std::time::Duration;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db;
use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub url: String,
}

/// The places you added ("send_to_places"), each with an HTTPS address.
pub fn places(conn: &Connection) -> Result<Vec<Place>> {
    let list: Vec<Place> = db::get_setting(conn, "send_to_places")?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    Ok(list.into_iter().filter(|p| checked_url(&p.url).is_ok()).collect())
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

pub async fn post(url: &str, body: String) -> Result<()> {
    let target = checked_url(url)?;
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(20)).user_agent("HankoMail").build()?;
    let answer = client.post(target).header("Content-Type", "application/json").body(body).send().await.map_err(|e| Error(format!("The place did not answer: {e}")))?;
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
}
