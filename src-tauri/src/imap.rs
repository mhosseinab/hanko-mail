//! Talking to an IMAP server: connecting, listing folders, fetching.

use std::fmt::Debug;
use std::net::SocketAddr;
use std::time::Duration;

use async_imap::error::Error as ImapError;
use async_imap::types::{Fetch, Flag, NameAttribute};
use futures::TryStreamExt;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;

use crate::error::{Error, Result};
use crate::model::{ImapSettings, Secret, Security};

/// Either a plain or a TLS connection, behind one type.
pub trait IoStream: AsyncRead + AsyncWrite + Unpin + Send + Debug {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + Debug> IoStream for T {}

pub type Session = async_imap::Session<Box<dyn IoStream>>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

pub(crate) async fn tls(
    host: &str,
    tcp: impl IoStream + 'static,
    trusted: Option<&str>,
) -> Result<Box<dyn IoStream>> {
    Ok(Box::new(crate::certificate::tls(host, tcp, trusted).await?))
}

struct XOAuth2(String);

impl async_imap::Authenticator for XOAuth2 {
    type Response = String;
    fn process(&mut self, _challenge: &[u8]) -> String {
        // A second challenge reports an error and needs an empty response.
        std::mem::take(&mut self.0)
    }
}

/// A server name that could not be looked up. A wrong name and a computer with no working
/// resolver fail alike, so point at both rather than blaming the setting.
fn unresolvable(host: &str) -> Error {
    Error(format!("{} could not be looked up. Check the incoming server in Settings, Accounts, and that this computer is online.", host.trim()))
}

/// Keep the resolver's ordering and fallbacks without resolving the host again.
async fn connect_resolved(host: &str, addresses: &[SocketAddr]) -> Result<TcpStream> {
    if addresses.is_empty() {
        return Err(unresolvable(host));
    }
    Ok(TcpStream::connect(addresses).await?)
}

async fn open(
    settings: &ImapSettings,
) -> std::result::Result<async_imap::Client<Box<dyn IoStream>>, LoginFailure> {
    settings.check_security().map_err(LoginFailure::Other)?;
    let host = settings.host.as_str();
    let addresses: Vec<_> = tokio::net::lookup_host((host, settings.port))
        .await.map_err(|_| LoginFailure::LookupFailed(unresolvable(host)))?.collect();
    // Fails instead of hanging when the connection dies quietly (see network.rs).
    let tcp = match connect_resolved(host, &addresses).await {
        Ok(tcp) => crate::network::Watched::new(tcp),
        Err(error) if addresses.is_empty() => return Err(LoginFailure::LookupFailed(error)),
        Err(_) => return Err(LoginFailure::Interrupted),
    };
    let trusted = settings.trusted_certificate.as_deref();
    use std::io::ErrorKind::*;
    let tls_error = |e: std::io::Error| match e.kind() {
        ConnectionAborted | ConnectionReset | BrokenPipe | UnexpectedEof | TimedOut => LoginFailure::Interrupted,
        _ => LoginFailure::Other(settings.explain_certificate_error(e.to_string())),
    };
    let stream: Box<dyn IoStream> = match settings.security {
        Security::Tls => Box::new(crate::certificate::tls(host, tcp, trusted).await.map_err(tls_error)?),
        Security::Starttls | Security::None => Box::new(tcp),
    };
    let mut client = async_imap::Client::new(stream);
    client.read_response().await
        .map_err(|_| LoginFailure::Interrupted)?
        .ok_or(LoginFailure::Interrupted)?;
    if settings.security == Security::Starttls {
        client.run_command_and_check_ok("STARTTLS", None).await?;
        let secure = crate::certificate::tls(host, client.into_inner(), trusted).await.map_err(tls_error)?;
        client = async_imap::Client::new(Box::new(secure));
    }
    Ok(client)
}

pub(crate) enum LoginFailure {
    TokenRefused,
    Interrupted,
    LookupFailed(Error),
    InboxTimeout,
    NoMailbox,
    Other(Error),
}

impl From<LoginFailure> for Error {
    fn from(failure: LoginFailure) -> Self {
        match failure {
            LoginFailure::TokenRefused => Error("The mail server could not verify access to the inbox. Check that IMAP is enabled and try again.".into()),
            LoginFailure::Interrupted => Error("The connection to the mail server was lost during sign-in.".into()),
            LoginFailure::InboxTimeout => Error("Checking access to the inbox timed out. Try again.".into()),
            LoginFailure::NoMailbox => Error("The server authenticated the user but is not connected to a mailbox.".into()),
            LoginFailure::LookupFailed(error) | LoginFailure::Other(error) => error,
        }
    }
}

impl From<ImapError> for LoginFailure {
    fn from(error: ImapError) -> Self {
        match error {
            ImapError::Io(_) | ImapError::ConnectionLost => LoginFailure::Interrupted,
            _ => LoginFailure::Other(Error("The mail server could not complete sign-in. Try again later.".into())),
        }
    }
}

/// A NO can also mean the server is busy. Its response code takes precedence
/// over generic wording such as "Authentication failed".
fn credentials_refused(reply: &str) -> bool {
    let reply = reply.to_ascii_lowercase();
    if ["[unavailable]", "[serverbug]", "[limit]", "[inuse]", "temporar", "try again later"]
        .iter().any(|reason| reply.contains(reason))
    {
        return false;
    }
    ["authenticationfailed", "authenticate failed", "authentication failed",
        "login failed", "login incorrect", "invalid credentials", "invalid password", "invalid username or password"]
        .iter().any(|reason| reply.contains(reason))
}

fn login_failure(error: ImapError, secret: &Secret) -> LoginFailure {
    match error {
        ImapError::No(reply) if credentials_refused(&reply) => match secret {
            Secret::Password(_) => LoginFailure::Other(Error("The server did not accept the sign-in.".into())),
            Secret::OAuthToken(_) => LoginFailure::TokenRefused,
        },
        _ => error.into(),
    }
}

pub(crate) async fn connect_once(
    settings: &ImapSettings,
    secret: &Secret,
) -> std::result::Result<Session, LoginFailure> {
    let attempt = async {
        let client = open(settings).await?;
        let user = &settings.username;
        match secret {
            Secret::Password(password) => client.login(user, password).await,
            Secret::OAuthToken(token) => client.authenticate("XOAUTH2", XOAuth2(crate::oauth::xoauth2(user, token))).await,
        }.map_err(|(e, _)| login_failure(e, secret))
    };
    tokio::time::timeout(CONNECT_TIMEOUT, attempt).await
        .map_err(|_| LoginFailure::Interrupted)?
}

/// Connect and sign in with a password.
pub async fn connect(settings: &ImapSettings, password: &str) -> Result<Session> {
    connect_with(settings, &Secret::Password(password.to_string())).await
}

pub async fn connect_with(settings: &ImapSettings, secret: &Secret) -> Result<Session> {
    retry_login(secret, || connect_once(settings, secret)).await.map_err(Error::from)
}

/// One retry with the same fresh token, including any mailbox check in the attempt.
pub(crate) async fn retry_login<F>(
    secret: &Secret,
    attempt: impl Fn() -> F,
) -> std::result::Result<Session, LoginFailure>
where
    F: std::future::Future<Output = std::result::Result<Session, LoginFailure>>,
{
    use LoginFailure::*;
    match attempt().await {
        Err(TokenRefused | Interrupted | LookupFailed(_) | InboxTimeout) if matches!(secret, Secret::OAuthToken(_)) => {
            tokio::time::sleep(Duration::from_secs(1)).await;
            attempt().await
        }
        result => result,
    }
}

#[derive(Debug, PartialEq)]
pub struct RemoteFolder {
    pub path: String,
    pub name: String,
    pub role: &'static str,
}

fn role_from_name(name: &str) -> &'static str {
    match name.to_ascii_lowercase().as_str() {
        "inbox" => "inbox",
        "drafts" | "draft" => "drafts",
        "sent" | "sent items" | "sent mail" | "sent messages" => "sent",
        "trash" | "deleted items" | "deleted messages" | "bin" => "trash",
        "junk" | "spam" | "junk email" | "junk e-mail" | "bulk mail" => "junk",
        "archive" | "archives" => "archive",
        _ => "custom",
    }
}

