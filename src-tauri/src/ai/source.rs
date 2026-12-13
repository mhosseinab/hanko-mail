//! One message as it may be sent to a model: the rules first, then the part of its text that goes.

use rusqlite::Connection;

use super::answer::Cited;
use super::pages::{self, Pages};
use super::prompts::{never_send, CHARS_OF_LONG_MAIL, CHARS_PER_REQUEST, CHARS_PER_SOURCE};
use super::select::Words;
use super::text::passage;
use crate::db::{self, Turns};
use crate::error::Result;
use crate::guard::{self, Never};
use crate::model::{MatchedFile, MessageSummary};

/// One message that may be sent, with the part of its text that goes.
pub(super) struct Source {
    pub(super) summary: MessageSummary,
    pub(super) cc: String,
    pub(super) text: String,
    /// The file that a part of the text is from.
    file: Option<MatchedFile>,
}

impl Source {
    /// What an answer says about where it comes from.
    pub(super) fn cited(self) -> Cited {
        let (file, page) = self.file.map(|file| (file.name, file.page)).unzip();
        Cited {
            message: self.summary,
            file,
            page: page.flatten(),
        }
    }
}

pub(super) enum Read {
    Ready(Box<Source>),
    Held(String),
    /// Its text is not on this computer, or nothing is left of it without quotes and signature.
    Empty,
    /// Deleted since it was found.
    Gone,
}

/// One message as it may be sent: the rules first, then the part of its text that holds most of
/// the words, and with it that part of the page of its files.
pub(super) fn read(conn: &Connection, id: i64, words: &[String], pages: &Pages, never: &[Never]) -> Result<Read> {
    let Some(source) = db::ask_source(conn, id)? else {
        return Ok(Read::Gone);
    };
    if let Some(reason) = held_back(conn, &source, &source.plain, never)? {
        return Ok(Read::Held(reason));
    }
    let own = guard::trim(&source.plain);
    let page = pages::page(conn, id, pages)?;
    let text = match &page {
        None => passage(&own, words, CHARS_PER_SOURCE),
        Some(page) => {
            let text = pages::with_mail(&own, page, pages);
            // A file is held to the same rules as a mail: how it begins, and the part that goes.
            for plain in [&page.text, &text] {
                if let Some(reason) = held_back(conn, &source, plain, never)? {
                    return Ok(Read::Held(reason));
                }
            }
            text
        }
    };
    if text.trim().is_empty() {
        return Ok(Read::Empty);
    }
    Ok(Read::Ready(Box::new(Source {
        cc: source.cc,
        text,
        file: page.map(|page| MatchedFile { name: page.name, page: page.page }),
        summary: source.summary,
    })))
}

/// Gives the room that the messages of a request leave to those that need it: first to the files
/// that were asked for, then to mail that was cut. What is added is held to the same rules, and
/// a message whose rest may not go stays as it was.
pub(super) fn grow(db: Turns, sources: &mut [Source], words: &Words, pages: &Pages) -> Result<()> {
    let size = |source: &Source| source.text.chars().count();
    let mut left = CHARS_PER_REQUEST.saturating_sub(sources.iter().map(size).sum());
    for files in [true, false] {
        for source in sources.iter_mut() {
            let whole = pages.whole.contains(&source.summary.id);
            let own = size(source);
            if left == 0 || (files && !whole) || (!files && (source.file.is_some() || own < CHARS_PER_SOURCE)) {
                continue;
            }
            db.turn(|conn| if files { source.take_files(conn, pages, own + left) } else { source.take_more(conn, words, own + left) })?;
            left = (left + own).saturating_sub(size(source));
        }
    }
    Ok(())
}

impl Source {
    fn take_files(&mut self, conn: &Connection, pages: &Pages, room: usize) -> Result<()> {
        let id = self.summary.id;
        let Some(mail) = db::ask_source(conn, id)? else { return Ok(()) };
        let Some((files, text)) = pages::whole(conn, id, &guard::trim(&mail.plain), pages, room)? else { return Ok(()) };
        let never = never_send(conn)?;
        for plain in files.iter().map(|page| &page.text).chain([&mail.plain, &text]) {
            if held_back(conn, &mail, plain, &never)?.is_some() {
                return Ok(());
            }
        }
        let page = files[0].page.filter(|_| files.len() == 1);
        self.file = files.into_iter().next().map(|file| MatchedFile { name: file.name, page });
        self.text = text;
        Ok(())
    }

