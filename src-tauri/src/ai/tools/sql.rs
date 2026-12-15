//! The tool that runs one query of the model over the mail.

use std::sync::OnceLock;

use regex::{Captures, Regex};
use rusqlite::types::Value;
use serde::Deserialize;
use serde_json::json;

use super::super::agent::Tool;
use super::super::text::clip;
use super::{find, hide, read, text, MOST};
use crate::db::{Window, FUNCTIONS};
use crate::error::{Error, Result};
use crate::guard::Mask;

/// The most rows one query gives back.
const ROWS: usize = 200;
/// The most letters of one value.
const LONGEST: usize = 600;

/// What the model may look at, for both the tables there are.
const ABOUT: &str = "Runs one SQLite SELECT over the mail on this computer. Use it to find messages, to list them, and to count or add up.

Table mail, one row for each message:
id, thread (the same for all messages of a conversation), account (the user's own address it belongs to), date ('YYYY-MM-DD HH:MM:SS', local time), from_name, from_address, recipients, cc, subject, text (what the sender wrote, without the quoted messages below it), folders, unread, flagged (both 0 or 1), attachments (the names of the attached files), words.
";

const FILES: &str = "
Table files, one row for each part of an attached file, which is a page or a piece of it:
message (the id in mail), part (its number, for the tool open), name (of the file), page, text, words.
";

const RULES: &str = "
Find by words with the column words, which is an FTS5 index: words MATCH 'invoice AND (paid OR payment)'. It knows AND, OR, NOT, NEAR, \"exact phrase\" and prefix*. It is the fastest way to search; LIKE on text is slow. Mail may be in any language, so try other words, other languages and word beginnings before you say that something is not there. MATCH cannot stand beside other conditions with OR: write the OR inside its text, or id IN (SELECT id FROM mail WHERE words MATCH '…') OR ….
Put names and placeholders such as [NAME_1] inside single quotes, as in from_name LIKE '%[NAME_1]%'. In MATCH put them in double quotes too: words MATCH '\"[EMAIL_1]\"'.
Text cannot be cut or joined.";

pub(super) fn tool(files: bool) -> Tool {
    Tool {
        name: "sql",
        about: format!(
            "{ABOUT}{}{RULES} The only functions are {}. At most {ROWS} rows come back, with how many there were, and a long text is cut after {LONGEST} letters: read it with the tool open.",
            if files { FILES } else { "" },
            FUNCTIONS.join(", ")
        ),
        inputs: json!({
            "type": "object",
            "properties": { "query": { "type": "string", "description": "One SELECT statement." } },
            "required": ["query"],
        }),
    }
}

#[derive(Deserialize)]
struct Inputs {
    query: String,
}

/// The words a query looks for, for the user. Empty when it looks for none.
pub(super) fn words(query: &str) -> String {
    let looked_for = Regex::new(r"(?i)\b(?:match|like)\s+'((?:[^']|'')*)'").expect("a pattern that is tested");
    let mut words: Vec<String> = Vec::new();
    for found in looked_for.captures_iter(query) {
        let found = found[1].replace("''", "'").replace(['%', '"'], "").trim().to_string();
        if !found.is_empty() && !words.contains(&found) {
            words.push(found);
        }
    }
    words.join(", ")
}

pub(super) fn run(window: &Window, mask: &mut Mask, inputs: serde_json::Value) -> Result<String> {
    let Inputs { query } = read(inputs)?;
    let found = find(window, mask, &shown(&query, mask)?, ROWS)?;
    if found.total == 0 {
        return Ok("No rows. If you expected some, try other words, or fewer conditions.".into());
    }
    // A column without a name of its own is called as the query says, details and all.
    let names = found.columns.into_iter().map(Value::Text).collect();
    let rows: Vec<Vec<Value>> = std::iter::once(names).chain(found.rows).collect();
    let mut hidden = hide(mask, &rows.iter().flatten().map(text).collect::<Vec<_>>()).into_iter();
    let mut said = String::new();
    let mut fit = 0;
    for (n, row) in rows.iter().enumerate() {
        let line = json!(row.iter().zip(&mut hidden).map(|(value, hidden)| cell(value, hidden)).collect::<Vec<_>>()).to_string();
        if n > 1 && said.chars().count() + line.chars().count() > MOST {
            break;
        }
        said += &line;
        said.push('\n');
        fit = n;
    }
    Ok(said + &match found.total {
        1 => "1 row.".to_string(),
        total if total == fit => format!("{total} rows."),
        total => format!("Only rows 1 to {fit} of {total} fit. Count and add up in SQL, or fetch the others with ORDER BY, LIMIT and OFFSET."),
    })
}

fn cell(value: &Value, hidden: String) -> serde_json::Value {
    match value {
        Value::Null => serde_json::Value::Null,
        Value::Integer(number) if hidden == number.to_string() => json!(number),
        Value::Real(number) if hidden == number.to_string() => json!(number),
        _ if hidden.chars().count() > LONGEST => json!(clip(&hidden, LONGEST, usize::MAX) + "… (cut)"),
        _ => json!(hidden),
    }
}

/// The query with the hidden details put back, which is safe only inside a text in single quotes.
pub(super) fn shown(query: &str, mask: &Mask) -> Result<String> {
    static PIECES: OnceLock<Regex> = OnceLock::new();
    static PLACEHOLDER: OnceLock<Regex> = OnceLock::new();
    let pieces = PIECES.get_or_init(|| {
        Regex::new(r#"'(?:[^']|'')*'|"(?:[^"]|"")*"|`(?:[^`]|``)*`|\[[^\]]*\]|--[^\n]*|/\*(?s:.*?)\*/|\|\||;"#).unwrap()
    });
    let placeholder = PLACEHOLDER.get_or_init(|| Regex::new(r"\[[A-Z]+_\d+\]").unwrap());
    let mut wrong = None;
    // A zero byte stands for the end of the statement.
    let query = pieces.replace_all(query, |piece: &Captures| {
        let piece = &piece[0];
        if let Some(inside) = piece.strip_prefix('\'') {
            return format!("'{}'", mask.show(&inside[..inside.len() - 1].replace("''", "'")).replace('\'', "''"));
        }
        if piece == ";" {
            return "\0".into();
        }
        if piece.starts_with("--") || piece.starts_with("/*") {
            return " ".into();
        }
        if piece == "||" {
            wrong.get_or_insert("Text cannot be joined with ||. Select the columns one by one.".to_string());
        } else if let Some(name) = placeholder.find(piece) {
            wrong.get_or_insert(format!("Put {} inside single quotes.", name.as_str()));
        }
        piece.to_string()
    });
    let query = query.trim_end_matches(|c: char| c == '\0' || c.is_whitespace());
    if query.contains('\0') {
        wrong.get_or_insert("Only a single SELECT can be run.".to_string());
    }
    wrong.map_or(Ok(query.to_string()), |wrong| Err(Error(wrong)))
}

/// How many rows a search gave, in a few words, from the end of what it said.
pub(super) fn found(said: &str) -> String {
    let last = said.lines().last().unwrap_or_default();
    last.split('.').next().unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::super::super::evaluation::{add, empty, mailbox, Mail, OMAR};
    use super::super::tests::{desk, met_omar, run, said};
    use super::super::Desk;
    use super::*;

    fn ask(conn: &Connection, desk: &mut Desk, query: &str) -> Result<String> {
        run(conn, desk, "sql", json!({ "query": query }))
    }

    #[test]
    fn the_words_of_a_query_are_told_once_and_without_its_signs() {
        assert_eq!(words("SELECT id FROM mail WHERE words MATCH '\"paid invoice\"' OR subject LIKE '%O''Neill%' OR cc like '%O''Neill%'"), "paid invoice, O'Neill");
        assert_eq!(words("SELECT count(*) FROM mail WHERE unread = 1"), "");
    }

    #[test]
    fn a_query_gives_its_columns_its_rows_and_how_many_there_are() {
        let conn = mailbox();
        let found = said(ask(&conn, &mut desk(&conn), "SELECT id, subject, text, 1.5, NULL FROM mail WHERE id IN (3, 7) ORDER BY id;"));
        assert_eq!(found, "[\"id\",\"subject\",\"text\",\"1.5\",\"NULL\"]\n\
            [3,\"Re: Boat trip on Saturday\",\"The price is 45 francs each. Please pay by Friday.\",1.5,null]\n\
            [7,\"Встреча\",\"Встреча перенесена на четверг в десять часов.\",1.5,null]\n\
            2 rows.");
        let none = said(ask(&conn, &mut desk(&conn), "SELECT id FROM mail WHERE words MATCH 'zeppelin'"));
        assert!(none.starts_with("No rows."), "{none}");
    }

    #[test]
    fn words_and_another_condition_are_joined_with_or_as_the_model_is_told() {
        let conn = mailbox();
        let refused = ask(&conn, &mut desk(&conn), "SELECT id FROM mail WHERE words MATCH 'friday' OR id = 7");
        assert!(refused.is_err(), "the hint is needed no more");
        let found = said(ask(&conn, &mut desk(&conn), "SELECT id FROM mail WHERE id IN (SELECT id FROM mail WHERE words MATCH 'friday') OR id = 7"));
        assert!(found.contains("\n[3]\n") && found.contains("\n[7]\n"), "{found}");
    }

    #[test]
    fn names_are_hidden_in_the_rows_and_put_back_in_the_query() {
        let conn = mailbox();
        let mut desk = met_omar(&conn);
        for query in [
            "SELECT from_name, from_address FROM mail WHERE from_name = '[NAME_1] [NAME_2]' LIMIT 1",
            "SELECT from_name, from_address FROM mail WHERE from_address = '[EMAIL_1]' LIMIT 1",
            "SELECT from_name, from_address FROM mail WHERE words MATCH '\"[EMAIL_1]\"' LIMIT 1",
        ] {
            let found = said(ask(&conn, &mut desk, query));
            assert!(found.contains("[\"[NAME_1] [NAME_2]\",\"[EMAIL_1]\"]"), "{query}: {found}");
        }
    }

    #[test]
    fn a_detail_is_put_back_inside_its_quotes_and_the_rest_stays_as_it_is() {
        let mut mask = Mask::default();
        assert_eq!(mask.hide("omar@haddad.example"), "[EMAIL_1]");
        assert_eq!(said(shown("SELECT 'it''s [EMAIL_1]', 'it''s'", &mask)), "SELECT 'it''s omar@haddad.example', 'it''s'");
    }

    #[test]
    fn a_column_called_after_a_detail_is_hidden_too() {
        let conn = mailbox();
        let mut desk = met_omar(&conn);
        let found = said(ask(&conn, &mut desk, "SELECT from_name = '[NAME_1]' FROM mail WHERE id = 1"));
        assert!(found.contains("[NAME_1]") && !found.contains("Omar"), "{found}");
    }

    #[test]
    fn a_placeholder_outside_single_quotes_is_refused_instead_of_finding_nothing() {
        let conn = mailbox();
        let mut desk = met_omar(&conn);
        for query in ["SELECT id FROM mail WHERE from_name = [NAME_1]", "SELECT id FROM mail WHERE from_name = \"[NAME_1]\""] {
            let error = ask(&conn, &mut desk, query).unwrap_err();
            assert_eq!(error.0, "Put [NAME_1] inside single quotes.", "{query}");
        }
    }

    #[test]
    fn text_is_never_joined_and_only_one_statement_runs() {
        let conn = mailbox();
        let mut desk = desk(&conn);
        assert!(ask(&conn, &mut desk, "SELECT 'x' || from_name FROM mail").unwrap_err().0.contains("||"));
        assert!(ask(&conn, &mut desk, "SELECT from_name /* ' */ || 'x' FROM mail").unwrap_err().0.contains("||"));
        assert_eq!(ask(&conn, &mut desk, "SELECT 1; SELECT 2").unwrap_err().0, "Only a single SELECT can be run.");
        let found = said(ask(&conn, &mut desk, "SELECT count(*) FROM mail WHERE text LIKE '%a;b||c%' -- a ; and a ||\n;"));
        assert!(found.contains("\n[0]\n"), "{found}");
    }

    #[test]
    fn a_detail_is_hidden_before_a_long_text_is_cut() {
        let conn = empty();
        // The address begins right before the cut.
        let body = format!("{}omar@haddad.example and more", "a ".repeat(LONGEST / 2 - 2));
        add(&conn, Mail { id: 1, thread: "t", day: "2026-12-01", from: OMAR, to: "Katy Reid", subject: "Long", body: &body, folder: 10 });
        let found = said(ask(&conn, &mut desk(&conn), "SELECT text FROM mail"));
        assert!(found.contains("… (cut)\"]") && !found.contains("omar"), "{found}");
    }

    #[test]
    fn rows_that_do_not_fit_are_counted() {
        let conn = empty();
        for id in 1..=300 {
            add(&conn, Mail { id, thread: "t", day: "2026-12-01", from: OMAR, to: "Katy Reid", subject: "Long", body: &"word ".repeat(80), folder: 10 });
        }
        let found = said(ask(&conn, &mut desk(&conn), "SELECT id, text FROM mail ORDER BY id"));
        assert!(found.chars().count() < MOST + 300, "{}", found.chars().count());
        let rows = found.lines().count() - 2;
        assert!(rows > 10 && rows < 300);
        assert!(found.ends_with(&format!("Only rows 1 to {rows} of 300 fit. Count and add up in SQL, or fetch the others with ORDER BY, LIMIT and OFFSET.")), "{found}");
    }
}
