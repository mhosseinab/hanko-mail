//! The tool that reads one message, or one part of a file attached to it.

use rusqlite::types::Value;
use serde::Deserialize;
use serde_json::json;

use super::super::agent::Tool;
use super::super::question::one_line;
use super::super::text::clip;
use super::{find, hide, read, text, MOST};
use crate::db::Window;
use crate::error::{Error, Result};
use crate::guard::Mask;

/// How many of its first letters stand for a part of a file.
const FIRST: usize = 100;

const ABOUT: &str = "Reads one message in full: who wrote it to whom and when, its text, and the names of its attached files.";
const PARTS: &str = " Of the files it gives an outline, with the first words of each part: look there first, then open only the parts you need.";

pub(super) fn tool(files: bool) -> Tool {
    let mut properties = json!({
        "message": { "type": "integer", "description": "The id of the message, as in the table mail." },
        "from": { "type": "integer", "description": "Where to go on in a text that was cut, as the cut text says." },
        "also": { "type": "array", "items": { "type": "integer" }, "description": "The ids of more messages to read in the same call, each after the one before." },
    });
    if files {
        properties["part"] = json!({ "type": "integer", "description": "The number of a part of its attached files, to read that instead of the message." });
    }
    Tool {
        name: "open",
        about: format!("{ABOUT}{}", if files { PARTS } else { "" }),
        inputs: json!({ "type": "object", "properties": properties, "required": ["message"] }),
    }
}

#[derive(Deserialize)]
struct Inputs {
    message: i64,
    part: Option<i64>,
    from: Option<usize>,
    #[serde(default)]
    also: Vec<i64>,
}

/// Stands between messages opened in one call.
const SEPARATE: &str = "\n\n----------\n\n";
const ONE_PART: &str = "A part is read from one message at a time: leave \"also\" out.";

pub(super) fn run(window: &Window, mask: &mut Mask, files: bool, inputs: serde_json::Value) -> Result<String> {
    let Inputs { message, part, from, also } = read(inputs)?;
    let opened = match part {
        None => whole(window, mask, files, message)?,
        Some(_) if !files => return Err(Error(KEPT.into())),
        Some(_) if !also.is_empty() => return Err(Error(ONE_PART.into())),
        Some(part) => one_part(window, mask, message, part)?,
    };
    let mut said = piece(&opened, from.unwrap_or(0));
    for message in also {
        said += SEPARATE;
        said += &piece(&whole(window, mask, files, message)?, 0);
    }
    Ok(said)
}

const NOT_HERE: &str = "(The text of this message is not on this computer yet. Download it with remote_search, with words from its subject or the address of its sender, and open it again.)";
const KEPT: &str = "The text of attached files may not be read: the user has not allowed it.";

fn whole(window: &Window, mask: &mut Mask, files: bool, message: i64) -> Result<String> {
    let found = find(
        window,
        mask,
        &format!("SELECT from_name, from_address, recipients, cc, date, subject, attachments, text FROM mail WHERE id = {message}"),
        1,
    )?;
    let row = found.rows.first().ok_or_else(|| Error(format!("Message {message} is not available.")))?;
    let mut hidden = hide(mask, &row.iter().map(text).collect::<Vec<_>>()).into_iter();
    let [name, address, to, cc, date, subject, attached, body] = std::array::from_fn(|_| hidden.next().unwrap_or_default());
    let mut head = format!("From: {name} <{address}>\n");
    for (what, value) in [("To", &to), ("Cc", &cc), ("Date", &date), ("Subject", &subject), ("Attached files", &attached)] {
        if !value.is_empty() {
            head += &format!("{what}: {value}\n");
        }
    }
    let head = format!("{head}\n{}", if row[7] == Value::Null { NOT_HERE } else { &body });
    Ok(match (attached.is_empty(), files) {
        (true, _) => head,
        (_, false) => format!("{head}\n\n{KEPT}"),
        _ => format!("{head}\n\n{}", outline(window, mask, message)?),
    })
}

fn outline(window: &Window, mask: &mut Mask, message: i64) -> Result<String> {
    let found = find(window, mask, &format!("SELECT part, name, page, text FROM files WHERE message = {message} ORDER BY part"), usize::MAX)?;
    if found.rows.is_empty() {
        return Ok("No text could be read from the attached files.".into());
    }
    let names: Vec<String> = found.rows.iter().map(|row| title(&text(&row[1]), &text(&row[2]))).collect();
    let starts: Vec<String> = found.rows.iter().map(|row| text(&row[3])).collect();
    let mut said = "The attached files, each part with its first words. Open a part to read it:".to_string();
    for ((row, name), start) in found.rows.iter().zip(hide(mask, &names)).zip(hide(mask, &starts)) {
        said += &format!("\npart {}: {name}: {}", text(&row[0]), clip(&one_line(&start), FIRST, usize::MAX));
    }
    Ok(said)
}

fn one_part(window: &Window, mask: &mut Mask, message: i64, part: i64) -> Result<String> {
    let found = find(window, mask, &format!("SELECT name, page, text FROM files WHERE message = {message} AND part = {part}"), 1)?;
    let row = found.rows.first().ok_or_else(|| Error(format!("Message {message} has no part {part} that can be read.")))?;
    Ok(mask.hide(&format!("{} (message {message})\n\n{}", title(&text(&row[0]), &text(&row[1])), text(&row[2]))))
}

/// What was opened, read from the text it gave: the subject of a message, or the name of a file.
pub(super) fn title_of(opened: &str, part: bool) -> &str {
    match part {
        true => opened.lines().next().and_then(|line| line.rsplit_once(" (message ")).map_or("", |(title, _)| title),
        false => opened.lines().take_while(|line| !line.is_empty()).find_map(|line| line.strip_prefix("Subject: ")).unwrap_or(""),
    }
}

