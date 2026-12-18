//! Talking to a POP3 server (RFC 1939): signing in, listing messages by their lasting ids,
//! downloading and deleting them. The connection (TLS, timeouts) is made by the caller.

use std::collections::HashSet;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

use crate::error::{Error, Result};

/// A status or listing line longer than this is not POP3; the server is cut off rather than read forever.
const MAX_LINE: usize = 64 * 1024;
/// A message larger than this is refused (the same ceiling a mail server would set).
const MAX_MESSAGE: usize = 64 * 1024 * 1024;

/// One message on the server: its number in this session and the id it keeps across sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub number: u32,
    pub uid: String,
}

pub struct Pop3<S> {
    io: BufReader<S>,
    /// A message larger than this is read past and not kept.
    pub(crate) largest: usize,
}

/// What asking for one message brought.
#[derive(Debug)]
pub enum Fetched {
    /// The whole message, as the server stored it (lines end in CRLF).
    Mail(Vec<u8>),
    /// The server would not give it now (its own explanation); the session goes on.
    Refused(String),
    /// Larger than this client keeps; it was read past, so the session goes on.
    TooLarge,
}

impl<S: AsyncRead + AsyncWrite + Unpin> Pop3<S> {
    /// Reads the server's greeting.
    pub async fn greeted(stream: S) -> Result<Self> {
        let mut pop = Pop3 {
            io: BufReader::new(stream),
            largest: MAX_MESSAGE,
        };
        pop.status().await?;
        Ok(pop)
    }

    pub async fn sign_in(&mut self, user: &str, password: &str) -> Result<()> {
        self.command(&format!("USER {user}")).await?;
        self.command(&format!("PASS {password}")).await
    }

    /// Every message with its lasting id; a number or id given twice counts once.
    pub async fn list(&mut self) -> Result<Vec<Listed>> {
        self.command("UIDL").await.map_err(|e| {
            Error(format!("The server cannot give its messages lasting ids, so new mail cannot be told apart from mail already downloaded ({}).", e.0))
        })?;
        let mut listed: Vec<Listed> = Vec::new();
        let (mut numbers, mut uids) = (HashSet::new(), HashSet::new());
        for line in self.lines(MAX_LINE).await? {
            let line = String::from_utf8_lossy(&line);
            let mut parts = line.split_whitespace();
            let (Some(number), Some(uid)) =
                (parts.next().and_then(|n| n.parse().ok()), parts.next())
            else {
                return Err(Error(format!(
                    "The server listed a message in a form it should not: {line}"
                )));
            };
            if !numbers.contains(&number) && !uids.contains(uid) {
                numbers.insert(number);
                uids.insert(uid.to_string());
                listed.push(Listed {
                    number,
                    uid: uid.to_string(),
                });
            }
        }
        Ok(listed)
    }

    /// One message; a refusal or a message too large leaves the session usable.
    pub async fn fetch(&mut self, number: u32) -> Result<Fetched> {
        self.send(&format!("RETR {number}")).await?;
        if let Some(why) = self.answer().await? {
            return Ok(Fetched::Refused(why));
        }
        let (mut mail, mut too_large) = (Vec::new(), false);
        loop {
            let line = self.line(MAX_MESSAGE).await?;
            if line == b"." {
                break;
            }
            if too_large {
                continue;
            }
            let line = line.strip_prefix(b".").map(<[u8]>::to_vec).unwrap_or(line);
            if mail.len() + line.len() + 2 > self.largest {
                (mail, too_large) = (Vec::new(), true);
                continue;
            }
            mail.extend_from_slice(&line);
            mail.extend_from_slice(b"\r\n");
        }
        Ok(if too_large { Fetched::TooLarge } else { Fetched::Mail(mail) })
    }

    /// The whole message, or an error for a refusal or a message too large.
    #[cfg(test)]
    pub async fn download(&mut self, number: u32) -> Result<Vec<u8>> {
        match self.fetch(number).await? {
            Fetched::Mail(mail) => Ok(mail),
            Fetched::Refused(why) => Err(Error(format!("The mail server said: {why}"))),
            Fetched::TooLarge => Err(Error("The message is too large to download.".into())),
        }
    }

    /// Marks a message for deletion; the server deletes it when the session ends with `quit`.
    #[cfg(test)]
    pub async fn delete(&mut self, number: u32) -> Result<()> {
        self.command(&format!("DELE {number}")).await
    }

    /// The same, where a refusal is a plain no and the session goes on.
    pub async fn try_delete(&mut self, number: u32) -> Result<bool> {
        self.send(&format!("DELE {number}")).await?;
        Ok(self.answer().await?.is_none())
    }

    /// Ends the session; deletions take effect only now.
    pub async fn quit(mut self) -> Result<()> {
        self.command("QUIT").await
    }

    /// An explicit refusal and a lost acknowledgement need different recovery.
    pub(crate) async fn quit_reply(mut self) -> Result<Option<String>> {
        self.send("QUIT").await?;
        self.answer().await
    }

    /// Sends one command and reads its status line.
    async fn command(&mut self, line: &str) -> Result<()> {
        self.send(line).await?;
        self.status().await
    }