/// Folder names travel in IMAP's "modified UTF-7": "Messages envoy&AOk-s" is "Messages envoyés".
/// The encoded form stays the folder's path; this is only for showing it.
pub fn decode_folder_name(encoded: &str) -> String {
    use base64::Engine;
    let mut out = String::new();
    let mut rest = encoded;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('-') else {
            out.push_str(&rest[start..]); // not valid encoding: show it as it is
            return out;
        };
        let code = &after[..end];
        if code.is_empty() {
            out.push('&');
        } else {
            let bytes = base64::engine::general_purpose::STANDARD_NO_PAD
                .decode(code.replace(',', "/"))
                .unwrap_or_default();
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect();
            match String::from_utf16(&units) {
                Ok(text) if !text.is_empty() => out.push_str(&text),
                _ => out.push_str(&rest[start..start + end + 2]),
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// All selectable folders, with the role each plays.
pub async fn list_folders(session: &mut Session) -> Result<Vec<RemoteFolder>> {
    use async_imap::imap_proto::{MailboxDatum, Response, Status};
    let tag = session.run_command(r#"LIST "" "*""#).await?;
    let mut out = Vec::new();
    let mut all = None;
    while let Some(answer) = session.read_response().await? {
        match answer.parsed() {
            Response::MailboxData(MailboxDatum::List { name_attributes, delimiter, name }) => {
                if name_attributes.contains(&NameAttribute::All) { all = Some(name.to_string()); }
                if let Some(folder) = selectable_folder(name, delimiter.as_deref(), name_attributes) {
                    out.push(folder);
                }
            }
            Response::Done { tag: done, status, .. } if *done == tag => {
                if *status != Status::Ok || !out.iter().any(|f| f.path.eq_ignore_ascii_case("INBOX")) {
                    return Err("The mail server did not return a complete folder list.".into());
                }
                name_unmarked_roles(&mut out);
                add_all_mail(&mut out, all.as_deref());
                return Ok(out);
            }
            _ => {}
        }
    }
    Err("The connection to the mail server was lost.".into())
}

mod snapshot;
pub(crate) use snapshot::search_all;
fn add_all_mail(out: &mut Vec<RemoteFolder>, all: Option<&str>) {
    if let Some(path) = all.filter(|_| out.iter().all(|f| f.role != "archive")) {
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        out.push(RemoteFolder { path: path.into(), name, role: "all" });
    }
}

/// One LIST entry as a folder, or `None` when it is not a place to read mail.
fn selectable_folder(
    path: &str,
    delimiter: Option<&str>,
    attrs: &[NameAttribute],
) -> Option<RemoteFolder> {
    // Skip folders that cannot hold mail, and virtual views of mail that lives
    // elsewhere (Gmail's "All Mail" and "Starred"), which would show everything twice.
    if attrs.iter().any(|a| {
        matches!(
            a,
            NameAttribute::NoSelect | NameAttribute::All | NameAttribute::Flagged
        )
    }) {
        return None;
    }
    if path.ends_with("/Important") && path.starts_with("[G") {
        return None;
    }
    let path = path.to_string();
    let leaf = match delimiter {
        Some(d) if !d.is_empty() => path.rsplit(d).next().unwrap_or(&path),
        _ => path.as_str(),
    };
    let by_attribute = attrs.iter().find_map(|a| match a {
        NameAttribute::Sent => Some("sent"),
        NameAttribute::Drafts => Some("drafts"),
        NameAttribute::Trash => Some("trash"),
        NameAttribute::Junk => Some("junk"),
        NameAttribute::Archive => Some("archive"),
        _ => None,
    });
    let role = if path.eq_ignore_ascii_case("INBOX") {
        "inbox"
    } else {
        by_attribute.unwrap_or("")
    };
    let name = if role == "inbox" {
        "Inbox".to_string()
    } else {
        decode_folder_name(leaf)
    };
    Some(RemoteFolder { path, name, role })
}

/// Folders the server did not mark get a role from their name, but only a role no
/// other folder has: next to Gmail's "Brouillons", a label called "Drafts" is just a label.
fn name_unmarked_roles(out: &mut [RemoteFolder]) {
    for i in 0..out.len() {
        if out[i].role.is_empty() {
            let guess = role_from_name(&out[i].name);
            out[i].role = if guess != "custom" && out.iter().any(|f| f.role == guess) {
                "custom"
            } else {
                guess
            };
        }
    }
}

/// (unread, flagged) from a fetch result.
pub fn flags_of(fetch: &Fetch) -> (bool, bool) {
    let mut seen = false;
    let mut flagged = false;
    for flag in fetch.flags() {
        match flag {
            Flag::Seen => seen = true,
            Flag::Flagged => flagged = true,
            _ => {}
        }
    }
    (!seen, flagged)
}

/// Comma-separated UID set for a command.
pub fn uid_set(uids: &[u32]) -> String {
    uids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

pub async fn fetch(session: &mut Session, uids: &str, query: &str) -> Result<Vec<Fetch>> {
    Ok(session.uid_fetch(uids, query).await?.try_collect().await?)
}

/// What the server answered when asked for one message.
pub enum Fetched {
    Message(Vec<u8>),
    /// It has no such message.
    Gone,
    /// It said no, with these words.
    Refused(String),
}

/// One whole message of the selected folder, left as unread as it is. `fetch` does not tell a
/// refusal from a message that is gone; a server that asks to be left alone must be heard here.
pub async fn fetch_message(session: &mut Session, uid: u32) -> Result<Fetched> {
    use async_imap::imap_proto::{AttributeValue, Response, Status};
    let tag = session.run_command(format!("UID FETCH {uid} (UID BODY.PEEK[])")).await?;
    let mut message = None;
    while let Some(response) = session.read_response().await? {
        match response.parsed() {
            Response::Fetch(_, values) if values.contains(&AttributeValue::Uid(uid)) => {
                message = values.iter().find_map(|value| match value {
                    AttributeValue::BodySection { data: Some(data), .. } => Some(data.to_vec()),
                    _ => None,
                }).or(message);
            }
            Response::Done { tag: done, status, code, information } if *done == tag => {
                return Ok(match (status, message) {
                    (Status::Ok, Some(message)) => Fetched::Message(message),
                    (Status::Ok, None) => Fetched::Gone,
                    _ => Fetched::Refused(format!("{code:?} {}", information.as_deref().unwrap_or_default())),
                });
            }
            _ => {}
        }
    }
    Err("The connection to the mail server was lost.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imap_recovery_sends_the_token_only_once_per_handshake() {
        use async_imap::Authenticator;
        let mut auth = XOAuth2("example".into());
        assert!(!auth.process(b"").is_empty());
        assert!(auth.process(br#"{"status":"401"}"#).is_empty());
    }

    #[test]
    fn lists_only_folders_that_hold_mail_with_their_roles() {
        let pick = |path: &str, delimiter, attrs: &[NameAttribute]| {
            selectable_folder(path, delimiter, attrs)
        };
        assert_eq!(
            pick("Archive/Old", Some("/"), &[NameAttribute::NoSelect]),
            None
        );
        assert_eq!(
            pick("[Gmail]/All Mail", Some("/"), &[NameAttribute::All]),
            None
        );
        assert_eq!(pick("[Gmail]/Important", Some("/"), &[]), None);
        assert_eq!(
            pick("inbox", None, &[]),
            Some(RemoteFolder {
                path: "inbox".into(),
                name: "Inbox".into(),
                role: "inbox"
            })
        );
        assert_eq!(
            pick("[Gmail]/Sent Mail", Some("/"), &[NameAttribute::Sent]),
            Some(RemoteFolder {
                path: "[Gmail]/Sent Mail".into(),
                name: "Sent Mail".into(),
                role: "sent"
            })
        );
        assert_eq!(
            pick("Work.Plans", Some("."), &[]),
            Some(RemoteFolder {
                path: "Work.Plans".into(),
                name: "Plans".into(),
                role: ""
            })
        );
    }

    #[test]
    fn a_role_taken_by_a_marked_folder_is_not_guessed_again() {
        let folder = |path: &str, role| RemoteFolder {
            path: path.into(),
            name: path.into(),
            role,
        };
        let mut out = vec![
            folder("Brouillons", "drafts"),
            folder("Drafts", ""),
            folder("Sent", ""),
        ];
        name_unmarked_roles(&mut out);
        let roles: Vec<_> = out.iter().map(|f| f.role).collect();
        assert_eq!(roles, ["drafts", "custom", "sent"]);
    }

    #[test]
    fn guesses_roles_from_common_names() {
        assert_eq!(role_from_name("Sent Items"), "sent");
        assert_eq!(role_from_name("Spam"), "junk");
        assert_eq!(role_from_name("Deleted Messages"), "trash");
        assert_eq!(role_from_name("Invoices"), "custom");
    }

    #[test]
    fn decodes_folder_names() {
        assert_eq!(
            decode_folder_name("Messages envoy&AOk-s"),
            "Messages envoyés"
        );
        assert_eq!(decode_folder_name("Entw&APw-rfe"), "Entwürfe");
        assert_eq!(decode_folder_name("R&AOk-ception &- Co"), "Réception & Co");
        assert_eq!(decode_folder_name("&ZeVnLIqe-"), "日本語");
        assert_eq!(decode_folder_name("Plain"), "Plain");
        assert_eq!(decode_folder_name("A & B"), "A & B");
    }

    #[test]
    fn formats_uid_sets() {
        assert_eq!(uid_set(&[3, 1, 20]), "3,1,20");
    }

    #[test]
    fn gmails_all_mail_is_the_archive_only_without_an_archive_folder() {
        let folder = |path: &str, name: &str, role| RemoteFolder { path: path.into(), name: name.into(), role };
        let mut out = vec![folder("INBOX", "Inbox", "inbox")];
        add_all_mail(&mut out, Some("[Gmail]/Alle Nachrichten"));
        assert_eq!(out[1], folder("[Gmail]/Alle Nachrichten", "Alle Nachrichten", "all"));
        let mut out = vec![folder("Archive", "Archive", "archive")];
        add_all_mail(&mut out, Some("[Gmail]/All Mail"));
        assert_eq!(out.len(), 1);
    }
}

#[cfg(test)]
mod address_tests {
    use super::*;

    #[tokio::test]
    async fn uses_the_resolved_addresses_without_looking_up_the_name_again() {
        let local = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = local.local_addr().unwrap();
        let host = "mail.invalid";
        let stream = connect_resolved(host, &[address]).await.unwrap();
        assert_eq!(stream.peer_addr().unwrap(), address);
        assert!(connect_resolved(host, &[]).await.unwrap_err().0.contains("mail.invalid could not be looked up"));
    }
}
