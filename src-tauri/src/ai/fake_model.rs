//! A model server for tests, on this computer: it says what a test tells it to, and keeps what it was sent.

use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::run::Line;
use super::service::Config;
use crate::state::AppState;

pub(super) enum Says {
    Text(String),
    /// A call of a tool, with its inputs.
    Calls(&'static str, serde_json::Value),
    /// An error, as a server words one.
    Fails(&'static str),
    /// A refusal of the request as it was sent (400), as a server words one.
    Refuses(&'static str),
    /// No answer until the other side closes the connection.
    Nothing,
}

#[derive(Clone, Default)]
pub(super) struct Got {
    /// (instruction, text) of each request, in order.
    pub(super) requests: Arc<Mutex<Vec<(String, String)>>>,
    /// The same requests whole.
    pub(super) bodies: Arc<Mutex<Vec<serde_json::Value>>>,
    /// How many connections were closed while the model was still silent.
    pub(super) closed: Arc<Mutex<usize>>,
}

impl Got {
    pub(super) fn texts(&self) -> Vec<String> {
        self.requests.lock().unwrap().iter().map(|(_, text)| text.clone()).collect()
    }

    pub(super) async fn until(&self, done: impl Fn(&Got) -> bool) {
        for _ in 0..500 {
            if done(self) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the test server waited five seconds in vain");
    }
}

/// `says` is asked with the number of the request, from 0, and its text.
pub(super) async fn model(says: impl Fn(usize, &str) -> Says + Send + Sync + 'static) -> (String, Got) {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let got = Got::default();
    let kept = got.clone();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let sent = read(&mut stream).await;
            let text = |n: usize| sent["messages"][n]["content"].as_str().unwrap().to_string();
            let number = {
                let mut requests = kept.requests.lock().unwrap();
                requests.push((text(0), text(1)));
                kept.bodies.lock().unwrap().push(sent.clone());
                requests.len() - 1
            };
            let (status, body) = match says(number, &text(1)) {
                Says::Text(text) => ("200 OK", serde_json::json!({ "choices": [{ "message": { "content": text }, "finish_reason": "stop" }] })),
                Says::Calls(name, inputs) => {
                    let call = serde_json::json!({ "id": format!("call-{number}"), "type": "function", "function": { "name": name, "arguments": inputs.to_string() } });
                    ("200 OK", serde_json::json!({ "choices": [{ "message": { "content": null, "tool_calls": [call] }, "finish_reason": "tool_calls" }] }))
                }
                Says::Fails(why) => ("500 Internal Server Error", serde_json::json!({ "error": { "message": why } })),
                Says::Refuses(why) => ("400 Bad Request", serde_json::json!({ "error": { "message": why } })),
                Says::Nothing => {
                    let ended = stream.read(&mut [0u8; 16]).await;
                    assert!(matches!(ended, Ok(0) | Err(_)));
                    *kept.closed.lock().unwrap() += 1;
                    continue;
                }
            };
            let (kind, body) = match sent["stream"] == true && status == "200 OK" {
                true => ("text/event-stream", streamed(&body)),
                false => ("application/json", body.to_string()),
            };
            let head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all((head + &body).as_bytes()).await;
        }
    });
    (address, got)
}

/// A whole answer as a stream of chunks: a thought first, then the text a few letters at a time.
fn streamed(whole: &serde_json::Value) -> String {
    let message = &whole["choices"][0]["message"];
    let chunk = |delta: serde_json::Value, end: serde_json::Value| {
        let chunk = serde_json::json!({ "object": "chat.completion.chunk", "id": "c", "model": "small", "choices": [{ "index": 0, "delta": delta, "finish_reason": end }] });
        format!("data: {chunk}\n\n")
    };
    let mut said = chunk(serde_json::json!({ "reasoning": "Thinking it over." }), serde_json::Value::Null);
    let text: Vec<char> = message["content"].as_str().unwrap_or_default().chars().collect();
    for part in text.chunks(4) {
        said += &chunk(serde_json::json!({ "content": part.iter().collect::<String>() }), serde_json::Value::Null);
    }
    if let Some(calls) = message["tool_calls"].as_array() {
        let calls: Vec<_> = calls.iter().enumerate().map(|(n, call)| serde_json::json!({ "index": n, "id": call["id"], "type": "function", "function": call["function"] })).collect();
        said += &chunk(serde_json::json!({ "tool_calls": calls }), serde_json::Value::Null);
    }
    said += &chunk(serde_json::json!({}), whole["choices"][0]["finish_reason"].clone());
    said + "data: [DONE]\n\n"
}

async fn read(stream: &mut tokio::net::TcpStream) -> serde_json::Value {
    let (mut request, mut chunk) = (Vec::new(), [0u8; 4096]);
    loop {
        let n = stream.read(&mut chunk).await.unwrap();
        request.extend_from_slice(&chunk[..n]);
        if let Some(at) = request.windows(4).position(|end| end == b"\r\n\r\n") {
            if let Ok(body) = serde_json::from_slice(&request[at + 4..]) {
                return body;
            }
        }
        assert!(n > 0, "the request ended early");
    }
}

/// A way to this server that needs no keyring.
pub(super) fn line<'a>(state: &'a AppState, server: &str, token: &str) -> Line<'a> {
    let config = Config { server: server.into(), model: "small".into(), on: true, no_thinking: false };
    Line::new(state, state.ai_calls.start(Some(token.into())), config, None)
}
