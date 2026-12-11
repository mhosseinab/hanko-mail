//! Search: what the search box finds, and the ranked look-up the assistant answers questions from.

use rusqlite::{params, Connection, OptionalExtension};

use super::rows::{summary, SUMMARY};
use crate::error::Result;
use crate::model::*;

/// Search everything stored locally, newest first. The query may use operators
/// (see search.rs). `now` is passed in so the date filters can be tested.
pub fn search(
    conn: &Connection,
    query: &str,
    filters: &SearchFilters,
    now: chrono::DateTime<chrono::Utc>,
    limit: u32,
) -> Result<Vec<MessageSummary>> {
    use rusqlite::types::Value;
    let parsed = crate::search::parse(query);
    if parsed.is_empty() {
        return Ok(Vec::new());
    }
    let years_ago = |n: u32| {
        now.checked_sub_months(chrono::Months::new(12 * n))
            .unwrap_or(now)
            .timestamp()
    };
    let (chip_after, chip_before): (Option<i64>, Option<i64>) = match filters.date.as_str() {
        "past-year" => (Some(years_ago(1)), None),
        "older-1y" => (None, Some(years_ago(1))),
        "older-2y" => (None, Some(years_ago(2))),
        "custom" => (filters.after, filters.before),
        _ => (None, None),
    };
    let mut sql = String::from(SUMMARY);
    let mut wheres: Vec<String> = Vec::new();
    let mut values: Vec<Value> = Vec::new();
    let mut bind = |clause: &str, value: Value, wheres: &mut Vec<String>| {
        values.push(value);
        wheres.push(clause.replace('?', &format!("?{}", values.len())));
    };
    if let Some(fts) = &parsed.fts {
        sql.push_str(" JOIN search_index s ON s.rowid = m.id");
        bind(
            "search_index MATCH ?",
            Value::Text(fts.clone()),
            &mut wheres,
        );
    }
    if let Some(account) = filters.account_id {
        bind("m.account_id = ?", Value::Integer(account), &mut wheres);
    }
    // The chips and the typed operators both narrow the range; the tighter bound wins.
    let after = [chip_after, parsed.after].into_iter().flatten().max();
    let before = [chip_before, parsed.before].into_iter().flatten().min();
    if let Some(after) = after {
        bind("m.date >= ?", Value::Integer(after), &mut wheres);
    }
    if let Some(before) = before {
        bind("m.date < ?", Value::Integer(before), &mut wheres);
    }
    if let Some(folder) = &parsed.folder {
        bind(
            "(f.name LIKE ? OR f.role = lower(?))",
            Value::Text(folder.clone()),
            &mut wheres,
        );
    }
    if filters.has_attachment || parsed.has_attachment {
        wheres.push("m.has_attachment = 1".into());
    }
    if parsed.unread {
        wheres.push("m.unread = 1".into());
    }
    if parsed.flagged {
        wheres.push("m.flagged = 1".into());
    }
    sql.push_str(&format!(
        " WHERE {} ORDER BY m.date DESC LIMIT {limit}",
        wheres.join(" AND ")
    ));
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(values), summary)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The messages that best match any of `words`, best match first, for answering a question
/// from mail. `sender` narrows them to mail from a name or address that starts so, and
/// `after`/`before` (Unix seconds) to a time. Deleted mail, junk and drafts are left out; a
/// message filed in several folders is listed once.
pub fn search_ranked(
    conn: &Connection,
    words: &[String],
    sender: &str,
    after: Option<i64>,
    before: Option<i64>,
    limit: u32,
) -> Result<Vec<MessageSummary>> {
    let quoted = |word: &str| format!("\"{}\"*", word.replace('"', "\"\""));
    let mut query = words
        .iter()
        .map(|word| quoted(word))
        .collect::<Vec<_>>()
        .join(" OR ");
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if !sender.trim().is_empty() {
        query = format!("({query}) AND sender : {}", quoted(sender.trim()));
    }
    // The index ranks; folders and dates are checked after, one message at a time, since a
    // ranked query cannot also group the copies of a message.
    let mut ranked = conn.prepare(
        "SELECT rowid FROM search_index WHERE search_index MATCH ?1 ORDER BY rank LIMIT 200",
    )?;
    let ids: Vec<i64> = ranked
        .query_map([query], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut one = conn.prepare(&format!("{SUMMARY} WHERE m.id = ?1 AND m.date >= ?2 AND m.date < ?3 AND f.role NOT IN ('trash', 'junk', 'drafts') LIMIT 1"))?;
    let mut found = Vec::new();
    for id in ids {
        if let Some(message) = one
            .query_row(
                params![id, after.unwrap_or(i64::MIN), before.unwrap_or(i64::MAX)],
                summary,
            )
            .optional()?
        {
            found.push(message);
            if found.len() == limit as usize {
                break;
            }
        }
    }
    Ok(found)
}
