//! Building outgoing messages and handing them to an SMTP server.

use std::str::FromStr;

use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::{Credentials, Mechanism, DEFAULT_MECHANISMS};
use lettre::transport::smtp::client::AsyncSmtpConnection;
use lettre::transport::smtp::extension::ClientId;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::error::{Error, Result};
use crate::model::{Security, ServerSettings};

pub struct FilePart {
    pub name: String,
    pub mime_type: String,
    pub data: Vec<u8>,
}

#[derive(Default)]
pub struct Outgoing {
    pub from_name: String,
    pub from_address: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub html: String,
    pub in_reply_to: Option<String>,
    pub references: Option<String>,
    pub files: Vec<FilePart>,
    /// Images shown inside the message; `name` is the content id the HTML refers to as `cid:<name>`.
    pub inline: Vec<FilePart>,
    /// Use this Message-ID (without angle brackets) instead of a new one.
    pub message_id: Option<String>,
    /// A draft may still lack recipients or have half-typed ones.
    pub draft: bool,
}

pub struct Built {
    /// The complete message as it goes on the wire and into the Sent folder.
    pub raw: Vec<u8>,
    pub mail_from: String,
    /// Every address the message is delivered to (To, Cc and Bcc).
    pub recipients: Vec<String>,
}

/// Split a field like "Ann <a@x.org>, b@y.org; c@z.org" into mailboxes.
pub fn parse_recipients(field: &str) -> Result<Vec<Mailbox>> {
    field
        .split([',', ';'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            Mailbox::from_str(part)
                .map_err(|_| Error(format!("\"{part}\" is not a valid email address.")))
        })
        .collect()
}

/// A plain-text version of composer HTML, for mail clients that do not show HTML.
pub fn plain_from_html(html: &str) -> String {
    mail_parser::decoders::html::html_to_text(html)
        .trim()
        .to_string()
}

pub fn build(o: &Outgoing) -> Result<Built> {
    let to = recipients_of(o, &o.to)?;
    let cc = recipients_of(o, &o.cc)?;
    let bcc = recipients_of(o, &o.bcc)?;
    if !o.draft && to.is_empty() && cc.is_empty() && bcc.is_empty() {
        return Err(Error("Add at least one recipient.".into()));
    }
    let builder = headers_of(o, &to, &cc, &bcc)?;
    let body = body_of(o)?;
    let message = if o.files.is_empty() {
        builder.multipart(body)?
    } else {
        let mut mixed = MultiPart::mixed().multipart(body);
        for f in &o.files {
            let kind = ContentType::parse(&f.mime_type)
                .unwrap_or(ContentType::parse("application/octet-stream")?);
            mixed = mixed.singlepart(Attachment::new(f.name.clone()).body(f.data.clone(), kind));
        }
        builder.multipart(mixed)?
    };
    let recipients = to
        .iter()
        .chain(&cc)
        .chain(&bcc)
        .map(|m| m.email.to_string())
        .collect();
    // lettre leaves the Bcc header out of the formatted message.
    Ok(Built {
        raw: message.formatted(),
        mail_from: o.from_address.clone(),
        recipients,
    })
}

fn recipients_of(o: &Outgoing, field: &str) -> Result<Vec<Mailbox>> {
    // In a draft, addresses that are not finished yet are simply left out.
    if o.draft {
        Ok(field
            .split([',', ';'])
            .filter_map(|part| Mailbox::from_str(part.trim()).ok())
            .collect())
    } else {
        parse_recipients(field)
    }
}

/// The message with its sender, subject, recipients and threading headers set.
fn headers_of(
    o: &Outgoing,
    to: &[Mailbox],
    cc: &[Mailbox],
    bcc: &[Mailbox],
) -> Result<lettre::message::MessageBuilder> {
    let from_address = Address::from_str(&o.from_address)?;
    let from_name = if o.from_name.is_empty() {
        None
    } else {
        Some(o.from_name.clone())
    };
    let mut builder = Message::builder()
        .from(Mailbox::new(from_name, from_address.clone()))
        .subject(o.subject.as_str());
    if o.draft {
        // A draft is stored, never delivered, so it needs no real recipients.
        builder = builder.envelope(lettre::address::Envelope::new(
            Some(from_address.clone()),
            vec![from_address],
        )?);
    }
    if let Some(id) = o.message_id.as_ref().filter(|s| !s.is_empty()) {
        builder = builder.message_id(Some(format!("<{}>", id.trim_matches(['<', '>']))));
    }
    for m in to {
        builder = builder.to(m.clone());
    }
    for m in cc {
        builder = builder.cc(m.clone());
    }
    for m in bcc {
        builder = builder.bcc(m.clone());
    }
    if let Some(id) = o.in_reply_to.as_ref().filter(|s| !s.is_empty()) {
        builder = builder.in_reply_to(format!("<{}>", id.trim_matches(['<', '>'])));
    }
    if let Some(refs) = o.references.as_ref().filter(|s| !s.is_empty()) {
        let list: Vec<String> = refs
            .split_whitespace()
            .map(|r| format!("<{}>", r.trim_matches(['<', '>'])))
            .collect();
        builder = builder.references(list.join(" "));
    }
    Ok(builder)
}

