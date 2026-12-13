//! A small made-up mailbox, with mail that may be sent and mail that is held back, for the tests of
//! what the assistant finds and sends.

use chrono::TimeZone;
use rusqlite::{params, Connection};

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
    // Nobody looks at the requests of a test.
    crate::db::set_setting(&conn, "ai_preview", "off").unwrap();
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
