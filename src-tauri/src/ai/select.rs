//! Which messages a question is about, and which of them may be read: decided on this computer
//! alone, the same way for the search, for an answer and for reading every match.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use rusqlite::Connection;

use super::answer::Found;
use super::ask::search_words;
use super::pages::{self, Pages};
use super::prompts::{never_send, Operation, SearchPlan};
use super::rank::Topic;
use super::source::{read, Read};
use super::text::{day_end, day_start};
use crate::db::{self, Turns};
use crate::error::Result;
use crate::meaning;
use crate::state::AppState;

/// How many of the messages found are listed.
const LISTED: usize = 50;

/// How many messages are read before others get the database, and after how long at the latest.
const GROUP: usize = if cfg!(test) { 3 } else { 2_000 };
const LONGEST: Duration = Duration::from_millis(50);

/// The messages a plan describes, and the words to look for in each.
pub(super) struct Selection {
    /// Newest first for a conversation or to list, count or find the latest; else best match first.
    pub(super) ids: Vec<i64>,
    pub(super) words: Words,
    /// The pages of attached files that may go along with their messages.
    pub(super) pages: Pages,
    /// How many of `ids` hold none of the words.
    by_meaning: i64,
    meaning_failed: Option<String>,
    filter: db::AskFilter,
    /// The plan as it was used: with the days that fit the question.
    used: SearchPlan,
    /// The message whose conversation it is, when it is about one.
    opened: Option<i64>,
}

/// The words that show which part of a message to read.
#[derive(Default)]
pub(super) struct Words {
    asked: Vec<String>,
    /// The lines of the nearest passage, for a message found by meaning only.
    near: HashMap<i64, Vec<String>>,
}

impl Words {
    pub(super) fn of(&self, message: i64) -> &[String] {
        self.near.get(&message).unwrap_or(&self.asked)
    }
}

/// What may be read of a selection, and how many messages may not.
pub(super) struct Readable {
    pub(super) ids: Vec<i64>,
    pub(super) held_back: i64,
    pub(super) without_text: i64,
    /// Deleted since they were found: they count nowhere.
    gone: i64,
}

impl SearchPlan {
    /// True when mail that is near in meaning may join what the words find.
    pub(super) fn uses_meaning(&self) -> bool {
        matches!(self.operation, Operation::Answer | Operation::List) && self.message_id.is_none()
    }
}

impl Operation {
    /// True when the app answers by itself and nothing is sent.
    pub(super) fn is_local(self) -> bool {
        matches!(self, Operation::List | Operation::Count | Operation::Latest)
    }
}

fn filter(conn: &Connection, plan: &SearchPlan) -> Result<db::AskFilter> {
    let within = match plan.message_id {
        None => None,
        Some(id) => {
            let mut ids: Vec<i64> = db::thread_messages(conn, id)?.iter().map(|m| m.id).collect();
            if !ids.contains(&id) {
                ids.push(id);
            }
            Some(ids)
        }
    };
    Ok(db::AskFilter {
        from: plan.from.trim().into(),
        to: plan.to.trim().into(),
        after: day_start(&plan.after),
        before: day_end(&plan.before),
        unread: plan.unread,
        flagged: plan.flagged,
        has_attachment: plan.has_attachment,
        within,
    })
}