fn title(name: &str, page: &str) -> String {
    if page.is_empty() { name.to_string() } else { format!("{name}, page {page}") }
}

/// As much of a text from one letter on as fits, saying how to go on.
fn piece(text: &str, from: usize) -> String {
    let piece: String = text.chars().skip(from).take(MOST).collect();
    let until = from + piece.chars().count();
    if text.chars().count() <= until {
        return piece;
    }
    format!("{piece}\n\n(Cut here. To read on, open it again with \"from\": {until}.)")
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::super::super::evaluation::{add, attach, empty, mailbox, Mail, OMAR};
    use super::super::tests::{desk, run, said};
    use super::*;
    use crate::db;

    fn open(conn: &Connection, inputs: serde_json::Value) -> String {
        said(run(conn, &mut desk(conn), "open", inputs))
    }

    fn with_files() -> Connection {
        let conn = mailbox();
        db::set_setting(&conn, "ai_files", "on").unwrap();
        for (page, text) in [(1, "Tenancy\nBetween Lena and Katy"), (2, "Rent\nThe rent is 900 francs.")] {
            attach(&conn, 5, "contract.pdf", Some(page), text);
        }
        attach(&conn, 5, "notes.txt", None, "Keys are with the neighbour.");
        conn
    }

    #[test]
    fn a_message_opens_with_its_text_and_an_outline_of_its_files() {
        assert_eq!(open(&with_files(), json!({ "message": 5 })), "\
            From: [NAME_1] [NAME_2] <[EMAIL_1]>\nTo: [NAME_3] [NAME_4]\nDate: 2026-11-10 12:00:00\nSubject: Mietvertrag\n\
            Attached files: contract.pdf, notes.txt\n\nDer Mietvertrag liegt bei.\n\n\
            The attached files, each part with its first words. Open a part to read it:\n\
            part 1: contract.pdf, page 1: Tenancy Between [NAME_1] and [NAME_3]\n\
            part 2: contract.pdf, page 2: Rent The rent is 900 francs.\n\
            part 3: notes.txt: Keys are with the neighbour.");
    }

    #[test]
    fn several_messages_open_in_one_call_each_whole_after_the_last() {
        let conn = with_files();
        let one = open(&conn, json!({ "message": 5 }));
        let both = open(&conn, json!({ "message": 5, "also": [5] }));
        assert_eq!(both, format!("{one}{SEPARATE}{one}"));
        assert!(tool(true).inputs["properties"]["also"]["type"] == "array");
        let error = run(&conn, &mut desk(&conn), "open", json!({ "message": 5, "part": 2, "also": [5] })).unwrap_err();
        assert_eq!(error.0, ONE_PART);
    }

    #[test]
    fn a_part_opens_alone() {
        let conn = with_files();
        assert_eq!(open(&conn, json!({ "message": 5, "part": 2 })), "contract.pdf, page 2 (message 5)\n\nRent\nThe rent is 900 francs.");
        assert_eq!(open(&conn, json!({ "message": 5, "part": 3 })), "notes.txt (message 5)\n\nKeys are with the neighbour.");
        let error = run(&conn, &mut desk(&conn), "open", json!({ "message": 5, "part": 4 })).unwrap_err();
        assert_eq!(error.0, "Message 5 has no part 4 that can be read.");
    }

    #[test]
    fn files_whose_text_stays_here_are_named_and_not_read() {
        let conn = mailbox();
        attach(&conn, 5, "contract.pdf", Some(1), "The rent is 900 francs.");
        let opened = open(&conn, json!({ "message": 5 }));
        assert!(opened.ends_with("Attached files: contract.pdf\n\nDer Mietvertrag liegt bei.\n\nThe text of attached files may not be read: the user has not allowed it."), "{opened}");
        assert!(!open(&conn, json!({ "message": 1 })).contains("attached files"));
    }

    #[test]
    fn a_text_that_is_not_downloaded_yet_is_not_passed_off_as_empty() {
        let conn = empty();
        add(&conn, Mail { id: 1, thread: "t", day: "2026-12-01", from: OMAR, to: "Katy Reid", subject: "Receipt", body: "", folder: 10 });
        attach(&conn, 1, "receipt.pdf", None, "900 francs.");
        let opened = open(&conn, json!({ "message": 1 }));
        assert!(opened.contains("Subject: Receipt\nAttached files: receipt.pdf\n\n(The text of this message is not on this computer yet. Download it with remote_search"), "{opened}");
        assert!(!open(&mailbox(), json!({ "message": 1 })).contains("not on this computer"));
    }

    #[test]
    fn a_long_message_opens_in_pieces_that_join_without_a_gap() {
        let conn = empty();
        let body: String = (0..6_000).map(|n| format!("word{n} ")).collect();
        add(&conn, Mail { id: 1, thread: "t", day: "2026-12-01", from: OMAR, to: "Katy Reid", subject: "Long", body: &body, folder: 10 });
        let mut whole = String::new();
        let mut from = 0;
        for _ in 0..5 {
            let opened = open(&conn, json!({ "message": 1, "from": from }));
            let Some((piece, rest)) = opened.split_once("\n\n(Cut here. ") else {
                whole.push_str(&opened);
                break;
            };
            whole.push_str(piece);
            from = rest.split("\"from\": ").nth(1).unwrap().trim_end_matches(|c: char| !c.is_ascii_digit()).parse().unwrap();
            assert_eq!(from, whole.chars().count());
        }
        assert!(whole.ends_with(body.trim_end()), "{}", whole.len());
        assert!(from > 0, "it took more than one");
    }
}
