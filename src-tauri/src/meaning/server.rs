//! The user's own server for vectors (`POST {address}/embeddings`). Only `Hidden` texts can be
//! sent, and those come from `allow_passages` and `allow_question` alone: they check that the user
//! agreed to this server, and hide personal details.

use std::sync::Arc;
use std::time::Duration;

use rusqlite::Connection;
use serde::Deserialize;

use super::text::{add_people, Piece};
use super::vector::pack;
use super::{may_run, SERVER};
use crate::ai::endpoint;
use crate::db::{self, MeaningIndex};
use crate::error::{Error, Result};
use crate::guard::Mask;
use crate::settings;
use crate::state::AppState;

/// More than 64 texts of 4,096 numbers take.
const MOST_BYTES: usize = 32 << 20;
/// How long a vector may be.
const LENGTHS: std::ops::RangeInclusive<usize> = 256..=4096;
/// How often a request is made before indexing is paused.
const TRIES: u32 = 5;

/// Why there are no vectors, in a sentence for the user. It never holds the key, the address, the
/// text, or words of the server, which could repeat any of them.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Failed {
    /// It may work later.
    Later(String),
    /// Nothing helps until the user changes something.
    For(String),
}

impl Failed {
    pub(super) fn sentence(&self) -> &str {
        match self {
            Failed::Later(why) | Failed::For(why) => why,
        }
    }
}

impl From<Error> for Failed {
    fn from(error: Error) -> Self {
        Failed::For(error.0)
    }
}

/// Where the vectors come from.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Server {
    pub(super) address: String,
    pub(super) model: String,
}

/// Texts that may go to a server, before their personal details are hidden.
pub(super) struct Allowed {
    /// The index they are for.
    index: i64,
    server: Server,
    texts: Vec<String>,
    mask: Mask,
    files: bool,
    questions: i64,
}

/// Texts as they leave this computer.
pub(super) struct Hidden {
    index: i64,
    server: Server,
    texts: Vec<String>,
    /// True when the text of an attached file is among them.
    files: bool,
    questions: i64,
}

/// An address as it is kept and agreed to. It must be https, except on this computer, and hold
/// neither a password nor a question mark, behind which keys are put.
pub(super) fn address(entered: &str) -> Result<String> {
    let address = entered.trim().trim_end_matches('/');
    endpoint(address)?;
    let url = reqwest::Url::parse(address)?;
    if !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() {
        return Err("Enter the server's address without a user name, a password or anything after a question mark.".into());
    }
    Ok(address.to_string())
}

/// The server's name, as shown to the user.
pub(super) fn host(address: &str) -> String {
    reqwest::Url::parse(address).ok().and_then(|url| url.host_str().map(str::to_string)).unwrap_or_default()
}

/// True for a server on this computer.
pub(super) fn is_here(address: &str) -> bool {
    matches!(host(address).as_str(), "localhost" | "127.0.0.1" | "[::1]")
}

/// How many texts go into one request.
pub(super) fn texts_at_once(address: &str) -> usize {
    // Alibaba Cloud takes ten.
    if host(address).ends_with("aliyuncs.com") { 10 } else { 64 }
}

/// Whether the text of attached files goes into this index. To a server only when the user wants the
/// AI to read it, and has agreed to send it there.
pub(super) fn files_allowed(conn: &Connection, index: &MeaningIndex) -> Result<bool> {
    Ok(index.model != SERVER || (settings::ai_files_on(conn)? && index.files_agreed))
}

/// The server of an index, when texts may go there.
fn agreed(conn: &Connection, index: &MeaningIndex) -> Result<Server> {
    if !db::meaning_on(conn)? || !may_run(conn)? {
        return Err("Search by meaning is off.".into());
    }
    if index.agreed.is_empty() || index.agreed != index.address {
        return Err("You have not agreed to this server yet.".into());
    }
    Ok(Server { address: index.address.clone(), model: index.server_model.clone() })
}

/// Passages that the rules of `text::pieces` let through, for the server of this index.
pub(super) fn allow_passages(conn: &Connection, index: &MeaningIndex, pieces: &[Piece]) -> Result<Allowed> {
    let server = agreed(conn, index)?;
    let files = pieces.iter().any(|piece| piece.file.is_some());
    if files && !files_allowed(conn, index)? {
        return Err("You have not agreed to send attached files to this server.".into());
    }
    let mut mask = Mask::default();
    mask.add_names(db::known_names(conn)?);
    let mut messages: Vec<i64> = pieces.iter().map(|piece| piece.message).collect();
    messages.dedup();
    for message in messages {
        add_people(conn, &mut mask, message)?;
    }
    let texts = pieces.iter().map(|piece| piece.text.clone()).collect();
    Ok(Allowed { index: index.id, server, texts, mask, files, questions: 0 })
}

