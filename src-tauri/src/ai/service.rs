//! The HTTP side of the AI features: the user's model server, one request to a model and the
//! system keyring.

use rusqlite::Connection;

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

/// The address requests go to. Plain http is accepted only for a server on this computer,
/// since mail text and the key would otherwise cross the network unencrypted.
pub(crate) fn endpoint(server: &str) -> Result<reqwest::Url> {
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

/// One request to the model server, and its answer.
pub async fn chat(config: &Config, key: Option<&str>, system: &str, user: &str) -> Result<String> {
    talk(config, key, system, user).await.map_err(|failed| failed.error)
}

/// A request that got no answer.
pub(super) struct Failed {
    pub(super) error: Error,
    /// False when it is certain that nothing left this computer.
    pub(super) left: bool,
}

/// The same, saying of a failed request whether its text may have left.
pub(super) async fn talk(
    config: &Config,
    key: Option<&str>,
    system: &str,
    user: &str,
) -> std::result::Result<String, Failed> {
    let unsent = |error| Failed { error, left: false };
    let request = request(config, key, system, user).map_err(unsent)?;
    let response = request.send().await.map_err(|e| Failed {
        left: !e.is_connect() && !e.is_builder(),
        error: Error(format!("Could not reach the model server: {e}")),
    })?;
    read(response).await.map_err(|error| Failed { error, left: true })
}

fn request(
    config: &Config,
    key: Option<&str>,
    system: &str,
    user: &str,
) -> Result<reqwest::RequestBuilder> {
    let url = endpoint(&config.server)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .user_agent("HankoMail")
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let mut body = serde_json::json!({
        "model": config.model,
        "messages": [{ "role": "system", "content": system }, { "role": "user", "content": user }],
    });
    if config.no_thinking {
        body["reasoning"] = serde_json::json!({ "enabled": false });
    }
    let mut request = client.post(url).json(&body);
    if let Some(key) = key.filter(|key| !key.is_empty()) {
        request = request.bearer_auth(key);
    }
    Ok(request)
}

/// What the server answered: the model's text, or why there is none.
async fn read(response: reqwest::Response) -> Result<String> {
    let status = response.status();
    let body = response.text().await?;
    let json: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    if !status.is_success() {
        // The server's own words say more than a status number, such as which model it does not know.
        let said: String = json["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect();
        let what = match status.as_u16() {
            401 | 403 => "The model server refused the key.".to_string(),
            404 => "The model server does not know this address or this model.".to_string(),
            _ => format!("The model server answered {status}."),
        };
        return Err(Error(if said.is_empty() {
            what
        } else {
            format!("{what} It said: {said}")
        }));
    }
    match json["choices"][0]["message"]["content"]
        .as_str()
        .map(str::trim)
    {
        Some(text) if !text.is_empty() => Ok(text.to_string()),
        _ => Err(Error("The model server's answer could not be read.".into())),
    }
}

/// A secret of the AI features from the system keyring, or None when it was never saved.
pub(crate) async fn secret(entry: impl AsRef<str> + Send + 'static) -> Result<Option<String>> {
    tokio::task::spawn_blocking(move || {
        match keyring::Entry::new(crate::KEYRING_SERVICE, entry.as_ref())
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
pub(crate) async fn keep_secret(entry: impl AsRef<str> + Send + 'static, value: String) -> Result<()> {
    tokio::task::spawn_blocking(move || -> Result<()> {
        let entry = keyring::Entry::new(crate::KEYRING_SERVICE, entry.as_ref())?;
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
    let config = Config::load(&db::lock(&state.reader))?;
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