    fn take_more(&mut self, conn: &Connection, words: &Words, room: usize) -> Result<()> {
        let id = self.summary.id;
        let Some(mail) = db::ask_source(conn, id)? else { return Ok(()) };
        if held_back(conn, &mail, &mail.plain, &never_send(conn)?)?.is_none() {
            self.text = passage(&guard::trim(&mail.plain), words.of(id), room.min(CHARS_OF_LONG_MAIL));
        }
        Ok(())
    }
}

/// Why a message may not be sent, if it may not. `plain` is the text that would go: its own, or
/// that of a file attached to it.
pub(crate) fn held_back(
    conn: &Connection,
    source: &db::AskSource,
    plain: &str,
    never: &[Never],
) -> Result<Option<String>> {
    let m = &source.summary;
    let warned = guard::sender_check_failed(
        m.auth.as_deref().unwrap_or(""),
        db::auth_server(conn, m.account_id)?.as_deref(),
    );
    let mut mail = guard::Mail {
        from_address: &m.from_address,
        account_id: m.account_id,
        folder_id: m.folder_id,
        subject: &m.subject,
        plain,
        attachment_types: &source.attachment_types,
        warned,
    };
    // A message may be filed in several folders, and any of them may be on the never-send list.
    let mut held = guard::held_back(&mail, never);
    for &folder in &source.folders {
        if held.is_some() {
            break;
        }
        mail.folder_id = folder;
        held = guard::held_back(&mail, never);
    }
    Ok(held)
}

#[cfg(test)]
mod tests {
    use super::super::evaluation::{add, ask, attach, empty, words, Mail, LENA};
    use super::super::prompts::SearchPlan;
    use super::*;

    /// The report at message 1: its second page holds the figure, and its last is `last`.
    fn asked(files: bool, last: &str) -> String {
        let conn = empty();
        add(&conn, Mail { id: 1, thread: "t", day: "2026-10-15", from: LENA, to: "Katy Reid", folder: 10, subject: "Q3 finance report", body: "Attached is the Q3 finance report." });
        for (page, text) in [(1, "Q3 finance report."), (2, "Turnover was 42 francs."), (3, last)] {
            attach(&conn, 1, "Q3-2026.pdf", Some(page), text);
        }
        if files {
            db::set_setting(&conn, "ai_files", "on").unwrap();
        }
        ask(&conn, "Q3 finance report", &SearchPlan { words: words(&["Q3", "finance", "report"]), ..Default::default() }).user
    }

    #[test]
    fn the_file_asked_for_goes_whole() {
        let text = asked(true, "The end.");
        assert!(text.contains("42 francs") && text.contains("The end."), "{text}");
    }

    #[test]
    fn a_file_with_a_page_that_may_not_go_is_not_read_further() {
        let text = asked(true, "Your login code is 4711.");
        assert!(text.contains("Attached is the Q3 finance report."), "{text}");
        assert!(!text.contains("4711") && !text.contains("42 francs"), "{text}");
    }

    #[test]
    fn with_files_off_no_page_goes() {
        let text = asked(false, "The end.");
        assert!(text.contains("Attached is the Q3 finance report."), "{text}");
        assert!(!text.contains("42 francs") && !text.contains("The end."), "{text}");
    }

    #[test]
    fn a_long_mail_is_read_on_unless_its_rest_may_not_go() {
        for (rest, goes) in [("The fee is 45 francs.", true), ("-----BEGIN PGP MESSAGE-----", false)] {
            let conn = empty();
            let body = format!("The tenancy begins. {}{rest}", "And so on. ".repeat(300));
            add(&conn, Mail { id: 1, thread: "t", day: "2026-10-15", from: LENA, to: "Katy Reid", folder: 10, subject: "Flat", body: Box::leak(body.into_boxed_str()) });
            let asked = ask(&conn, "When does the tenancy begin?", &SearchPlan { words: words(&["tenancy"]), ..Default::default() });
            assert_eq!(asked.user.contains(rest), goes);
            assert_eq!(asked.held.is_some(), !goes);
        }
    }
}