    async fn send(&mut self, line: &str) -> Result<()> {
        // A name or password with a line break would let the server read a second command.
        if line.contains(['\r', '\n']) {
            return Err(Error(
                "A name or password cannot contain a line break.".into(),
            ));
        }
        let stream = self.io.get_mut();
        stream.write_all(format!("{line}\r\n").as_bytes()).await?;
        stream.flush().await?;
        Ok(())
    }

    /// "+OK …" is success; "-ERR …" is the server's own explanation.
    async fn status(&mut self) -> Result<()> {
        match self.answer().await? {
            None => Ok(()),
            Some(why) => Err(Error(format!("The mail server said: {why}"))),
        }
    }

    /// None for "+OK", the explanation for "-ERR"; anything else is an error.
    async fn answer(&mut self) -> Result<Option<String>> {
        let line = self.line(MAX_LINE).await?;
        let text = String::from_utf8_lossy(&line);
        if text.starts_with("+OK") {
            Ok(None)
        } else if let Some(why) = text.strip_prefix("-ERR") {
            Ok(Some(why.trim().to_string()))
        } else {
            Err(Error(format!(
                "The mail server answered in a way POP3 does not allow: {}",
                text.trim()
            )))
        }
    }

    /// The lines of a multi-line answer up to its lone ".", with dot-stuffing undone.
    /// `longest` bounds one line: short for listings, the whole message for a download.
    async fn lines(&mut self, longest: usize) -> Result<Vec<Vec<u8>>> {
        let (mut lines, mut size) = (Vec::new(), 0);
        loop {
            let line = self.line(longest).await?;
            if line == b"." {
                return Ok(lines);
            }
            size += line.len() + 2;
            if size > MAX_MESSAGE {
                return Err(Error("The message is too large to download.".into()));
            }
            lines.push(match line.strip_prefix(b".") {
                Some(rest) => rest.to_vec(),
                None => line,
            });
        }
    }

    /// One line without its line end; the connection ending first is an error.
    async fn line(&mut self, longest: usize) -> Result<Vec<u8>> {
        let mut line = Vec::new();
        loop {
            let buffer = self.io.fill_buf().await?;
            if buffer.is_empty() {
                return Err(Error("The mail server closed the connection.".into()));
            }
            let (taken, done) = match buffer.iter().position(|&b| b == b'\n') {
                Some(at) => (at + 1, true),
                None => (buffer.len(), false),
            };
            line.extend_from_slice(&buffer[..taken]);
            self.io.consume(taken);
            if line.len() > longest {
                return Err(Error(
                    "The mail server sent a line far longer than POP3 allows.".into(),
                ));
            }
            if done {
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                return Ok(line);
            }
        }
    }
}