/// The words of a plan, small and each once. What holds no letter or digit finds nothing.
pub(super) fn planned_words(plan: &SearchPlan) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in plan.words.iter().map(|word| word.trim().to_lowercase()) {
        if word.chars().any(char::is_alphanumeric) && !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

/// The messages a plan describes, with every filter as it is.
pub(super) fn select(db: Turns, question: &str, plan: &SearchPlan) -> Result<Selection> {
    let topic = Topic::of(question, plan);
    let used = topic.plan(plan);
    let plan = &used;
    let filter = db.turn(|conn| filter(conn, plan))?;
    let planned = planned_words(plan);
    let mut words = search_words(question, plan);
    let local = plan.operation.is_local();
    let scoped = plan.message_id.is_some();
    let narrows = filter.narrows();
    if local && (!planned.is_empty() || narrows || scoped) {
        // The plan says all there is to look for; the question's other words find nothing here.
        words.clone_from(&planned);
    }
    let mut named = Vec::new();
    if local {
        let filter = db.turn(|conn| self::filter(conn, &topic.any_day(plan)))?;
        named = topic.named(db, &filter)?;
    }
    let is_named = !named.is_empty();
    let ids = by_words(db, &topic, plan, (&filter, &words), named)?;
    let mut pages = if local || ids.is_empty() { Pages::default() } else { pages::matching(db, &words)? };
    let (mut ids, words, by_meaning, meaning_failed) = if is_named {
        (ids, Words { asked: words, near: HashMap::new() }, 0, None)
    } else {
        join_near(db, question, plan, &filter, ids, words)?
    };
    if !local {
        (ids, pages.whole) = topic.sort(db, ids)?;
    }
    Ok(Selection {
        ids,
        words,
        pages,
        by_meaning,
        meaning_failed,
        filter,
        opened: plan.message_id,
        used,
    })
}

/// The messages that the words and the filters find. `named`: those the question calls by a name.
fn by_words(db: Turns, topic: &Topic, plan: &SearchPlan, (filter, words): (&db::AskFilter, &[String]), mut named: Vec<i64>) -> Result<Vec<i64>> {
    let (local, scoped, narrows) = (plan.operation.is_local(), plan.message_id.is_some(), filter.narrows());
    let add = |ids: &mut Vec<i64>, more: Vec<i64>| {
        let first: HashSet<i64> = ids.iter().copied().collect();
        ids.extend(more.into_iter().filter(|id| !first.contains(id)));
    };
    if !named.is_empty() {
        if topic.is_also_dated() {
            add(&mut named, db::ask_newest(db, words, filter)?);
        }
        return Ok(named);
    }
    if scoped && !local {
        // The conversation is what the question is about, whatever words it uses.
        return db::ask_newest(db, &[], filter);
    }
    if words.is_empty() && !narrows && !scoped {
        return Ok(Vec::new());
    }
    if local {
        return db::ask_newest(db, words, filter);
    }
    let mut ids = db::ask_ranked(db, &topic.spelled(words), filter, crate::now())?;
    if planned_words(plan).is_empty() && narrows {
        // The filters alone say what is meant; the question's words only say what to read first.
        add(&mut ids, db::ask_newest(db, &[], filter)?);
    }
    Ok(ids)
}

/// Ask for the vector of a question whose plan uses meaning, before `select`. `again` also when it
/// was asked for before: mail may have come in since.
pub(super) async fn look_up(state: &AppState, question: &str, plan: &SearchPlan, again: bool) -> Result<()> {
    if plan.uses_meaning() {
        meaning::look_up(state, question, again).await?;
    }
    Ok(())
}

/// The messages that a question means, beside those that hold its words. Only to answer and to list:
/// a near message must not change a count, the latest message or a total of amounts. The filters
/// hold for both.
fn join_near(db: Turns, question: &str, plan: &SearchPlan, filter: &db::AskFilter, ids: Vec<i64>, asked: Vec<String>) -> Result<(Vec<i64>, Words, i64, Option<String>)> {
    let wanted = plan.uses_meaning() && !asked.is_empty();
    let near = if wanted { meaning::near(db, question, filter)? } else { Default::default() };
    let by_words: HashSet<i64> = ids.iter().copied().collect();
    let only: HashSet<i64> = near.ids.iter().copied().filter(|id| !by_words.contains(id)).collect();
    let ids = if near.ids.is_empty() {
        ids
    } else if plan.operation == Operation::List {
        near.scope.into_iter().filter(|id| by_words.contains(id) || only.contains(id)).collect()
    } else {
        meaning::fuse(&ids, &near.ids).into_iter().map(|(id, _)| id).collect()
    };
    let passages = near.passages.into_iter().filter(|(id, _)| only.contains(id));
    // Whole lines, since the words of a passage may be all over a long message.
    let lines = |passage: String| passage.lines().map(|line| line.trim().to_string()).collect();
    let near_words = passages.map(|(id, passage)| (id, lines(passage))).collect();
    Ok((ids, Words { asked, near: near_words }, only.len() as i64, near.failed))
}

/// The same for a request to the model. A sender that lets nothing through is left out: a model
/// that worked out the plan may have made it up.
pub(super) fn select_to_read(
    db: Turns,
    question: &str,
    plan: &SearchPlan,
) -> Result<Selection> {
    let found = select(db, question, plan)?;
    if !found.ids.is_empty() || plan.from.trim().is_empty() {
        return Ok(found);
    }
    let looser = SearchPlan {
        from: String::new(),
        ..plan.clone()
    };
    select(db, question, &looser)
}

/// Look for what a plan describes. While nothing matches, the sender, the recipient and the days
/// are dropped, one after the other, and that is said. A count and the latest keep them: none is a
/// right answer there, and other mail a wrong one. Sends nothing.
pub(super) fn search<'a>(db: impl Into<Turns<'a>>, question: &str, plan: &SearchPlan) -> Result<Found> {
    let db = db.into();
    let mut used = plan.clone();
    let mut loosened = Vec::new();
    let mut found = select(db, question, &used)?;
    let exact = matches!(plan.operation, Operation::Count | Operation::Latest);
    for name in ["from", "to", "dates"] {
        if exact || !found.ids.is_empty() {
            break;
        }
        let fields = match name {
            "from" => vec![&mut used.from],
            "to" => vec![&mut used.to],
            _ => vec![&mut used.after, &mut used.before],
        };
        if fields.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        fields.into_iter().for_each(String::clear);
        loosened.push(name);
        found = select(db, question, &used)?;
    }
    if found.ids.is_empty() && !loosened.is_empty() {
        // Dropping them did not help, so what was asked for stays as it was.
        (used, loosened) = (plan.clone(), Vec::new());
        found = select(db, question, &used)?;
    }
    let (held_back, mut gone) = if used.operation.is_local() {
        (0, 0)
    } else {
        let may = readable(db, &found)?;
        (may.held_back, may.gone)
    };
    let listed = &found.ids[..found.ids.len().min(LISTED)];
    let messages = db.turn(|conn| {
        let mut files = db::ask_files(conn, listed, &found.words.asked)?;
        let messages = listed.iter().filter_map(|id| db::ask_summary(conn, *id).transpose());
        let named = messages.map(|message| {
            let mut message = message?;
            message.matched_file = files.remove(&message.id);
            Ok(message)
        });
        named.collect::<Result<Vec<_>>>()
    })?;
    gone = gone.max((listed.len() - messages.len()) as i64);
    Ok(Found {
        total: found.ids.len() as i64 - gone,
        messages,
        held_back,
        without_text: db::ask_without_text(db, &found.filter)?,
        files_unread: db::ask_files_unread(db, &found.filter)?,
        plan: found.used,
        loosened,
        by_meaning: found.by_meaning,
        meaning_failed: found.meaning_failed,
    })
}

