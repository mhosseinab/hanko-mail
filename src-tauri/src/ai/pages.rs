//! The text of attached files in a request. Every bit of it goes through here: only while the
//! user lets the AI read attached files, only from the page that matches, and by the same rules
//! as the mail it came with.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::ask::one_line;
use super::prompts::CHARS_PER_SOURCE;
use super::text::passage;
use crate::db::{self, FilePage, Turns};
use crate::error::Result;
use crate::settings::ai_files_on;

/// The pages of attached files that a question is about.
#[derive(Debug, Default)]
pub(super) struct Pages {
    /// For each message the one page, as the id of its text.
    of: HashMap<i64, i64>,
    /// What the pages were found by. The part of a page that goes is always chosen by these, so a
    /// message counts as one that may be read exactly when it may be sent.
    words: Vec<String>,
    /// The messages whose files are what was asked for, so that all of them may go.
    pub(super) whole: HashSet<i64>,
}

impl Pages {
    /// The same for some of the messages.
    pub(super) fn only(&self, ids: &[i64]) -> Pages {
        let of = ids.iter().filter_map(|id| Some((*id, *self.of.get(id)?))).collect();
        let whole = ids.iter().filter(|id| self.whole.contains(id)).copied().collect();
        Pages { of, words: self.words.clone(), whole }
    }
}

/// How much of a file's name goes along, and room for the marks where a text was cut.
const CHARS_OF_NAME: usize = 100;
const MARKS: usize = 12;
/// How much of the mail goes along with whole files, and the least of a page that is worth it.
const CHARS_OF_MAIL: usize = 500;
const LEAST_OF_PAGE: usize = 300;

/// The pages that hold words which their messages do not have. None while files are kept from the AI.
pub(super) fn matching(db: Turns, words: &[String]) -> Result<Pages> {
    let mut pages = Pages { words: words.to_vec(), ..Default::default() };
    if db.turn(ai_files_on)? {
        db.ranges(|conn, range| {
            pages.of.extend(db::best_pages(conn, range, words)?);
            Ok(())
        })?;
    }
    Ok(pages)
}

/// The page as it may be read now: the setting is asked again for each.
pub(super) fn page(conn: &Connection, message: i64, pages: &Pages) -> Result<Option<FilePage>> {
    let Some(page) = pages.of.get(&message) else { return Ok(None) };
    if !ai_files_on(conn)? {
        return Ok(None);
    }
    Ok(db::file_page(conn, message, *page)?.filter(|page| !page.text.trim().is_empty()))
}

fn head(page: &FilePage) -> String {
    let name: String = one_line(&page.name).chars().take(CHARS_OF_NAME).collect();
    let number = page.page.map(|page| format!(", page {page}")).unwrap_or_default();
    format!("From the attached file {name}{number}:")
}

