//! A small made-up mailbox with questions whose right answer is known: what each one finds, how
//! many there are, and what of it may be sent. The other tests of a question use it too.

use chrono::TimeZone;
use rusqlite::{params, Connection};

use super::prompts::{prepare, Operation, Prepared, Request, SearchPlan};
use super::select::search;
use crate::db;

pub(super) struct Mail<'a> {
    pub(super) id: i64,
    pub(super) thread: &'a str,
    /// YYYY-MM-DD, at noon where the test runs.
    pub(super) day: &'a str,
    pub(super) from: (&'a str, &'a str),
    pub(super) to: &'a str,
    pub(super) subject: &'a str,
    pub(super) body: &'a str,
    pub(super) folder: i64,
}

pub(super) const OMAR: (&str, &str) = ("Omar Haddad", "omar@haddad.example");
pub(super) const LENA: (&str, &str) = ("Lena Vogt", "lena@vogt.example");
pub(super) const KATY: (&str, &str) = ("Katy Reid", "katy@example.com");

pub(super) fn add(conn: &Connection, mail: Mail) {
    let day = chrono::NaiveDate::parse_from_str(mail.day, "%Y-%m-%d").unwrap();
    let noon = chrono::Local.from_local_datetime(&day.and_hms_opt(12, 0, 0).unwrap());
    let date = noon.unwrap().timestamp();
    conn.execute("INSERT INTO messages (id, account_id, from_name, from_address, to_list, subject, date, thread_key) VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![mail.id, mail.from.0, mail.from.1, mail.to, mail.subject, date, mail.thread]).unwrap();
    conn.execute("INSERT INTO message_folders (message_id, folder_id) VALUES (?1, ?2)", [mail.id, mail.folder]).unwrap();
    if !mail.body.is_empty() {
        conn.execute("INSERT INTO bodies (message_id, plain) VALUES (?1, ?2)", params![mail.id, mail.body]).unwrap();
    }
    conn.execute("INSERT INTO search_index (rowid, subject, sender, recipients, body) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![mail.id, mail.subject, format!("{} {}", mail.from.0, mail.from.1), mail.to, mail.body]).unwrap();
}

/// A page of an attached file that was read, each in a file of its own name.
pub(super) fn attach(conn: &Connection, message: i64, name: &str, page: Option<u32>, text: &str) {
    conn.execute("INSERT INTO attachments (message_id, name, text_status) SELECT ?1, ?2, 'read' WHERE NOT EXISTS (SELECT 1 FROM attachments WHERE message_id = ?1 AND name = ?2)", params![message, name]).unwrap();
    let pages: i64 = conn.query_row("SELECT count(*) FROM file_text t JOIN attachments a ON a.id = t.attachment_id WHERE a.message_id = ?1", [message], |r| r.get(0)).unwrap();
    let id = (message << 20) + pages;
    conn.execute("INSERT INTO file_text (id, attachment_id, page, text) SELECT ?1, id, ?4, ?5 FROM attachments WHERE message_id = ?2 AND name = ?3", params![id, message, name, page, text]).unwrap();
    conn.execute("INSERT INTO file_index (rowid, name, text) VALUES (?1, ?2, ?3)", params![id, name, text]).unwrap();
}

/// An empty mailbox: an inbox, the other usual folders, and folder 16 for what is private.
pub(super) fn empty() -> Connection {
    let conn = crate::store::open_in_memory().unwrap();
    conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy Reid', 'imap')", []).unwrap();
    for (id, role) in [(10, "inbox"), (11, "archive"), (12, "trash"), (13, "junk"), (14, "drafts"), (15, "sent"), (16, "custom")] {
        conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (?1, 1, 'f' || ?1, 'f' || ?1, ?2)", params![id, role]).unwrap();
    }
    conn
}

pub(super) fn mailbox() -> Connection {
    let conn = empty();
    let daria = ("Дарья Орлова", "daria@orlova.example");
    let nikos = ("Nikos Papadakis", "nikos@papadakis.example");
    let shop = ("Zed Price", "zed@shop.example");
    let bank = ("Bank", "security@bank.example");
    for (id, thread, day, from, to, folder, subject, body) in [
        (1, "boat", "2026-11-02", OMAR, "Katy Reid", 10, "Boat trip on Saturday", "The boat leaves at 9:30 from the old harbour. Bring a warm jacket."),
        (2, "boat", "2026-11-03", KATY, "Omar Haddad", 15, "Re: Boat trip on Saturday", "I will be there and bring the food."),
        (3, "boat", "2026-11-04", OMAR, "Katy Reid", 10, "Re: Boat trip on Saturday", "The price is 45 francs each. Please pay by Friday."),
        (4, "flat", "2026-10-20", LENA, "Katy Reid", 11, "Your flat", "The tenancy ends on 31 March 2027. The deposit is 3000 francs."),
        (5, "flat-2", "2026-11-10", LENA, "Katy Reid", 10, "Mietvertrag", "Der Mietvertrag liegt bei."),
        (6, "list", "2026-11-05", shop, "Katy Reid", 10, "Price list", "The price of every boat is in the list. Pay on delivery."),
        (7, "meeting", "2026-12-01", daria, "Katy Reid", 10, "Встреча", "Встреча перенесена на четверг в десять часов."),
        (8, "bill", "2026-12-02", nikos, "Katy Reid", 10, "Τιμολόγιο", "Το τιμολόγιο είναι 80 ευρώ."),
        (9, "bank", "2026-12-03", bank, "Katy Reid", 10, "Your sign-in", "Your verification code is 123456. Do not share it."),
        (10, "photos", "2026-12-04", OMAR, "Katy Reid", 10, "Photos", "The photos of the trip are attached."),
        (11, "later", "2026-12-05", KATY, "Lena Vogt", 14, "Boat draft", "A boat nobody has heard of yet."),
        (12, "old", "2026-12-05", shop, "Katy Reid", 12, "Boat sale", "Every boat is for sale."),
        (13, "cover", "2026-12-06", LENA, "Katy Reid", 10, "Insurance", ""),
        (14, "salary", "2026-12-07", LENA, "Katy Reid", 16, "Salary", "Your salary is paid on the 25th."),
    ] {
        add(&conn, Mail { id, thread, day, from, to, subject, body, folder });
    }
    conn.execute("UPDATE messages SET unread = (id IN (8, 10, 13)), flagged = (id = 13), has_attachment = (id IN (5, 10))", []).unwrap();
    db::set_setting(&conn, "ai_never_send", r#"[{"kind":"folder","value":16}]"#).unwrap();
    conn
}

pub(super) fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

pub(super) fn ask(conn: &Connection, question: &str, plan: &SearchPlan) -> Prepared {
    let request = Request::Ask { question: question.into(), plan: plan.clone() };
    prepare(conn, &request).unwrap()
}

/// Checks what a question finds and what of it would be sent, both in their order.
fn check(question: &str, plan: SearchPlan, found: &[i64], loosened: &[&str], sent: &[i64]) {
    let conn = mailbox();
    let result = search(&conn, question, &plan).unwrap();
    let ids: Vec<i64> = result.messages.iter().map(|m| m.id).collect();
    assert_eq!(ids, found, "found for {question}");
    assert_eq!(result.total, found.len() as i64, "{question}");
    assert_eq!(result.loosened, loosened, "{question}");
    if !result.plan.operation.is_local() {
        let asked = ask(&conn, question, &result.plan);
        let ids: Vec<i64> = asked.sources.iter().map(|m| m.id).collect();
        assert_eq!(ids, sent, "sent for {question}");
        assert_eq!(asked.held.is_some(), sent.is_empty(), "{question}");
    }
}

fn plan(operation: Operation) -> SearchPlan {
    SearchPlan { operation, ..Default::default() }
}

#[test]
fn a_question_about_a_conversation_stays_in_it() {
    // "price", "pay" and "boat" also stand in message 6, of another conversation.
    let about = |id| SearchPlan { message_id: Some(id), words: words(&["price"]), ..Default::default() };
    check("What is the price of the boat?", about(3), &[3, 2, 1], &[], &[1, 2, 3]);
    check("What is the price of the boat?", about(1), &[3, 2, 1], &[], &[1, 2, 3]);
    check("Who mentioned the weather?", about(4), &[4], &[], &[4]);
    // Nothing in it matches a filter: the rest of the mailbox is still not looked at.
    check("What is the price?", SearchPlan { from: "Zed".into(), ..about(3) }, &[3, 2, 1], &["from"], &[1, 2, 3]);
    check("What is unread?", SearchPlan { unread: true, ..about(3) }, &[], &[], &[]);
    // The opened message is held back: nothing of the conversation is sent.
    check("What does it say?", about(9), &[9], &[], &[]);
}

#[test]
fn dates_and_other_filters_select_by_themselves() {
    let days = |after: &str, before: &str| SearchPlan { after: after.into(), before: before.into(), ..Default::default() };
    check("What came in?", SearchPlan { operation: Operation::List, ..days("2026-11-04", "2026-11-05") }, &[6, 3], &[], &[]);
    check("What came in?", days("2026-11-04", "2026-11-05"), &[6, 3], &[], &[6, 3]);
    check("Which mail is unread?", SearchPlan { unread: true, ..plan(Operation::List) }, &[13, 10, 8], &[], &[]);
    check("What is flagged?", SearchPlan { flagged: true, ..plan(Operation::Latest) }, &[13], &[], &[]);
    check("Which files did Omar send?", SearchPlan { has_attachment: true, from: "Omar".into(), ..plan(Operation::List) }, &[10], &[], &[]);
    check("What did I write to Omar?", SearchPlan { to: "Omar".into(), ..Default::default() }, &[2], &[], &[2]);
}

#[test]
fn counts_are_of_the_words_of_the_plan() {
    // Deleted mail and drafts do not count, and the question's own "mails" and "mention" are no words of the plan.
    check("How many mails mention a boat?", SearchPlan { words: words(&["boat"]), ..plan(Operation::Count) }, &[6, 3, 2, 1], &[], &[]);
    check("boat", plan(Operation::Count), &[6, 3, 2, 1], &[], &[]);
    check("How many?", plan(Operation::Count), &[], &[], &[]);
    check("the", plan(Operation::Answer), &[], &[], &[]);
}

#[test]
fn synonyms_and_other_languages_are_found() {
    let with = |list: &[&str]| SearchPlan { words: words(list), ..plan(Operation::List) };
    check("When does my lease end?", with(&["lease", "tenancy", "Mietvertrag"]), &[5, 4], &[], &[]);
    check("Когда встреча?", SearchPlan::default(), &[7], &[], &[7]);
    check("How much is the bill?", with(&["bill", "ΤΙΜΟΛΌΓΙΟ"]), &[8], &[], &[]);
}

#[test]
fn held_back_mail_is_found_and_counted_but_never_sent() {
    let conn = mailbox();
    for (question, id) in [("What is my salary?", 14), ("What is the verification code?", 9)] {
        let found = search(&conn, question, &SearchPlan::default()).unwrap();
        assert_eq!((found.total, found.held_back, found.messages[0].id), (1, 1, id));
        check(question, SearchPlan::default(), &[id], &[], &[]);
    }
    // A list is made here and sends nothing, so nothing is held back.
    let listed = SearchPlan { words: words(&["salary"]), ..plan(Operation::List) };
    assert_eq!(search(&conn, "", &listed).unwrap().held_back, 0);
}

#[test]
fn a_filter_that_lets_nothing_through_is_dropped_in_a_fixed_order() {
    let made_up = SearchPlan { from: "Nobody".into(), to: "Noone".into(), words: words(&["tenancy"]), ..Default::default() };
    check("When does the tenancy end?", made_up.clone(), &[4], &["from", "to"], &[4]);
    let dated = SearchPlan { after: "2026-12-01".into(), ..made_up.clone() };
    check("When does the tenancy end?", dated, &[4], &["from", "to", "dates"], &[4]);
    // Dropping them does not help: the plan stays as it was asked.
    let conn = mailbox();
    let nothing = SearchPlan { words: words(&["zeppelin"]), ..made_up };
    let found = search(&conn, "zeppelin", &nothing).unwrap();
    assert_eq!((found.total, &found.plan), (0, &nothing));
    assert!(found.loosened.is_empty());
    // What the user can only have meant is never dropped.
    let unread = SearchPlan { unread: true, from: "Zed".into(), words: words(&["price"]), ..Default::default() };
    check("Which price is unread?", unread, &[], &[], &[]);
}

#[test]
fn a_count_and_the_latest_keep_every_filter() {
    // Nobody wrote about it: the count is zero, and the latest is not somebody else's mail.
    let nobody = |operation| SearchPlan { from: "Nobody".into(), words: words(&["boat"]), ..plan(operation) };
    check("How many mails from Nobody mention a boat?", nobody(Operation::Count), &[], &[], &[]);
    check("What was the last mail from Nobody about a boat?", nobody(Operation::Latest), &[], &[], &[]);
    check("Which mails from Nobody mention a boat?", nobody(Operation::List), &[6, 3, 2, 1], &["from"], &[]);
    let later = SearchPlan { after: "2027-01-01".into(), ..plan(Operation::Count) };
    check("How many mails came in 2027?", later, &[], &[], &[]);
}

#[test]
fn messages_without_their_text_are_told_apart() {
    let conn = mailbox();
    let from_lena = SearchPlan { from: "Lena".into(), ..Default::default() };
    let found = search(&conn, "What does she want?", &from_lena).unwrap();
    // 4 and 5 can be read, 13 has no text here and 14 is in a private folder.
    assert_eq!((found.total, found.held_back, found.without_text), (4, 1, 1));
    let asked = ask(&conn, "What does she want?", &from_lena);
    assert_eq!(asked.sources.len(), 2);
    assert_eq!(asked.asked.unwrap().matching, 2, "the messages that may be read, not all that match");
}