/// Reads messages one after the other, a group in each turn, and hands them to `take` until it
/// answers false. Says how many were read.
pub(super) fn read_each(
    db: Turns,
    ids: &[i64],
    words: &Words,
    pages: &Pages,
    mut take: impl FnMut(i64, Read) -> bool,
) -> Result<usize> {
    let (mut next, mut more) = (0, true);
    while more && next < ids.len() {
        db.turn(|conn| {
            // Read again each time: the user may have added somebody to the list meanwhile.
            let never = never_send(conn)?;
            let (started, end) = (Instant::now(), ids.len().min(next + GROUP));
            while more && next < end && started.elapsed() < LONGEST {
                let id = ids[next];
                more = take(id, read(conn, id, words.of(id), pages, &never)?);
                next += 1;
            }
            Ok(())
        })?;
    }
    Ok(next)
}

/// Every message of a selection that may be read, in the same order. The rules are applied to
/// each, so the count is the real one.
pub(super) fn readable(db: Turns, found: &Selection) -> Result<Readable> {
    let mut may = Readable {
        ids: Vec::new(),
        held_back: 0,
        without_text: 0,
        gone: 0,
    };
    read_each(db, &found.ids, &Words::default(), &found.pages, |id, read| {
        match read {
            Read::Ready(_) => may.ids.push(id),
            Read::Held(_) => may.held_back += 1,
            Read::Empty => may.without_text += 1,
            Read::Gone => may.gone += 1,
        }
        true
    })?;
    Ok(may)
}

