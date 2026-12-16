use std::time::Duration;

use futures::{stream::FuturesUnordered, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::config::Config;
use crate::error::{Error, Result};

pub(super) const MAX_CALLBACK_BYTES: usize = 8192;
const CALLBACK_REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_CALLBACK_CONNECTIONS: usize = 8;

/// The temporary port on this computer that the browser comes back to.
pub struct Loopback {
    pub(super) listeners: Vec<TcpListener>,
    pub redirect_uri: String,
}

impl Loopback {
    pub async fn bind(config: &Config) -> Result<Loopback> {
        let first = TcpListener::bind("127.0.0.1:0").await?;
        let port = first.local_addr()?.port();
        let mut listeners = vec![first];
        // A browser may take "localhost" to mean the IPv6 loopback address.
        if config.redirect_host == "localhost" {
            if let Ok(second) = TcpListener::bind(("::1", port)).await {
                listeners.push(second);
            }
        }
        Ok(Loopback {
            listeners,
            redirect_uri: format!("http://{}:{port}", config.redirect_host),
        })
    }

    async fn accept(&self) -> std::io::Result<TcpStream> {
        match self.listeners.as_slice() {
            [one] => Ok(one.accept().await?.0),
            [a, b, ..] => tokio::select! {
                stream = a.accept() => Ok(stream?.0),
                stream = b.accept() => Ok(stream?.0),
            },
            [] => std::future::pending().await,
        }
    }
}

impl From<TcpListener> for Loopback {
    fn from(listener: TcpListener) -> Loopback {
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        Loopback {
            listeners: vec![listener],
            redirect_uri: format!("http://127.0.0.1:{port}"),
        }
    }
}

/// Wait for the browser to come back to our loopback port and return the code.
pub async fn wait_for_code(
    loopback: Loopback,
    expected_state: &str,
    timeout: Duration,
) -> Result<String> {
    let accept = async {
        // Bound both the number and lifetime of incoming requests. A local page that opens
        // a connection without sending a request must not block the real browser callback.
        let mut pending = FuturesUnordered::new();
        loop {
            tokio::select! {
                stream = loopback.accept(), if pending.len() < MAX_CALLBACK_CONNECTIONS => {
                    pending.push(handle_callback(stream?, expected_state));
                }
                Some(outcome) = pending.next(), if !pending.is_empty() => {
                    if let Some(outcome) = outcome {
                        return outcome;
                    }
                }
            }
        }
    };
    match tokio::time::timeout(timeout, accept).await {
        Ok(result) => result,
        Err(_) => Err(Error("Sign-in timed out. Try again.".into())),
    }
}

async fn handle_callback(mut stream: TcpStream, expected_state: &str) -> Option<Result<String>> {
    let request =
        tokio::time::timeout(CALLBACK_REQUEST_TIMEOUT, read_callback_request(&mut stream)).await;
    let (status, outcome) = match request {
        Ok(Ok(request)) => parse_callback(&request, expected_state),
        _ => ("400 Bad Request", None),
    };
    let (title, next) = match &outcome {
        Some(Ok(_)) => ("Sign-in received", "Go back to HankoMail to finish setting up your account. You can close this tab."),
        Some(Err(_)) => ("Sign-in was not completed", "Go back to HankoMail to see what happened and try again."),
        None => ("This is not a valid sign-in response", "Go back to HankoMail and start the sign-in again. You can close this tab."),
    };
    // Nothing from the URL or provider is echoed into this page.
    let response = format!("HTTP/1.1 {status}\r\n{}", page(title, next));
    let _ = tokio::time::timeout(
        CALLBACK_REQUEST_TIMEOUT,
        stream.write_all(response.as_bytes()),
    )
    .await;
    outcome
}

const PAGE_STYLE: &str = "body{margin:0;min-height:100vh;display:grid;place-items:center;font:15px/1.5 system-ui,-apple-system,'Segoe UI',sans-serif;background:#f6f7f9;color:#1d2330}main{max-width:360px;padding:40px 32px;text-align:center;background:#fff;border:1px solid #e3e6eb;border-radius:16px}svg{width:56px;height:56px}h1{margin:20px 0 8px;font-size:20px;font-weight:600}p{margin:0;color:#5b6472}@media(prefers-color-scheme:dark){body{background:#14171c;color:#e8eaee}main{background:#1c2027;border-color:#2c313a}p{color:#a3abb8}}";

/// The page the browser shows after coming back, with its headers. Only its own style block may
/// run: the policy names that block by hash, and the logo is drawn inline, so nothing is fetched.
fn page(title: &str, next: &str) -> String {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    let hash = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(PAGE_STYLE));
    let logo = include_str!("../../../src/assets/hankomail-logo.svg");
    let body = format!("<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>HankoMail</title><style>{PAGE_STYLE}</style><main>{logo}<h1>{title}</h1><p>{next}</p></main>");
    format!("Content-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nPragma: no-cache\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'sha256-{hash}'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n{body}", body.len())
}

async fn read_callback_request(stream: &mut TcpStream) -> Result<String> {
    let mut request = Vec::new();
    let mut chunk = [0; 1024];
    while request.len() < MAX_CALLBACK_BYTES {
        let remaining = (MAX_CALLBACK_BYTES - request.len()).min(chunk.len());
        let read = stream.read(&mut chunk[..remaining]).await?;
        if read == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..read]);
        if let Some(end) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            return Ok(String::from_utf8(request[..end].to_vec())?);
        }
    }
    Err(Error("Invalid or oversized sign-in response.".into()))
}

pub(super) fn parse_callback(
    request: &str,
    expected_state: &str,
) -> (&'static str, Option<Result<String>>) {
    let reject = ("400 Bad Request", None);
    let mut parts = request
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace();
    let (Some("GET"), Some(path), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return reject;
    };
    if !matches!(version, "HTTP/1.0" | "HTTP/1.1")
        || !path.starts_with('/')
        || path.starts_with("//")
    {
        return reject;
    }
    let Ok(url) = reqwest::Url::parse(&format!("http://127.0.0.1{path}")) else {
        return reject;
    };
    if url.path() != "/" || url.fragment().is_some() {
        return ("404 Not Found", None);
    }
    let (mut code, mut state, mut error) = (None, None, None);
    for (key, value) in url.query_pairs() {
        let slot = match key.as_ref() {
            "code" => &mut code,
            "state" => &mut state,
            "error" => &mut error,
            _ => continue,
        };
        if slot.replace(value.into_owned()).is_some() {
            return reject; // Ambiguous duplicate parameters are never accepted.
        }
    }
    // Check state on error responses too. Stray or forged requests must not cancel a
    // pending sign-in; keep listening for the callback belonging to this request.
    if state.as_deref() != Some(expected_state) || expected_state.is_empty() {
        return reject;
    }
    let outcome = match (code, error) {
        (Some(code), None) if !code.is_empty() && !code.contains(char::is_control) => Ok(code),
        (None, Some(error)) if !error.is_empty() => Err(Error(match error.as_str() {
            "access_denied" => {
                "Sign-in was cancelled or the requested access was not allowed.".into()
            }
            _ => "The provider could not complete sign-in. Please try again.".into(),
        })),
        _ => return reject,
    };
    ("200 OK", Some(outcome))
}
