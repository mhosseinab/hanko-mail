//! What of a message is searched by meaning: its subject and text and, where that is wanted, the
//! text of its attached files, in passages.

use rusqlite::Connection;

use super::cut::passages;
use crate::db::{self, AskSource};
use crate::error::Result;
use crate::guard::{self, Mask, Never};

/// One passage, and where it stands in its text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Piece {
    pub(super) message: i64,
    /// The row of `file_text`, None for the message itself.
    pub(super) file: Option<i64>,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) text: String,
}

/// For whom the passages are. For a server, what the rules hold back is left out.
#[derive(Clone, Copy)]
pub(super) enum For<'a> {
    ThisComputer,
    Server(&'a [Never]),
}

/// The subject and the text, without quotes and signature.
fn own_text(source: &AskSource) -> String {
    format!("{}\n\n{}", source.summary.subject, guard::trim(&source.plain))
}

/// Why a message may not be sent, if it may not. `plain` is the text that would go: its own, or
/// that of a file attached to it.
fn held_back(
    conn: &Connection,
    source: &AskSource,
    plain: &str,
    never: &[Never],
) -> Result<Option<String>> {
    let m = &source.summary;
    let warned = guard::sender_check_failed(
        m.auth.as_deref().unwrap_or(""),
        db::auth_server(conn, m.account_id)?.as_deref(),
    );
    let mail = guard::Mail {
        from_address: &m.from_address,
        account_id: m.account_id,
        folder_id: m.folder_id,
        subject: &m.subject,
        plain,
        attachment_types: &source.attachment_types,
        warned,
    };
    Ok(guard::held_back_in(mail, &source.folders, never))
}

/// The passages of a message. None when the rules hold the whole message back; a file that they
/// hold back is left out alone.
pub(super) fn pieces(conn: &Connection, message: i64, files: bool, reader: For) -> Result<Option<Vec<Piece>>> {
    let Some(source) = db::ask_source(conn, message)? else {
        return Ok(Some(Vec::new()));
    };
    let held = |plain: &str| match reader {
        For::ThisComputer => Ok(false),
        For::Server(never) => held_back(conn, &source, plain, never).map(|reason| reason.is_some()),
    };
    if held(&source.plain)? {
        return Ok(None);
    }
    let mut found = cut(message, None, &own_text(&source));
    if files {
        for (file, text) in db::meaning_file_texts(conn, message)? {
            if !held(&text)? {
                found.extend(cut(message, Some(file), &text));
            }
        }
    }
    Ok(Some(found))
}

fn cut(message: i64, file: Option<i64>, text: &str) -> Vec<Piece> {
    let start = |passage: &str| passage.as_ptr() as usize - text.as_ptr() as usize;
    passages(text)
        .into_iter()
        .map(|passage| Piece { message, file, start: start(passage), end: start(passage) + passage.len(), text: passage.into() })
        .collect()
}

/// The text of the passage a vector was made from, when it is a message's own.
pub(super) fn own_passage(conn: &Connection, message: i64, vector: i64) -> Result<Option<String>> {
    let Some((None, start, end)) = db::meaning_place(conn, vector)? else {
        return Ok(None);
    };
    let source = db::ask_source(conn, message)?;
    Ok(source.and_then(|source| own_text(&source).get(start as usize..end as usize).map(str::to_string)))
}

/// Hide the names of everybody this message is from and to.
pub(super) fn add_people(conn: &Connection, mask: &mut Mask, message: i64) -> Result<()> {
    if let Some(source) = db::ask_source(conn, message)? {
        let m = &source.summary;
        mask.add_names([&m.from_name, &m.to, &source.cc]);
        mask.add_regions([&m.from_address, &m.account_address]);
    }
    Ok(())
}

/// About how many tokens a server counts for a text. Rather too many than too few, since it is
/// what the user agrees to.
pub(super) fn tokens(text: &str) -> i64 {
    // In sixths: a Latin letter is a third of a token or less, a letter of another alphabet up to
    // one, and a Chinese or Japanese one up to one and a half.
    let sixths: i64 = text.chars().map(|c| match c.len_utf8() { 1 => 2, 2 => 6, _ => 9 }).sum();
    (sixths + 5) / 6
}
