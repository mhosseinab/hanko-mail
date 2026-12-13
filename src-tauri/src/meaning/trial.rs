//! What the tests of search by meaning share: made-up models that know three words, and a server
//! for vectors on this computer.

use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::choose::{choose, Choice};
use super::engine::tests::tiny;
use super::index::run_out;
use super::models::Model;
use crate::db;
use crate::state::AppState;

/// The app with the AI switched on and two made-up models, the first one on disk. For both, "cat" and "kitten" mean
/// the same, "tax" something else, and every other word nothing.
pub(crate) fn state(conn: Connection, name: &str) -> AppState {
    over(AppState::new(conn), name)
}

/// The same with a connection that writes and another that reads, as the app has them.
pub(crate) fn two_connections(name: &str, mails: &[(i64, &str)]) -> AppState {
    let key = "0123456789abcdef".repeat(4);
    let path = std::env::temp_dir().join(format!("hankomail-meaning-{name}-{}.db", std::process::id()));
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", path.display()));
    }
    let writer = crate::store::open(&path, &key).unwrap();
    fill(&writer, mails);
    over(AppState::with_reader(writer, crate::store::open_reader(&path, &key).unwrap()), name)
}

fn over(mut state: AppState, name: &str) -> AppState {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    for (key, value) in [("ai_server", "http://127.0.0.1:9/v1"), ("ai_model", "small"), ("ai_consent", "yes")] {
        db::set_setting(&state.conn(), key, value).unwrap();
    }
    let (root, basic) = tiny(name);
    let meaning = Arc::get_mut(&mut state.meaning).unwrap();
    meaning.models = vec![basic, Model { id: "standard", ..basic }];
    meaning.root.set(root).unwrap();
    meaning.pause = std::time::Duration::from_millis(1);
    state
}

/// Choose a model and have its files on disk, as after a download. (Those that no index uses are
/// deleted.)
pub(crate) async fn choose_here(state: &AppState, id: &str) {
    choose(state, local(id)).await.unwrap();
    let (from, basic) = tiny(&format!("copy-{}", state.meaning.root().unwrap().file_name().unwrap().to_string_lossy()));
    let model = state.meaning.models.iter().find(|model| model.id == id).unwrap();
    let folder = model.folder(state.meaning.root().unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["model.safetensors", "tokenizer.json"] {
        std::fs::copy(basic.folder(&from).join(file), folder.join(file)).unwrap();
    }
}

pub(crate) fn mailbox(mails: &[(i64, &str)]) -> Connection {
    let conn = crate::store::open_in_memory().unwrap();
    fill(&conn, mails);
    conn
}

fn fill(conn: &Connection, mails: &[(i64, &str)]) {
    conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy Reid', 'imap')", []).unwrap();
    for (id, role) in [(10, "inbox"), (12, "trash"), (13, "junk"), (14, "drafts"), (16, "custom")] {
        conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (?1, 1, 'f' || ?1, 'f' || ?1, ?2)", params![id, role]).unwrap();
    }
    for (id, text) in mails {
        add(conn, *id, text, 10);
    }
}

/// A message from Omar Haddad, the newer the higher its id.
pub(crate) fn add(conn: &Connection, id: i64, text: &str, folder: i64) {
    conn.execute("INSERT INTO messages (id, account_id, from_name, from_address, to_list, subject, date, thread_key) VALUES (?1, 1, 'Omar Haddad', 'omar@haddad.example', 'Katy Reid', 'Note', ?1, ?1)", [id]).unwrap();
    conn.execute("INSERT INTO message_folders (message_id, folder_id) VALUES (?1, ?2)", [id, folder]).unwrap();
    conn.execute("INSERT INTO bodies (message_id, plain) VALUES (?1, ?2)", params![id, text]).unwrap();
}

pub(crate) fn attach(conn: &Connection, message: i64, text: &str) {
    conn.execute("INSERT INTO attachments (message_id, name) VALUES (?1, 'list.pdf')", [message]).unwrap();
    conn.execute("INSERT INTO file_text (attachment_id, text) VALUES (?1, ?2)", params![conn.last_insert_rowid(), text]).unwrap();
}

pub(crate) fn local(id: &str) -> Choice {
    Choice::Local { id: id.into() }
}

pub(crate) fn server(address: &str, key: &str) -> Choice {
    Choice::Server { address: address.into(), model: "vec-1".into(), key: Some(key.into()), agreed: true }
}

/// Choose a model and index all mail with it.
pub(crate) async fn index(state: &AppState, choice: Choice) {
    choose(state, choice).await.unwrap();
    run_out(state).await;
}

/// What a server for vectors was sent: the head and the body of each request, in order.
#[derive(Clone, Default)]
pub(crate) struct Got(Arc<Mutex<Vec<(String, Value)>>>);

impl Got {
    pub(crate) fn heads(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().map(|one| one.0.clone()).collect()
    }

    /// The texts of each request.
    pub(crate) fn requests(&self) -> Vec<Vec<String>> {
        let texts = |body: &Value| serde_json::from_value(body["input"].clone()).unwrap();
        self.0.lock().unwrap().iter().map(|one| texts(&one.1)).collect()
    }

    pub(crate) fn texts(&self) -> Vec<String> {
        self.requests().concat()
    }

    pub(crate) fn bodies(&self) -> Vec<Value> {
        self.0.lock().unwrap().iter().map(|one| one.1.clone()).collect()
    }
}

/// `answer` is asked with the number of the request, from 0, and its texts, and returns the status
/// line, further headers and the body.
pub(crate) async fn listen(answer: impl Fn(usize, &[String]) -> (String, String) + Send + Sync + 'static) -> (String, Got) {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let got = Got::default();
    let kept = got.clone();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(stream.read_u8().await.unwrap());
            }
            let head = String::from_utf8(head).unwrap().to_lowercase();
            let length = head.lines().find_map(|line| line.strip_prefix("content-length: ")).map_or(0, |n| n.parse().unwrap());
            let mut body = vec![0; length];
            stream.read_exact(&mut body).await.unwrap();
            let number = {
                let mut kept = kept.0.lock().unwrap();
                kept.push((head, serde_json::from_slice(&body).unwrap_or_default()));
                kept.len() - 1
            };
            let texts = kept.requests().swap_remove(number);
            let (status, body) = answer(number, &texts);
            let raw = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            let _ = stream.write_all(raw.as_bytes()).await;
        }
    });
    (address, got)
}

/// A server that knows what the made-up models know, and one thing more: every text is a little alike.
pub(crate) async fn knowing() -> (String, Got) {
    listen(|_, texts| ("200 OK".into(), vectors(texts))).await
}

pub(crate) fn vectors(texts: &[String]) -> String {
    let data: Vec<Value> = texts.iter().enumerate().map(|(index, text)| json!({ "index": index, "embedding": vector(text) })).collect();
    json!({ "data": data }).to_string()
}

pub(crate) fn vector(text: &str) -> Vec<f32> {
    let text = text.to_lowercase();
    let count = |words: &[&str]| words.iter().map(|word| text.matches(word).count()).sum::<usize>() as f32;
    let mut vector = vec![0.0; 256];
    (vector[0], vector[1], vector[255]) = (count(&["cat", "kitten"]), count(&["tax"]), 0.1);
    vector
}

/// Index what is left.
pub(crate) async fn finish(state: &AppState) {
    run_out(state).await;
}

/// One batch.
pub(crate) async fn step(state: &AppState) {
    assert!(super::index::one_step(state).await);
}