/// A question of the user, for the server of this index.
pub(super) fn allow_question(conn: &Connection, index: &MeaningIndex, question: &str) -> Result<Allowed> {
    let server = agreed(conn, index)?;
    let mut mask = Mask::default();
    mask.add_names(db::known_names(conn)?);
    Ok(Allowed { index: index.id, server, texts: vec![question.to_string()], mask, files: false, questions: 1 })
}

impl Allowed {
    /// With personal details hidden. Takes a moment for many texts, so it needs no connection.
    pub(super) fn hide(mut self) -> Hidden {
        // A zero byte keeps the texts apart: the names are gathered once instead of for each text.
        let joined = self.texts.iter().map(|text| text.replace('\0', " ")).collect::<Vec<_>>().join("\0");
        let texts = self.mask.hide(&joined).split('\0').map(str::to_string).collect();
        Hidden { index: self.index, server: self.server, texts, files: self.files, questions: self.questions }
    }
}

impl Hidden {
    /// Their vectors, in order. While the server is busy or away it is asked again, after longer and
    /// longer pauses; a question is asked once, since somebody waits for it.
    pub(super) async fn send(self, state: &AppState) -> std::result::Result<Vec<Vec<i8>>, Failed> {
        let hidden = Arc::new(self);
        let key = state.meaning.key(&hidden.server.address).await?;
        let (tries, patience) = if hidden.questions > 0 { (1, 15) } else { (TRIES, 60) };
        let mut pause = state.meaning.pause;
        let mut attempt = 1;
        loop {
            let leaving = hidden.clone();
            state.write(move |conn| leaving.may_leave(conn, attempt == 1)).await?;
            match post(&hidden.server, &key, &hidden.texts, Duration::from_secs(patience)).await {
                Err(Failed::Later(_)) if attempt < tries => tokio::time::sleep(pause).await,
                done => return done,
            }
            attempt += 1;
            pause *= 3;
        }
    }

    /// Check the consent once more, since time has passed, and put these texts in the list of
    /// requests before they leave: how many, not what they say.
    fn may_leave(&self, conn: &Connection, list: bool) -> Result<()> {
        let index = db::meaning_indexes(conn)?.into_iter().find(|index| index.id == self.index);
        let index = index.ok_or("This server is no longer used.")?;
        if agreed(conn, &index)? != self.server || (self.files && !files_allowed(conn, &index)?) {
            return Err("You have not agreed to this server yet.".into());
        }
        if !list {
            return Ok(());
        }
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        let passages = self.texts.len() as i64 - self.questions;
        db::count_meaning_sent(conn, crate::now(), &day, &host(&self.server.address), &self.server.model, passages, self.questions)
    }
}

/// Whether a server answers with vectors, and how long they are. Nothing of the user is sent but
/// the key they entered for it.
pub(super) async fn test(server: &Server, key: &str) -> Result<i64> {
    if key.trim().is_empty() && !is_here(&server.address) {
        return Err("Enter the key for this server.".into());
    }
    let text = ["The harbour is closed on Monday.".to_string()];
    match post(server, key, &text, Duration::from_secs(60)).await {
        Ok(vectors) => Ok(vectors[0].len() as i64),
        Err(failed) => Err(Error(failed.sentence().into())),
    }
}

async fn post(server: &Server, key: &str, texts: &[String], patience: Duration) -> std::result::Result<Vec<Vec<i8>>, Failed> {
    let host = host(&server.address);
    let url = format!("{}/embeddings", address(&server.address)?);
    let client = reqwest::Client::builder()
        .timeout(patience)
        .user_agent("HankoMail")
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| Failed::For("The request could not be made.".into()))?;
    let mut request = client.post(url).json(&serde_json::json!({ "model": server.model, "input": texts, "encoding_format": "float" }));
    if !key.trim().is_empty() {
        request = request.bearer_auth(key.trim());
    }
    // What went wrong names the address, so it is not passed on.
    let away = || Failed::Later(format!("{host} could not be reached."));
    let mut response = request.send().await.map_err(|_| away())?;
    match response.status().as_u16() {
        200..=299 => {}
        401 | 403 => return Err(Failed::For(format!("{host} refused the key."))),
        402 => return Err(Failed::For(format!("{host} says that the account has no credit left."))),
        404 => return Err(Failed::For(format!("{host} does not know this address or this model."))),
        408 | 429 => return Err(Failed::Later(format!("{host} asks to wait."))),
        500..=599 => return Err(Failed::Later(format!("{host} has a problem."))),
        status => return Err(Failed::For(format!("{host} refused the request ({status})."))),
    }
    let mut body = Vec::new();
    while let Some(bytes) = response.chunk().await.map_err(|_| away())? {
        body.extend_from_slice(&bytes);
        if body.len() > MOST_BYTES {
            break;
        }
    }
    vectors(&body, texts.len()).ok_or_else(|| Failed::For(format!("{host} did not answer with a vector for each text.")))
}