/// The text and HTML versions, with any signature pictures carried inside the message.
fn body_of(o: &Outgoing) -> Result<MultiPart> {
    Ok(if o.inline.is_empty() {
        MultiPart::alternative_plain_html(plain_from_html(&o.html), o.html.clone())
    } else {
        let mut related = MultiPart::related().singlepart(SinglePart::html(o.html.clone()));
        for image in &o.inline {
            related = related.singlepart(
                Attachment::new_inline(image.name.clone())
                    .body(image.data.clone(), ContentType::parse(&image.mime_type)?),
            );
        }
        MultiPart::alternative()
            .singlepart(SinglePart::plain(plain_from_html(&o.html)))
            .multipart(related)
    })
}

pub use crate::model::Secret;

const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

fn transport(
    settings: &ServerSettings,
    secret: &Secret,
) -> Result<AsyncSmtpTransport<Tokio1Executor>> {
    settings.check_security()?;
    let builder = match settings.security {
        Security::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&settings.host)?,
        Security::Starttls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&settings.host)?,
        Security::None => {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(settings.host.as_str())
        }
    };
    let (credentials, mechanisms) = sign_in(settings, secret);
    Ok(builder
        .credentials(credentials)
        .authentication(mechanisms)
        .port(settings.port)
        .timeout(Some(TIMEOUT))
        .build())
}

fn sign_in(settings: &ServerSettings, secret: &Secret) -> (Credentials, Vec<Mechanism>) {
    let (secret, mechanisms) = match secret {
        Secret::Password(p) => (p, DEFAULT_MECHANISMS.to_vec()),
        Secret::OAuthToken(t) => (t, vec![Mechanism::Xoauth2]),
    };
    (Credentials::new(settings.username.clone(), secret.clone()), mechanisms)
}

/// The certificate the user trusted for this server, when the connection is encrypted.
fn trusted_certificate(settings: &ServerSettings) -> Option<&str> {
    match settings.security {
        Security::None => None,
        Security::Tls | Security::Starttls => settings.trusted_certificate.as_deref(),
    }
}

/// A signed-in connection to a server that must present exactly the certificate the user
/// trusted; with any other, the password is never sent.
async fn connect_trusted(
    settings: &ServerSettings,
    secret: &Secret,
    trusted: &str,
) -> Result<AsyncSmtpConnection> {
    let (tls, trusted) = crate::certificate::smtp_tls(&settings.host, trusted)?;
    let hello = ClientId::default();
    let (at_once, later) = match settings.security {
        Security::Starttls => (None, Some(tls)),
        _ => (Some(tls), None),
    };
    let server = (settings.host.trim(), settings.port);
    let mut connection =
        AsyncSmtpConnection::connect_tokio1(server, Some(TIMEOUT), &hello, at_once, None).await?;
    if let Some(tls) = later {
        connection.starttls(tls, &hello).await?;
    }
    if connection.peer_certificate()? != trusted {
        connection.abort().await;
        return Err(Error(
            "the server's certificate is not the one trusted for this account".into(),
        ));
    }
    let (credentials, mechanisms) = sign_in(settings, secret);
    connection.auth(&mechanisms, &credentials).await?;
    Ok(connection)
}

async fn test_connection(settings: &ServerSettings, secret: &Secret) -> Result<bool> {
    let Some(trusted) = trusted_certificate(settings) else {
        return Ok(transport(settings, secret)?.test_connection().await?);
    };
    let mut connection = connect_trusted(settings, secret, trusted).await?;
    let connected = connection.test_connected().await;
    connection.abort().await;
    Ok(connected)
}

async fn deliver(
    settings: &ServerSettings,
    secret: &Secret,
    envelope: &lettre::address::Envelope,
    raw: &[u8],
) -> Result<()> {
    let Some(trusted) = trusted_certificate(settings) else {
        transport(settings, secret)?.send_raw(envelope, raw).await?;
        return Ok(());
    };
    let mut connection = connect_trusted(settings, secret, trusted).await?;
    connection.send(envelope, raw).await?;
    connection.abort().await;
    Ok(())
}

