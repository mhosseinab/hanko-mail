//! Search: what the search box finds.

use rusqlite::types::Value;
use rusqlite::Connection;

use super::file_search::{found_by_files, matched_files};
use super::rows::{summary, SUMMARY};
use crate::error::Result;
use crate::model::*;
use crate::search::Parsed;

/// A page and one extra hit to tell the reader when there are more.
pub fn search_page(conn: &Connection, query: &str, filters: &SearchFilters, offset: u32) -> Result<Vec<MessageSummary>> {
    let hits = search(conn, query, filters, chrono::Utc::now(), offset.saturating_add(301))?;
    Ok(hits.into_iter().skip(offset as usize).collect())
}

/// Search everything stored locally, the text of attached files included, newest first. The query
/// may use operators (see search.rs). `now` is passed in so the date filters can be tested.
pub fn search(
    conn: &Connection,
    query: &str,
    filters: &SearchFilters,
    now: chrono::DateTime<chrono::Utc>,
    limit: u32,
) -> Result<Vec<MessageSummary>> {
    let parsed = crate::search::parse(query);
    if parsed.is_empty() {
        return Ok(Vec::new());
    }
    let by_files = found_by_files(conn, &parsed.terms, parsed.operators.as_deref())?;
    // The messages that have every word themselves, and those that have them only with their files.
    let places = match &parsed.fts {
        None => vec![("", "?1 IS NULL", Value::Null)],
        Some(fts) => vec![
            (" JOIN search_index s ON s.rowid = m.id", "search_index MATCH ?1", Value::Text(fts.clone())),
            ("", "m.id IN (SELECT value FROM json_each(?1))", Value::Text(serde_json::json!(by_files).to_string())),
        ],
    };
    let mut list = Vec::new();
    for (join, found, value) in places {
        let (wheres, values) = conditions(&parsed, filters, now, value);
        let sql = format!("{SUMMARY}{join} WHERE {} ORDER BY m.date DESC, m.id DESC LIMIT {limit}", [vec![found.into()], wheres].concat().join(" AND "));
        for row in conn.prepare(&sql)?.query_map(rusqlite::params_from_iter(values), summary)? {
            list.push(row?);
        }
    }
    list.sort_by_key(|m| std::cmp::Reverse((m.date,m.id)));
    list.dedup_by_key(|m| m.id);
    list.truncate(limit as usize);
    let ids: Vec<i64> = list.iter().map(|m| m.id).collect();
    let files = matched_files(conn, &ids, &parsed.terms)?;
    for message in &mut list {
        message.matched_file = files.get(&message.id).cloned();
    }
    Ok(list)
}

/// Every condition but the words, and the values all of them are bound to: `found` is `?1`, which
/// says what the words found.
fn conditions(parsed: &Parsed, filters: &SearchFilters, now: chrono::DateTime<chrono::Utc>, found: Value) -> (Vec<String>, Vec<Value>) {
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
    let mut wheres: Vec<String> = Vec::new();
    let mut values: Vec<Value> = vec![found];
    let mut bind = |clause: &str, value: Value, wheres: &mut Vec<String>| {
        values.push(value);
        wheres.push(clause.replace('?', &format!("?{}", values.len())));
    };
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
    (wheres, values)
}