#[derive(Deserialize)]
struct Answer {
    data: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    index: usize,
    embedding: Vec<f32>,
}

/// The vectors of an answer in the order of the texts. None unless there is one for each, all of
/// one length, and every number is one.
fn vectors(body: &[u8], count: usize) -> Option<Vec<Vec<i8>>> {
    let mut entries = serde_json::from_slice::<Answer>(body).ok()?.data;
    entries.sort_by_key(|entry| entry.index);
    let length = entries.first()?.embedding.len();
    let right = |(at, entry): (usize, &Entry)| {
        entry.index == at
            && entry.embedding.len() == length
            && entry.embedding.iter().all(|n| n.is_finite())
            && entry.embedding.iter().any(|n| *n != 0.0)
    };
    let complete = entries.len() == count && LENGTHS.contains(&length) && entries.iter().enumerate().all(right);
    complete.then(|| entries.iter().map(|entry| pack(&entry.embedding)).collect())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::meaning::trial::{self, listen, vector, Got};

    fn piece(message: i64, text: &str) -> Piece {
        Piece { message, file: None, start: 0, end: text.len(), text: text.into() }
    }

    /// An index of this server that the user agreed to, switched on.
    fn agree(state: &AppState, address: &str) -> MeaningIndex {
        let conn = state.conn();
        let index = MeaningIndex { model: SERVER.into(), address: address.into(), agreed: address.into(), server_model: "vec-1".into(), ..Default::default() };
        let id = db::add_meaning_index(&conn, &index).unwrap();
        db::set_meaning_on(&conn, true).unwrap();
        MeaningIndex { id, ..index }
    }

    async fn answered(name: &str, key: &str, answer: impl Fn(usize, &[String]) -> (String, String) + Send + Sync + 'static) -> (std::result::Result<Vec<Vec<i8>>, Failed>, Got, AppState) {
        let (address, got) = listen(answer).await;
        let state = trial::state(trial::mailbox(&[(1, "cat")]), name);
        let index = agree(&state, &address);
        state.meaning.keep_key(&address, key).await.unwrap();
        let hidden = allow_passages(&state.conn(), &index, &[piece(1, "cat"), piece(1, "tax")]).unwrap().hide();
        (hidden.send(&state).await, got, state)
    }

    fn entry(index: usize, embedding: Vec<f32>) -> serde_json::Value {
        json!({ "index": index, "embedding": embedding })
    }

    #[test]
    fn an_address_is_https_unless_it_is_this_computer_and_holds_no_secret() {
        for good in ["https://vectors.example/v1", " https://vectors.example/v1/ ", "http://127.0.0.1:8080/v1", "http://localhost/v1"] {
            assert_eq!(address(good).unwrap(), good.trim().trim_end_matches('/'));
        }
        for bad in ["http://vectors.example/v1", "http://127.0.0.1.example/v1", "ftp://vectors.example", "vectors.example", "", "https://me:secret@vectors.example/v1", "https://vectors.example/v1?key=secret", "https://vectors.example/v1#secret"] {
            let refused = address(bad).unwrap_err().0;
            assert!(!refused.contains("secret"), "{refused}");
        }
    }

    #[test]
    fn alibaba_cloud_gets_ten_texts_at_once() {
        assert_eq!(texts_at_once("https://dashscope-intl.aliyuncs.com/compatible-mode/v1"), 10);
        assert_eq!(texts_at_once("https://vectors.example/v1"), 64);
    }

    #[test]
    fn an_answer_has_one_good_vector_for_each_text_in_any_order() {
        let read = |data: serde_json::Value, count| vectors(json!({ "data": data }).to_string().as_bytes(), count);
        let (cat, tax) = (vector("cat"), vector("tax"));
        let good = read(json!([entry(1, tax.clone()), entry(0, cat.clone())]), 2).unwrap();
        assert_eq!(good, [pack(&cat), pack(&tax)]);
        for (wrong, data) in [
            ("too few", json!([entry(0, cat.clone())])),
            ("too many", json!([entry(0, cat.clone()), entry(1, cat.clone()), entry(2, cat.clone())])),
            ("one twice", json!([entry(0, cat.clone()), entry(0, tax.clone())])),
            ("one for another text", json!([entry(0, cat.clone()), entry(2, tax.clone())])),
            ("two lengths", json!([entry(0, cat.clone()), entry(1, vec![1.0; 300])])),
            ("too short", json!([entry(0, vec![1.0; 2]), entry(1, vec![1.0; 2])])),
            ("too long", json!([entry(0, vec![1.0; 4097]), entry(1, vec![1.0; 4097])])),
            ("nothing in it", json!([entry(0, cat.clone()), entry(1, vec![0.0; 256])])),
            ("no numbers", json!([entry(0, cat.clone()), { "index": 1, "embedding": "AAAA" }])),
        ] {
            assert_eq!(read(data, 2), None, "{wrong}");
        }
        let filled = |number: &str| format!("{{\"data\":[{{\"index\":0,\"embedding\":[{}{number}]}}]}}", "1,".repeat(255));
        assert!(vectors(filled("1").as_bytes(), 1).is_some());
        for number in ["NaN", "1e999", "1e39", "null"] {
            assert_eq!(vectors(filled(number).as_bytes(), 1), None, "{number}");
        }
    }

    #[tokio::test]
    async fn nothing_goes_to_a_server_before_the_user_agreed_to_that_very_address() {
        let (address, got) = trial::knowing().await;
        let state = trial::state(trial::mailbox(&[(1, "cat")]), "unagreed");
        let index = agree(&state, &address);
        let refused = |index: &MeaningIndex| {
            let conn = state.conn();
            allow_passages(&conn, index, &[piece(1, "cat")]).is_err() && allow_question(&conn, index, "cat?").is_err()
        };
        assert!(!refused(&index));
        assert!(refused(&MeaningIndex { agreed: String::new(), ..index.clone() }));
        assert!(refused(&MeaningIndex { address: format!("{address}/other"), ..index.clone() }));
        // Agreed when the texts were gathered, but no longer when they would leave.
        let set = |what: &str| state.conn().execute(what, []).unwrap();
        for (change, back) in [
            ("UPDATE meaning_indexes SET agreed = ''", format!("UPDATE meaning_indexes SET agreed = '{address}'")),
            ("UPDATE meaning SET is_on = 0", "UPDATE meaning SET is_on = 1".into()),
            ("INSERT OR REPLACE INTO settings (key, value) VALUES ('ai_ask', 'off')", "DELETE FROM settings WHERE key = 'ai_ask'".into()),
            ("UPDATE settings SET value = '' WHERE key = 'ai_consent'", "UPDATE settings SET value = 'yes' WHERE key = 'ai_consent'".into()),
        ] {
            let hidden = allow_passages(&state.conn(), &index, &[piece(1, "cat")]).unwrap().hide();
            set(change);
            assert!(hidden.send(&state).await.is_err(), "{change}");
            assert!(refused(&MeaningIndex { agreed: if change.contains("agreed") { String::new() } else { address.clone() }, ..index.clone() }), "{change}");
            set(&back);
        }
        assert!(got.heads().is_empty());
        assert!(db::ai_requests(&state.conn(), 9).unwrap().is_empty());
    }

    #[tokio::test]
    async fn personal_details_are_hidden_and_the_list_of_requests_holds_no_text() {
        let (address, got) = trial::knowing().await;
        let state = trial::state(trial::mailbox(&[(1, "cat")]), "masked");
        let index = agree(&state, &address);
        let text = "The kitten is with Omar Haddad, omar@haddad.example, +41 44 668 18 00, IBAN CH93 0076 2011 6238 5295 7.";
        let passages = allow_passages(&state.conn(), &index, &[piece(1, text), piece(1, "A cat for Omar Haddad.")]).unwrap().hide();
        passages.send(&state).await.unwrap();
        let question = allow_question(&state.conn(), &index, "Is omar@haddad.example the owner of the kitten?").unwrap().hide();
        question.send(&state).await.unwrap();
        let sent = got.texts();
        assert_eq!(sent.len(), 3);
        assert!(sent[0].starts_with("The kitten is with [NAME_") && sent[2].contains("[EMAIL_1]"), "{sent:?}");
        for secret in ["Omar", "Haddad", "haddad.example", "668", "CH93", "5295"] {
            assert!(!sent.concat().contains(secret), "{secret} in {sent:?}");
        }
        assert_eq!(got.bodies()[0].as_object().unwrap().keys().collect::<Vec<_>>(), ["encoding_format", "input", "model"]);

        let conn = state.conn();
        let listed = db::ai_requests(&conn, 9).unwrap();
        assert_eq!((listed.len(), listed[0].kind.as_str(), listed[0].result.as_str()), (1, "meaning", "sent"));
        assert_eq!(listed[0].subject, "2 passages · 1 question");
        let kept: String = conn.query_row("SELECT subject || host || reason || model || sent_text FROM ai_requests", [], |r| r.get(0)).unwrap();
        for word in ["kitten", "cat", "owner", "NAME", "EMAIL"] {
            assert!(!kept.contains(word), "{word} in {kept}");
        }
    }

    #[tokio::test]
    async fn the_key_goes_only_to_its_server_and_into_no_error() {
        let (sent, got, _) = answered("key", "sk-secret", |_, texts| ("200 OK".into(), trial::vectors(texts))).await;
        assert_eq!(sent.unwrap(), [pack(&vector("cat")), pack(&vector("tax"))]);
        assert!(got.heads()[0].starts_with("post /v1/embeddings ") && got.heads()[0].contains("authorization: bearer sk-secret"));
        for (status, why) in [("401 Unauthorized", "refused the key."), ("402 Payment Required", "no credit left."), ("404 Not Found", "this model."), ("418 Teapot", "(418)."), ("200 OK", "for each text.")] {
            let (sent, got, _) = answered("refused", "sk-secret", move |_, _| (status.into(), "sk-secret and cat and tax".into())).await;
            let Err(Failed::For(said)) = sent else { panic!("{status}: {sent:?}") };
            assert!(said.ends_with(why) && said.starts_with("127.0.0.1 "), "{said}");
            assert!(!said.contains("sk-") && !said.contains("cat"), "{said}");
            assert_eq!(got.heads().len(), 1, "asking again does not help");
        }
    }

    #[tokio::test]
    async fn a_redirect_is_never_followed() {
        let (elsewhere, reached) = trial::knowing().await;
        for status in ["302 Found", "307 Temporary Redirect", "308 Permanent Redirect"] {
            let to = format!("{status}\r\nLocation: {elsewhere}/embeddings");
            let (sent, got, _) = answered("redirect", "sk-secret", move |_, _| (to.clone(), String::new())).await;
            assert!(matches!(sent, Err(Failed::For(_))), "{sent:?}");
            assert_eq!(got.heads().len(), 1);
            let server = Server { address: elsewhere.clone(), model: "m".into() };
            assert!(is_here(&server.address));
        }
        assert!(reached.heads().is_empty());
    }

    #[tokio::test]
    async fn a_busy_server_is_asked_again_with_pauses_and_then_left_alone() {
        let twice = |n, texts: &[String]| if n < 2 { ("429 Too Many Requests".into(), String::new()) } else { ("200 OK".into(), trial::vectors(texts)) };
        let (sent, got, state) = answered("busy", "", twice).await;
        assert_eq!((sent.unwrap().len(), got.heads().len()), (2, 3));
        assert!(!got.heads()[0].contains("authorization"));
        assert_eq!(db::ai_requests(&state.conn(), 9).unwrap()[0].subject, "2 passages", "the same texts count once");
        let (sent, got, _) = answered("away", "", |_, _| ("503 Service Unavailable".into(), String::new())).await;
        assert_eq!(sent, Err(Failed::Later("127.0.0.1 has a problem.".into())));
        assert_eq!(got.heads().len(), TRIES as usize);
    }

    #[tokio::test]
    async fn the_test_of_a_server_sends_a_made_up_sentence_and_comes_before_consent() {
        let (address, got) = trial::knowing().await;
        let state = trial::state(trial::mailbox(&[(1, "Omar's cat")]), "tested");
        let tested = crate::meaning::test_server(&state, &address, "vec-1", Some("sk-new".into())).await.unwrap();
        assert_eq!(tested.dimensions, 256);
        assert_eq!(got.texts(), ["The harbour is closed on Monday."]);
        assert!(db::meaning_indexes(&state.conn()).unwrap().is_empty() && db::ai_requests(&state.conn(), 9).unwrap().is_empty());
        for (address, key, why) in [("http://vectors.example/v1", "k", "https://"), ("https://vectors.example/v1", "", "Enter the key"), ("https://vectors.example/v1", " ", "Enter the key")] {
            let refused = crate::meaning::test_server(&state, address, "vec-1", Some(key.into())).await.unwrap_err().0;
            assert!(refused.contains(why), "{refused}");
        }
        assert!(crate::meaning::test_server(&state, &address, " ", None).await.is_err());
    }
}