/// Check that the outgoing server answers and accepts the sign-in.
pub async fn check(settings: &ServerSettings, secret: &Secret) -> Result<()> {
    match test_connection(settings, secret).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(Error(format!(
            "The outgoing server {} did not respond.",
            settings.host
        ))),
        Err(e) => Err(settings.explain_certificate_error(format!(
            "The outgoing server did not accept the sign-in: {}",
            e.0
        ))),
    }
}

pub async fn send(
    settings: &ServerSettings,
    secret: &Secret,
    mail_from: &str,
    recipients: &[String],
    raw: &[u8],
) -> Result<()> {
    let to = recipients
        .iter()
        .map(|r| Address::from_str(r))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let envelope = lettre::address::Envelope::new(Some(Address::from_str(mail_from)?), to)?;
    deliver(settings, secret, &envelope, raw).await.map_err(|e| {
        settings.explain_certificate_error(format!(
            "The outgoing server did not accept the message: {}",
            e.0
        ))
    })
}

/// A reasonable content type from a file name.
pub fn mime_for(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" | "log" | "md" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "zip" => "application/zip",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "eml" => "message/rfc822",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn draft() -> Outgoing {
        Outgoing {
            from_name: "Katy Reid".into(),
            from_address: "katy@work.test".into(),
            to: "Mona Kane <mona@contoso.example>; elvia@contoso.example".into(),
            cc: String::new(),
            bcc: "boss@contoso.example".into(),
            subject: "Re: Tilbud på tryk".into(),
            html: "<p>Hi <b>Mona</b>,</p><p>Looks good.</p>".into(),
            in_reply_to: Some("abc@hankomail.test".into()),
            references: Some("root@hankomail.test abc@hankomail.test".into()),
            files: vec![FilePart {
                name: "notes.txt".into(),
                mime_type: "text/plain".into(),
                data: b"hello".to_vec(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn builds_a_message_other_clients_can_read() {
        let built = build(&draft()).unwrap();
        assert_eq!(
            built.recipients,
            [
                "mona@contoso.example",
                "elvia@contoso.example",
                "boss@contoso.example"
            ]
        );
        let text = String::from_utf8_lossy(&built.raw).to_string();
        assert!(
            !text.contains("boss@contoso.example"),
            "Bcc leaked into the headers"
        );
        let header = parse::parse_header(&built.raw);
        assert_eq!(header.subject, "Re: Tilbud på tryk");
        assert_eq!(header.from_name, "Katy Reid");
        assert_eq!(header.to_list, "Mona Kane; elvia@contoso.example");
        assert_eq!(header.thread_key().as_deref(), Some("root@hankomail.test"));
        let body = parse::parse_body(&built.raw);
        assert!(body.html.unwrap().contains("<b>Mona</b>"));
        assert!(body.plain.contains("Looks good."));
        assert_eq!(body.attachments.len(), 1);
        assert_eq!(body.attachments[0].name, "notes.txt");
    }

    #[test]
    fn rejects_bad_or_missing_recipients() {
        let mut d = draft();
        d.to = "not an address".into();
        assert!(build(&d)
            .err()
            .unwrap()
            .0
            .contains("not a valid email address"));
        d.to = String::new();
        d.bcc = String::new();
        assert!(build(&d)
            .err()
            .unwrap()
            .0
            .contains("at least one recipient"));
    }

    #[test]
    fn a_signature_picture_travels_inside_the_message() {
        let mut d = draft();
        d.html = "<p>Hi</p><img src=\"cid:signature-image\" width=\"96\">".into();
        d.inline = vec![FilePart {
            name: "signature-image".into(),
            mime_type: "image/png".into(),
            data: vec![0x89, b'P', b'N', b'G'],
        }];
        let body = parse::parse_body(&build(&d).unwrap().raw);
        assert!(body
            .html
            .unwrap()
            .contains("src=\"data:image/png;base64,iVBORw==\""));
        assert_eq!(
            body.attachments
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>(),
            ["notes.txt"],
            "only notes.txt is a real attachment"
        );
    }

    #[test]
    fn a_draft_needs_no_recipients_and_keeps_its_id() {
        let mut d = draft();
        d.draft = true;
        d.to = "half typ".into();
        d.bcc = String::new();
        d.message_id = Some("draft-1@work.test".into());
        let header = parse::parse_header(&build(&d).unwrap().raw);
        assert_eq!(header.message_id.as_deref(), Some("draft-1@work.test"));
        assert_eq!(header.to_list, "");
    }

    #[test]
    fn guesses_content_types() {
        assert_eq!(mime_for("Report.PDF"), "application/pdf");
        assert_eq!(mime_for("mystery"), "application/octet-stream");
    }

    type Commands = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

    /// Answers SMTP commands until the client leaves or asks for STARTTLS; returns the
    /// connection in the latter case.
    async fn converse<S>(stream: S, commands: &Commands) -> Option<S>
    where
        S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
        let mut lines = tokio::io::BufReader::new(stream);
        let mut in_message = false;
        loop {
            let mut line = String::new();
            if lines.read_line(&mut line).await.ok()? == 0 {
                return None;
            }
            let line = line.trim_end();
            if in_message && line != "." {
                continue;
            }
            commands.lock().unwrap().push(line.to_string());
            let reply: &[u8] = match line.split(' ').next().unwrap_or("") {
                "EHLO" => b"250-bridge\r\n250-STARTTLS\r\n250 AUTH PLAIN LOGIN\r\n",
                "AUTH" => b"235 ok\r\n",
                "DATA" => b"354 go\r\n",
                _ => b"250 ok\r\n",
            };
            in_message = line == "DATA";
            if line == "STARTTLS" {
                lines.get_mut().write_all(b"220 go\r\n").await.ok()?;
                return Some(lines.into_inner());
            }
            lines.get_mut().write_all(reply).await.ok()?;
        }
    }

    /// An SMTP server as Proton Mail Bridge runs it: its own certificate is self-signed and
    /// marked as an authority. Returns its settings, with that certificate trusted, and the
    /// commands it receives.
    async fn bridge(security: Security) -> (ServerSettings, Commands) {
        use base64::Engine;
        use tokio::io::AsyncWriteExt;
        use tokio_rustls::rustls::{self, pki_types::PrivateKeyDer, ServerConfig};
        let mut params = rcgen::CertificateParams::new(vec!["127.0.0.1".to_string()]).unwrap();
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = params.self_signed(&key).unwrap().der().clone();
        let trusted = base64::engine::general_purpose::STANDARD.encode(&cert);
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert], PrivateKeyDer::Pkcs8(key.serialize_der().into()))
            .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(std::sync::Arc::new(config));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let commands = Commands::default();
        let (received, mode) = (commands.clone(), security.clone());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                if mode == Security::Starttls {
                    socket.write_all(b"220 ready\r\n").await.unwrap();
                    let Some(plain) = converse(socket, &received).await else { continue };
                    socket = plain;
                }
                let Ok(mut tls) = acceptor.accept(socket).await else { continue };
                if mode == Security::Tls {
                    let _ = tls.write_all(b"220 ready\r\n").await;
                }
                converse(tls, &received).await;
            }
        });
        let settings = ServerSettings {
            host: "127.0.0.1".into(),
            port,
            security,
            username: "katy@work.test".into(),
            trusted_certificate: Some(trusted),
        };
        (settings, commands)
    }

    fn received(commands: &Commands, start: &str) -> bool {
        commands.lock().unwrap().iter().any(|c| c.starts_with(start))
    }

    #[tokio::test]
    async fn a_trusted_bridge_certificate_is_accepted_for_sending() {
        let secret = Secret::Password("pass".into());
        for security in [Security::Tls, Security::Starttls] {
            let (settings, commands) = bridge(security).await;
            check(&settings, &secret).await.unwrap();
            assert!(received(&commands, "AUTH"));
            let to = ["mona@contoso.example".to_string()];
            send(&settings, &secret, "katy@work.test", &to, b"Subject: Hi\r\n\r\nHello\r\n")
                .await
                .unwrap();
            assert!(received(&commands, "RCPT TO:<mona@contoso.example>"));
            assert!(received(&commands, "."));
        }
    }

    #[tokio::test]
    async fn another_certificate_is_refused_before_the_password_is_sent() {
        let secret = Secret::Password("pass".into());
        for security in [Security::Tls, Security::Starttls] {
            let (mut settings, commands) = bridge(security.clone()).await;
            settings.trusted_certificate = bridge(security).await.0.trusted_certificate;
            let error = check(&settings, &secret).await.unwrap_err();
            assert!(error.0.to_lowercase().contains("certificate"), "{}", error.0);
            assert!(!received(&commands, "AUTH"));
        }
    }
}