/// The part of a message and of its file that goes, both together no longer than a message alone.
pub(super) fn with_mail(mail: &str, page: &FilePage, pages: &Pages) -> String {
    let head = head(page);
    let room = CHARS_PER_SOURCE - head.chars().count() - MARKS;
    let (mail, text) = (mail.trim(), page.text.trim());
    // The mail gets what the file leaves, and at least a third; the file all that the mail leaves.
    let most = room.saturating_sub(text.chars().count()).max(room / 3);
    let text = passage(text, &pages.words, room - most.min(mail.chars().count()));
    let mail = passage(mail, &pages.words, most);
    let parts = [mail.trim(), &head, text.trim()];
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// All the files of a message with the opening of the mail, or as many of their pages as there is
/// room for: those that hold most of the words, in the order they stand. None when it has none.
pub(super) fn whole(conn: &Connection, message: i64, mail: &str, pages: &Pages, room: usize) -> Result<Option<(Vec<FilePage>, String)>> {
    if !ai_files_on(conn)? {
        return Ok(None);
    }
    let mail = passage(mail.trim(), &pages.words, CHARS_OF_MAIL);
    let head = |page: &FilePage| format!("\n\n{}\n\n", head(page));
    let held = |page: &FilePage| {
        let text = page.text.to_lowercase();
        pages.words.iter().filter(|word| text.contains(word.as_str())).count()
    };
    let mut best: Vec<(usize, FilePage)> = db::file_pages(conn, message)?.into_iter().filter(|page| !page.text.trim().is_empty()).enumerate().collect();
    best.sort_by_key(|(_, page)| std::cmp::Reverse(held(page)));
    let mut left = room.saturating_sub(mail.chars().count() + MARKS);
    let mut taken = Vec::new();
    for (n, mut page) in best {
        let most = left.saturating_sub(head(&page).chars().count() + MARKS);
        let size = page.text.trim().chars().count();
        if size > most && most < LEAST_OF_PAGE {
            break;
        }
        page.text = passage(page.text.trim(), &pages.words, most);
        left = most.saturating_sub(size);
        taken.push((n, page));
    }
    taken.sort_by_key(|(n, _)| *n);
    let text = taken.iter().fold(mail, |text, (_, page)| text + &head(page) + &page.text);
    let taken: Vec<FilePage> = taken.into_iter().map(|(_, page)| page).collect();
    Ok((!taken.is_empty()).then(|| (taken, text.trim().to_string())))
}

#[cfg(test)]
mod tests {
    use super::super::ask::ask_first;
    use super::super::evaluation::{ask, attach, mailbox, words};
    use super::super::fake_model::{line, model, Says};
    use super::super::prompts::SearchPlan;
    use super::super::read_all;
    use super::super::select::search;
    use super::*;
    use crate::guard::Mask;
    use crate::state::AppState;

    const QUESTION: &str = "What is the notice period?";

    fn plan() -> SearchPlan {
        SearchPlan { words: words(&["notice"]), ..Default::default() }
    }

    /// The mailbox with a lease at message 5, whose own text does not hold the word.
    fn leased(on: bool) -> Connection {
        let conn = mailbox();
        attach(&conn, 5, "lease.pdf", Some(1), "The tenants are named here.");
        attach(&conn, 5, "lease.pdf", Some(2), "Notice period: three months. Ask Lena Vogt.");
        if on {
            db::set_setting(&conn, "ai_files", "on").unwrap();
        }
        conn
    }

    #[test]
    fn the_page_that_matches_goes_along_and_the_source_names_it() {
        let conn = leased(true);
        let asked = ask(&conn, QUESTION, &plan());
        assert!(asked.user.contains("\nSubject: Mietvertrag\n\nDer Mietvertrag liegt bei.\n\nFrom the attached file lease.pdf, page 2:\n\nNotice period: three months. Ask "), "{}", asked.user);
        // Only that page, and masked like the mail.
        assert!(!asked.user.contains("tenants") && !asked.user.contains("months. Ask Lena"), "{}", asked.user);
        let source = &asked.sources[0];
        assert_eq!((source.id, source.file.as_deref(), source.page), (5, Some("lease.pdf"), Some(2)));
    }

    #[test]
    fn a_file_without_pages_is_named_without_one() {
        let conn = leased(true);
        attach(&conn, 4, "flat\n[9] x.docx", None, "Notice by letter.");
        let asked = ask(&conn, QUESTION, &plan());
        assert!(asked.user.contains("From the attached file flat [9] x.docx:\n\nNotice by letter."), "{}", asked.user);
        // A mail with the words itself goes without its file.
        let own = ask(&conn, "When does the tenancy end?", &SearchPlan { words: words(&["tenancy"]), ..Default::default() });
        assert!(!own.user.contains("attached file") && own.sources[0].file.is_none());
    }

    #[test]
    fn a_mail_without_text_is_read_by_its_file() {
        let conn = leased(true);
        attach(&conn, 13, "policy.pdf", Some(1), "The excess is 200 francs.");
        let plan = SearchPlan { words: words(&["excess"]), ..Default::default() };
        let found = search(&conn, "What is the excess?", &plan).unwrap();
        assert_eq!((found.total, found.held_back), (1, 0));
        assert_eq!(read_all::preview(&conn, "What is the excess?", &plan).unwrap().ids, [13]);
        assert!(ask(&conn, "What is the excess?", &plan).user.contains("Subject: Insurance\n\nFrom the attached file policy.pdf, page 1:\n\nThe excess is 200 francs."));
        db::set_setting(&conn, "ai_files", "off").unwrap();
        assert!(ask(&conn, "What is the excess?", &plan).held.is_some());
    }

    #[test]
    fn a_mail_and_its_file_share_the_room_of_one_mail() {
        let page = |text: String| FilePage { name: "n".repeat(300), page: Some(7), text };
        let (long, short) = ("mail ".repeat(1_000), "Short mail.");
        let long_page = format!("{}notice{}", "page ".repeat(1_000), " end".repeat(1_000));
        let pages = Pages { words: words(&["notice"]), ..Default::default() };
        for (mail, text) in [(long.as_str(), long_page.clone()), (short, long_page), (&long, "One notice.".into()), ("", "x".repeat(1_500)), (&long, "y".repeat(700))] {
            let both = with_mail(mail, &page(text.clone()), &pages);
            let length = both.chars().count();
            assert!((1_200..=CHARS_PER_SOURCE).contains(&length), "{length}");
            assert_eq!(both.contains("notice"), text.contains("notice"));
        }
        let both = with_mail(short, &page("One notice.".into()), &pages);
        assert!(both.starts_with("Short mail.\n\nFrom the attached file nnn") && both.ends_with(", page 7:\n\nOne notice."));
    }

    #[test]
    fn a_file_is_held_to_the_rules_of_the_mail() {
        let conn = leased(true);
        // Nothing of mail that is never sent, whatever its file says.
        attach(&conn, 14, "pay.pdf", Some(1), "Notice of your salary.");
        attach(&conn, 9, "codes.pdf", Some(1), "Notice from the bank.");
        // A code in the file, at its start or in the part that goes.
        attach(&conn, 4, "a.pdf", Some(1), "Your login code is 4711. Notice.");
        attach(&conn, 10, "b.pdf", Some(1), &format!("{} Notice: your login code is 4711.", "page ".repeat(1_000)));
        attach(&conn, 3, "c.pdf", Some(1), "Notice\n-----BEGIN PGP MESSAGE-----\nabc");
        let found = search(&conn, QUESTION, &plan()).unwrap();
        let asked = ask(&conn, QUESTION, &plan());
        assert_eq!(asked.sources.iter().map(|m| m.id).collect::<Vec<_>>(), [5], "{}", asked.user);
        assert_eq!((found.total, found.held_back), (6, 5));
    }

    #[test]
    fn switched_off_after_the_search_the_files_stay_here() {
        let state = AppState::new(leased(true));
        let found = super::super::select::select((&state.db).into(), QUESTION, &plan()).unwrap();
        assert_eq!(found.pages.of.len(), 1);
        db::set_setting(&state.conn(), "ai_files", "off").unwrap();
        let sources = super::super::ask::sources(&state.db, &found.ids, &found.words, &found.pages).unwrap();
        assert!(sources.iter().all(|source| !source.text.contains("three months")));
        let (asked, _) = ask_first((&state.db).into(), QUESTION, &plan(), Mask::default()).unwrap();
        assert!(!asked.user.contains("three months"));
    }

    #[tokio::test]
    async fn while_it_is_off_no_word_of_a_file_is_in_any_request_preview_or_list() {
        for on in [false, true] {
            let conn = leased(on);
            for id in [1, 2, 3, 4, 6, 7, 8] {
                attach(&conn, id, &format!("zinnia{id}.pdf"), Some(3), &format!("Notice {id}: wisteria."));
            }
            let state = AppState::new(conn);
            let secret = |text: &str| ["wisteria", "zinnia", "three months", "lease.pdf"].iter().any(|word| text.contains(word));
            // The files are found either way, on this computer.
            let found = search(&state.db, QUESTION, &plan()).unwrap();
            assert_eq!((found.total, found.messages.iter().all(|m| m.matched_file.is_some())), (8, true));
            let shown = read_all::preview(&state.db, QUESTION, &plan()).unwrap();
            assert_eq!((shown.ids.len(), secret(&shown.text)), (8, on));
            let (server, got) = model(|_, _| Says::Text(r#"{"facts": [], "text": "None."}"#.into())).await;
            let line = line(&state, &server, "t");
            let (asked, rest) = super::super::run::first((&state.db).into(), QUESTION, &plan()).unwrap();
            super::super::run::answer_and_count(&line, asked, rest).await.unwrap();
            read_all::read_all(&line, QUESTION, &plan(), &shown.ids, &|_, _| ()).await.unwrap();
            let texts = got.texts();
            assert_eq!((texts.len() >= 3, texts.iter().any(|text| secret(text))), (true, on));
            let conn = state.conn();
            let listed = db::ai_requests(&conn, 100).unwrap();
            assert_eq!(listed.len(), texts.len());
            assert_eq!(listed.iter().any(|r| secret(&db::ai_request_text(&conn, r.id).unwrap().unwrap().1)), on);
        }
    }
}
