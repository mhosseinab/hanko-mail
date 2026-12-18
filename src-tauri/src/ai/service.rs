//! The user's model server as the settings name it, its address, and the key in the system keyring.

use rusqlite::Connection;

use super::agent::chat;
#[cfg(test)]
use crate::db;
use crate::error::{Error, Result};
use crate::state::AppState;
use crate::settings;

/// The keyring entry that holds the key of the user's model server.
pub(super) const KEY_ENTRY: &str = "ai-api-key";

/// The user's model server.
pub struct Config {
    pub server: String,
    pub model: String,
    /// True once the user has read what these features send and switched them on.
    pub on: bool,
    /// For the user's own server: ask the model to answer without thinking first, in the way
    /// OpenRouter takes it. Off unless chosen, since another server may refuse the field.
    pub no_thinking: bool,
}

impl Config {
    pub fn load(conn: &Connection) -> Result<Config> {
        Ok(Config {
            server: settings::ai_server(conn)?,
            model: settings::ai_model(conn)?,
            on: settings::ai_consent(conn)? == "yes",
            no_thinking: settings::ai_thinking(conn)? == "off",
        })
    }

    pub fn complete(&self) -> bool {
        self.on && self.entered()
    }

    /// Why a request cannot go yet, in the words the settings show.
    pub fn missing(&self) -> Option<&'static str> {
        if !self.entered() {
            Some("Enter the server's address and a model first.")
        } else if !self.on {
            Some("AI is off. Turn it on at the top of this page first.")
        } else {
            None
        }
    }

    /// A server and a model are entered: enough to test the connection, which sends no mail.
    pub fn entered(&self) -> bool {
        !self.server.is_empty() && !self.model.is_empty()
    }

    /// The model as the list of requests names it.
    pub fn listed_model(&self) -> String {
        self.model.clone()
    }

    /// The server's name, as shown to the user wherever a request went.
    pub fn host(&self) -> String {
        reqwest::Url::parse(&self.server)
            .ok()
            .and_then(|url| url.host_str().map(str::to_string))
            .unwrap_or_default()
    }

    /// The user's key for their server, from the system keyring.
    pub(super) async fn key(&self) -> Result<Option<String>> {
        secret(KEY_ENTRY).await
    }
}

/// True when the user chose that the model thinks out its plan at the first request of a
/// question and answers each later one without thinking: faster, but sums can come out wrong.
pub(super) fn thinks_only_to_plan(conn: &Connection) -> Result<bool> {
    Ok(settings::ai_thinking(conn)? == "plan")
}

/// The address requests go to. Plain http is accepted only for a server on this computer,
/// since mail text and the key would otherwise cross the network unencrypted.
pub(super) fn endpoint(server: &str) -> Result<reqwest::Url> {
    let wrong = || Error("Enter the server's address, such as https://api.example.com/v1.".into());
    let base = reqwest::Url::parse(server.trim()).map_err(|_| wrong())?;
    let local = matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match base.scheme() {
        "https" => {}
        "http" if local => {}
        "http" => {
            return Err(Error(
                "Use an https:// address for a server that is not on this computer.".into(),
            ))
        }
        _ => return Err(wrong()),
    }
    reqwest::Url::parse(&format!(
        "{}/chat/completions",
        server.trim().trim_end_matches('/')
    ))
    .map_err(|_| wrong())
}

/// A request that got no answer.
pub(super) struct Failed {
    pub(super) error: Error,
    /// False when it is certain that nothing left this computer.
    pub(super) left: bool,
}

/// The keyring entry of a saved provider that is not in use. The one in use keeps its key in
/// KEY_ENTRY, so requests read it as they always did.
pub(super) fn provider_entry(id: &str) -> Result<String> {
    let fits = !id.is_empty()
        && id.len() <= 40
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !fits {
        return Err(Error("This provider has no usable name.".into()));
    }
    Ok(format!("{KEY_ENTRY}-{id}"))
}

/// Puts the key in use away under the provider it belonged to, and takes out the key of the
/// provider chosen next. Neither key is lost; a provider without a key leaves none in use.
pub(super) async fn switch_key(from: &str, to: &str) -> Result<()> {
    let (from, to) = (provider_entry(from)?, provider_entry(to)?);
    let current = secret(KEY_ENTRY).await?.unwrap_or_default();
    let next = secret(&to).await?.unwrap_or_default();
    keep_secret(&from, current).await?;
    keep_secret(KEY_ENTRY, next).await
}

/// A secret of the AI features from the system keyring, or None when it was never saved.
pub(super) async fn secret(entry: &str) -> Result<Option<String>> {
    let entry = entry.to_owned();
    tokio::task::spawn_blocking(move || {
        match keyring::Entry::new(crate::KEYRING_SERVICE, &entry)
            .and_then(|entry| entry.get_password())
        {
            Ok(key) => Ok(Some(key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(Error(format!(
                "Could not read the key from the system keyring: {e}"
            ))),
        }
    })
    .await?
}

/// Save a secret in the system keyring; an empty one removes it.
pub(super) async fn keep_secret(entry: &str, value: String) -> Result<()> {
    let entry = entry.to_owned();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let entry = keyring::Entry::new(crate::KEYRING_SERVICE, &entry)?;
        match value.trim() {
            "" => match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(e.into()),
            },
            value => Ok(entry.set_password(value)?),
        }
    })
    .await?
    .map_err(|e| {
        Error(format!(
            "Could not save the key in the system keyring: {}",
            e.0
        ))
    })
}

/// Send one short question that holds no mail, to check the server, the key and the model.
pub(super) async fn ping(state: &AppState) -> Result<String> {
    let config = state.read(Config::load).await?;
    if let Some(missing) = config.missing() {
        return Err(Error(missing.into()));
    }
    chat(
        &config,
        config.key().await?.as_deref(),
        "Answer with the single word: ready",
        "Are you there?",
    )
    .await?;
    Ok(format!(
        "{} answered with the model {}.",
        config.host(),
        config.model
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_saved_provider_keeps_its_key_in_its_own_keyring_entry() {
        assert_eq!(provider_entry("p2").unwrap(), "ai-api-key-p2");
        assert_ne!(provider_entry("p2").unwrap(), provider_entry("p3").unwrap());
        for wrong in ["", "../x", "a b", "P2", &"p".repeat(41)] {
            assert!(provider_entry(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_model_thinks_only_to_plan_when_the_user_chose_it() {
        let conn = super::super::evaluation::mailbox();
        assert!(!thinks_only_to_plan(&conn).unwrap());
        for (chosen, only_to_plan) in [("plan", true), ("off", false), ("on", false)] {
            db::set_setting(&conn, settings::AI_THINKING, chosen).unwrap();
            assert_eq!(thinks_only_to_plan(&conn).unwrap(), only_to_plan, "{chosen}");
        }
    }

    #[tokio::test]
    async fn responsiveness_model_check_yields_before_reading_settings() {
        let state = AppState::new(crate::store::open_in_memory().unwrap());
        // Missing configuration requires a DB read but no network or keyring.
        let verify = crate::state::AppState::check_background_sql(&state.db);
        assert!(ping(&state).await.is_err());
        verify();
    }
}