/// A scripted POP3 server for tests here and in the sync that uses this client.
#[cfg(test)]
pub(crate) mod fake {
    use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt, DuplexStream};

    /// For each step, the command it expects ("" for none) and the text it answers with.
    pub(crate) fn server(script: Vec<(&'static str, &'static str)>) -> DuplexStream {
        server_bytes(
            script
                .into_iter()
                .map(|(e, a)| (e.as_bytes(), a.as_bytes()))
                .collect(),
        )
    }

    /// The same, with answers that need not be text.
    pub(crate) fn server_bytes(script: Vec<(&'static [u8], &'static [u8])>) -> DuplexStream {
        let (client, mut far) = duplex(1 << 20);
        tokio::spawn(async move {
            let mut pending = Vec::new();
            for (expect, answer) in script {
                if !expect.is_empty() {
                    while !pending.ends_with(b"\r\n") {
                        let mut byte = [0u8; 1];
                        if far.read(&mut byte).await.unwrap_or(0) == 0 {
                            return;
                        }
                        pending.push(byte[0]);
                    }
                    assert_eq!(&pending[..pending.len() - 2], expect, "{}", String::from_utf8_lossy(&pending));
                    pending.clear();
                }
                // Sent in small pieces, so a reply split across reads is read whole.
                for piece in answer.chunks(3) {
                    if far.write_all(piece).await.is_err() {
                        return;
                    }
                }
            }
        });
        client
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::fake::{server, server_bytes};
    use tokio::io::{duplex, AsyncWriteExt};

    const HELLO: (&str, &str) = ("", "+OK POP3 ready\r\n");

    #[tokio::test]
    async fn signs_in_with_user_and_pass() {
        let io = server(vec![
            HELLO,
            ("USER ann", "+OK\r\n"),
            ("PASS secret", "+OK 2 messages\r\n"),
        ]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        pop.sign_in("ann", "secret").await.unwrap();
    }

    #[tokio::test]
    async fn a_refused_password_says_what_the_server_said() {
        let io = server(vec![
            HELLO,
            ("USER ann", "+OK\r\n"),
            ("PASS wrong", "-ERR [AUTH] Invalid login\r\n"),
        ]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        let e = pop.sign_in("ann", "wrong").await.unwrap_err();
        assert!(e.0.contains("Invalid login"), "{}", e.0);
    }

    #[tokio::test]
    async fn a_server_that_does_not_greet_is_refused() {
        let io = server(vec![("", "-ERR busy, try later\r\n")]);
        let e = Pop3::greeted(io).await.err().unwrap();
        assert!(e.0.contains("busy"), "{}", e.0);
    }

    #[tokio::test]
    async fn lists_messages_by_lasting_id_once_each() {
        let io = server(vec![
            HELLO,
            ("UIDL", "+OK\r\n1 aaa\r\n2 bbb\r\n3 bbb\r\n2 ccc\r\n.\r\n"),
        ]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        let listed = pop.list().await.unwrap();
        assert_eq!(
            listed,
            vec![
                Listed {
                    number: 1,
                    uid: "aaa".into()
                },
                Listed {
                    number: 2,
                    uid: "bbb".into()
                }
            ]
        );
    }

    #[tokio::test]
    async fn a_server_without_lasting_ids_is_explained() {
        let io = server(vec![HELLO, ("UIDL", "-ERR unknown command\r\n")]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        let e = pop.list().await.unwrap_err();
        assert!(e.0.contains("lasting"), "{}", e.0);
    }

    #[tokio::test]
    async fn downloads_a_message_and_undoes_dot_stuffing() {
        let body = "+OK 40 octets\r\nSubject: hi\r\n\r\n..leading dot\r\n.\r\nnot the end\r\n.\r\n";
        // ".\r\n" inside is the end: everything after belongs to the next reply.
        let io = server(vec![HELLO, ("RETR 1", body)]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        let mail = pop.download(1).await.unwrap();
        assert_eq!(
            String::from_utf8(mail).unwrap(),
            "Subject: hi\r\n\r\n.leading dot\r\n"
        );
    }

    #[tokio::test]
    async fn a_message_cut_off_mid_download_is_an_error_not_a_short_mail() {
        let io = server(vec![HELLO, ("RETR 1", "+OK\r\nSubject: hi\r\n\r\nhalf a")]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        assert!(pop.download(1).await.is_err());
    }

    #[tokio::test]
    async fn keeps_bytes_that_are_not_utf8() {
        // Latin-1 "café": 0xE9 alone is not UTF-8 and must reach the parser unchanged.
        let io = server_bytes(vec![(b"", b"+OK\r\n"), (b"RETR 2", b"+OK\r\nX: caf\xe9\r\n.\r\n")]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        assert_eq!(pop.download(2).await.unwrap(), b"X: caf\xe9\r\n");
    }

    #[tokio::test]
    async fn a_message_line_longer_than_a_status_line_still_downloads() {
        let long = "x".repeat(MAX_LINE * 2);
        let answer: &'static str = Box::leak(format!("+OK\r\n{long}\r\n.\r\n").into_boxed_str());
        let io = server(vec![HELLO, ("RETR 1", answer)]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        assert_eq!(pop.download(1).await.unwrap().len(), long.len() + 2);
    }

    #[tokio::test]
    async fn deletes_and_quits() {
        let io = server(vec![HELLO, ("DELE 3", "+OK\r\n"), ("QUIT", "+OK bye\r\n")]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        pop.delete(3).await.unwrap();
        pop.quit().await.unwrap();
    }

    #[tokio::test]
    async fn a_refused_delete_is_an_error() {
        let io = server(vec![HELLO, ("DELE 9", "-ERR no such message\r\n")]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        assert!(pop.delete(9).await.is_err());
    }

    #[tokio::test]
    async fn a_line_with_no_end_is_cut_off() {
        let (client, mut far) = duplex(1 << 16);
        tokio::spawn(async move {
            let _ = far.write_all(b"+OK ").await;
            let endless = vec![b'x'; 4096];
            while far.write_all(&endless).await.is_ok() {}
        });
        assert!(Pop3::greeted(client).await.is_err());
    }

    #[tokio::test]
    async fn a_command_cannot_carry_a_second_command() {
        let io = server(vec![HELLO]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        assert!(pop.sign_in("ann\r\nDELE 1", "x").await.is_err());
    }

    #[tokio::test]
    async fn a_refused_message_leaves_the_session_usable() {
        let io = server(vec![HELLO, ("RETR 1", "-ERR locked\r\n"), ("QUIT", "+OK\r\n")]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        assert!(matches!(pop.fetch(1).await.unwrap(), Fetched::Refused(why) if why.contains("locked")));
        pop.quit().await.unwrap();
    }

    #[tokio::test]
    async fn a_message_too_large_is_read_past_not_kept() {
        let io = server(vec![HELLO, ("RETR 1", "+OK\r\n0123456789\r\n0123456789\r\n.\r\n"), ("RETR 2", "+OK\r\nsmall\r\n.\r\n"), ("QUIT", "+OK\r\n")]);
        let mut pop = Pop3::greeted(io).await.unwrap();
        pop.largest = 16;
        assert!(matches!(pop.fetch(1).await.unwrap(), Fetched::TooLarge));
        assert!(matches!(pop.fetch(2).await.unwrap(), Fetched::Mail(m) if m == b"small\r\n"));
        pop.quit().await.unwrap();
    }
}