impl Selection {
    /// Why nothing of a conversation may be sent: the message it was opened from is held back.
    pub(super) fn held(&self, conn: &Connection) -> Result<Option<String>> {
        let Some(id) = self.opened else {
            return Ok(None);
        };
        Ok(match read(conn, id, &[], &Pages::default(), &never_send(conn)?)? {
            Read::Held(reason) => Some(reason),
            _ => None,
        })
    }

    /// The messages that are read, in the order they are numbered: a conversation from its start
    /// to its end, or the best matches first.
    pub(super) fn numbered<T>(&self, mut read: Vec<T>) -> Vec<T> {
        if self.opened.is_some() {
            read.reverse();
        }
        read
    }

    /// Why nothing is sent when no message is left to read.
    pub(super) fn nothing(&self) -> &'static str {
        if self.opened.is_some() && !self.ids.is_empty() {
            "The text of this message is not on this computer yet."
        } else {
            "No mail on this computer that may be sent matches this question, so nothing was sent."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ask::ask_first;
    use super::super::evaluation::{add, attach, empty, mailbox, Mail, LENA, OMAR};
    use super::super::fake_model::{line, model, Says};
    use super::super::{read_all, run};
    use super::*;
    use crate::db::turns_of_another;
    use crate::guard::Mask;
    use crate::state::AppState;

    const QUESTION: &str = "What do I owe for the boat?";

    /// `count` bills in as many conversations; the one with the highest id is the newest.
    fn bills(count: i64) -> AppState {
        let conn = empty();
        for id in 1..=count {
            let day = format!("2026-{:02}-{:02}", 1 + (id - 1) / 28, 1 + (id - 1) % 28);
            let from = if id % 2 == 0 { OMAR } else { LENA };
            add(&conn, Mail { id, thread: &format!("bill-{id}"), day: &day, from, to: "Katy Reid", subject: "Boat bill", body: &format!("Boat bill {id}: please pay CHF {id}.00."), folder: 10 });
        }
        AppState::new(conn)
    }

    fn plan(operation: Operation) -> SearchPlan {
        SearchPlan { operation, words: vec!["boat".into()], ..Default::default() }
    }

    fn delete(state: &AppState, ids: &str) {
        state.conn().execute_batch(&format!("DELETE FROM messages WHERE id IN ({ids})")).unwrap();
    }

    #[test]
    fn others_get_the_database_while_a_question_is_looked_up() {
        let state = bills(60);
        for operation in [Operation::List, Operation::Answer] {
            let (found, others) = turns_of_another(&state.db, || search(&state.db, QUESTION, &plan(operation)).unwrap());
            assert_eq!((found.total, found.messages.len()), (60, 50));
            assert!(others >= 3, "{operation:?}: {others}");
        }
        let (all, others) = turns_of_another(&state.db, || read_all::preview(&state.db, QUESTION, &plan(Operation::Answer)).unwrap());
        assert_eq!(all.ids.len(), 60);
        assert!(others >= 20, "{others}");
    }

    #[test]
    fn the_first_messages_are_found_without_reading_every_match() {
        let state = bills(60);
        let first = |state: &AppState| ask_first((&state.db).into(), QUESTION, &plan(Operation::Answer), Mask::default()).unwrap();
        let (prepared, rest) = first(&state);
        assert_eq!((prepared.sources.len(), prepared.asked.unwrap().matching), (6, 6));
        assert_eq!(rest.count((&state.db).into()).unwrap(), 54);
        // One that is deleted before it is counted counts nowhere.
        let (_, rest) = first(&state);
        delete(&state, "1, 2");
        assert_eq!(rest.count((&state.db).into()).unwrap(), 52);
    }

    #[test]
    fn a_message_deleted_after_it_was_found_is_left_out_everywhere() {
        let state = bills(10);
        let found = select((&state.db).into(), QUESTION, &plan(Operation::Answer)).unwrap();
        delete(&state, "3, 4");
        let may = readable((&state.db).into(), &found).unwrap();
        assert_eq!((may.ids.len(), may.held_back, may.without_text, may.gone), (8, 0, 0, 2));
    }

    #[test]
    fn the_order_holds_across_the_ranges_that_are_looked_through() {
        let state = bills(100);
        let found = select((&state.db).into(), QUESTION, &plan(Operation::List)).unwrap();
        assert_eq!(found.ids, (1..=100).rev().collect::<Vec<_>>());
    }

    #[test]
    fn a_question_finds_mail_by_its_files_and_names_the_file() {
        let conn = mailbox();
        attach(&conn, 5, "lease.pdf", Some(1), "The tenants");
        attach(&conn, 5, "lease.pdf", Some(2), "Notice period: three months.");
        attach(&conn, 4, "flat.docx", None, "Notice: the deposit.");
        conn.execute("INSERT INTO attachments (message_id, name, text_status) VALUES (10, 'a.pdf', 'locked'), (4, 'b.pdf', 'scan')", []).unwrap();
        let ask = |question: &str, plan: &SearchPlan| {
            let found = search(&conn, question, plan).unwrap();
            let files = found.messages.iter().map(|m| (m.id, m.matched_file.as_ref().map(|f| (f.name.clone(), f.page)))).collect::<Vec<_>>();
            (files, found.files_unread, found.loosened)
        };
        let (lease, flat) = (Some(("lease.pdf".to_string(), Some(2))), Some(("flat.docx".to_string(), None)));
        let about = |operation, words: &[&str]| SearchPlan { operation, words: words.iter().map(|w| w.to_string()).collect(), ..Default::default() };
        assert_eq!(ask("Where is the notice?", &about(Operation::List, &["notice"])), (vec![(5, lease.clone()), (4, flat.clone())], 2, vec![]));
        assert_eq!(ask("How long?", &about(Operation::Count, &["notice", "deposit"])).0, [(5, lease.clone()), (4, flat.clone())]);
        // What the message has itself needs no file; a filter counts what cannot be read inside it alone.
        assert_eq!(ask("Which?", &about(Operation::List, &["deposit"])).0, [(4, None)]);
        let omar = SearchPlan { from: "Omar".into(), ..about(Operation::Answer, &["notice"]) };
        // A file that matches is a match: the sender is dropped only as long as nothing does.
        assert_eq!(ask("What is the notice period?", &omar).2, ["from"]);
        let lena = SearchPlan { from: "Lena".into(), ..omar };
        let (files, unread, loosened) = ask("What is the notice period?", &lena);
        assert_eq!((files, unread, loosened), (vec![(5, lease), (4, flat)], 1, vec![]));
        // A list that its filters alone describe was not found by a word.
        let list = SearchPlan { from: "Lena".into(), ..about(Operation::List, &[]) };
        assert!(ask("What notice did Lena send?", &list).0.iter().all(|(_, file)| file.is_none()));
    }

    #[tokio::test]
    async fn the_answer_says_how_many_match_though_only_the_first_were_read_before_it_was_asked() {
        let state = bills(60);
        let (server, _) = model(|_, _| Says::Text(r#"{"text": "It is open [1].", "quotes": []}"#.into())).await;
        let (prepared, rest) = run::first((&state.db).into(), QUESTION, &plan(Operation::Answer)).unwrap();
        let answer = run::answer_and_count(&line(&state, &server, "t"), prepared, rest).await.unwrap();
        assert_eq!((answer.read, answer.matching, answer.requests), (6, 60, 1));
    }
}
