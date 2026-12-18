//! Messages: listing a folder or a conversation, reading one, flags, moves, snooze and categories.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;

use super::auth_server;
use super::rows::{summary, SUMMARY};
use crate::error::Result;
use crate::model::*;

/// Apply server flags. Returns true when something changed.
pub fn update_flags(
    conn: &Connection,
    folder_id: i64,
    uid: u32,
    unread: bool,
    flagged: bool,
) -> Result<bool> {
    let changed = conn.execute(
        "UPDATE messages SET unread = ?3, flagged = ?4
          WHERE id IN (SELECT message_id FROM message_folders WHERE folder_id = ?1 AND uid = ?2)
            AND (unread != ?3 OR flagged != ?4)",
        params![folder_id, uid, unread, flagged],
    )?;
    Ok(changed > 0)
}

pub fn set_local_flags(
    conn: &Connection,
    id: i64,
    unread: Option<bool>,
    flagged: Option<bool>,
    pinned: Option<bool>,
) -> Result<()> {
    conn.execute(
        "UPDATE messages SET unread = coalesce(?2, unread), flagged = coalesce(?3, flagged), pinned = coalesce(?4, pinned) WHERE id = ?1",
        params![id, unread, flagged, pinned],
    )?;
    Ok(())
}

// ---------- messages: reading ----------

/// Passed as a folder id to list the inboxes of every account together.
pub const ALL_INBOXES: i64 = -1;
/// Unified views across accounts (E1), addressed like the unified inbox: flagged mail
/// anywhere but Trash and Junk, snoozed mail, and each account's folder of one role.
pub const ALL_FLAGGED: i64 = -2;
pub const ALL_SNOOZED: i64 = -3;
pub const ALL_SENT: i64 = -4;
pub const ALL_DRAFTS: i64 = -5;
pub const ALL_ARCHIVE: i64 = -6;
pub const ALL_TRASH: i64 = -7;
/// Inbox mail from priority senders, in every account.
pub const ALL_PRIORITY: i64 = -9;
/// Every unanswered reminder, including future ones on Today.
pub const ALL_TRACKED: i64 = -16;
/// Sent mail whose follow-up reminder fired with no reply yet, in every account.
pub const ALL_FOLLOW_UP: i64 = -10;
/// Mail with a deadline, anywhere but Trash and Junk, once per message.
pub const ALL_DUE: i64 = -11;
/// Gatekeeper's Screener: first messages from people not yet allowed, in every account.
pub const ALL_SCREENER: i64 = -12;
/// Inbox mail of one kind (db/kinds.rs), in every account: newsletters, and notifications
/// (frame 7). Not from priority senders, who are always Focused. -13 is the interface's Today.
pub const ALL_NEWSLETTERS: i64 = -14;
pub const ALL_NOTICES: i64 = -15;

/// Mail whose sender is on the "priority_senders" list: an address, or "@domain" with its
/// subdomains (as blocked senders are matched).
/// Such mail is always Focused, whatever was stored when it arrived.
const FROM_PRIORITY: &str = "EXISTS (SELECT 1 FROM settings s, json_each(s.value) j
      WHERE s.key = 'priority_senders' AND (lower(m.from_address) = j.value
        OR (substr(j.value, 1, 1) = '@' AND (lower(m.from_address) LIKE '%' || j.value
          OR lower(m.from_address) LIKE '%.' || substr(j.value, 2)))))";

/// The SQL condition for "in this folder"; `?1` is the folder id and `?5` the time now.
fn in_folder(folder_id: i64) -> &'static str {
    // `?1 < 0` keeps the parameter used, so every view binds the same list.
    match folder_id {
        ALL_INBOXES => "f.role = 'inbox' AND ?1 < 0",
        // One row per message: a flagged message in several folders (Gmail's labels) counts once.
        ALL_FLAGGED => {
            "m.flagged = 1 AND ?1 < 0 AND f.role NOT IN ('trash', 'junk')
             AND mf.folder_id = (SELECT min(mf2.folder_id) FROM message_folders mf2 JOIN folders f2 ON f2.id = mf2.folder_id
                                  WHERE mf2.message_id = m.id AND f2.role NOT IN ('trash', 'junk'))"
        }
        ALL_SNOOZED => {
            "m.snoozed_until > ?5 AND ?1 < 0
             AND mf.folder_id = (SELECT min(mf2.folder_id) FROM message_folders mf2 WHERE mf2.message_id = m.id)"
        }
        ALL_SENT => "f.role = 'sent' AND ?1 < 0",
        ALL_DRAFTS => "f.role = 'drafts' AND ?1 < 0",
        ALL_ARCHIVE => "f.role = 'archive' AND ?1 < 0",
        ALL_TRASH => "f.role = 'trash' AND ?1 < 0",
        ALL_PRIORITY | ALL_NEWSLETTERS | ALL_NOTICES => "f.role = 'inbox' AND ?1 < 0",
        ALL_FOLLOW_UP | ALL_TRACKED => "f.role = 'sent' AND ?1 < 0",
        ALL_SCREENER => "f.role = 'inbox' AND ?1 < 0 AND m.screened = 1",
        ALL_DUE => {
            "EXISTS (SELECT 1 FROM deadlines d WHERE d.message_id = m.id) AND ?1 < 0 AND f.role NOT IN ('trash', 'junk')
             AND mf.folder_id = (SELECT min(mf2.folder_id) FROM message_folders mf2 JOIN folders f2 ON f2.id = mf2.folder_id
                                  WHERE mf2.message_id = m.id AND f2.role NOT IN ('trash', 'junk'))"
        }
        _ => "mf.folder_id = ?1",
    }
}

/// The order of a list (E2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "ListSort")
)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Newest,
    Oldest,
}

/// What a list is sorted by; ties fall back to the newest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "ListSortBy")
)]
#[serde(rename_all = "lowercase")]
pub enum SortBy {
    #[default]
    Date,
    From,
    Subject,
    Size,
    Flag,
}

impl SortBy {
    /// The SQL value sorted on; `None` for the date, which has its own index.
    fn key(self) -> Option<&'static str> {
        match self {
            SortBy::Date => None,
            SortBy::From => Some("lower(coalesce(nullif(m.from_name, ''), m.from_address, ''))"),
            SortBy::Subject => Some("lower(coalesce(m.subject, ''))"),
            SortBy::Size => Some("m.size"),
            SortBy::Flag => Some("m.flagged"),
        }
    }
}

/// One page of a folder, newest first. `focused` filters the Focused / Other tabs.
/// Snoozed messages stay hidden until `now` passes their time.
pub fn list_messages(
    conn: &Connection,
    folder_id: i64,
    focused: Option<bool>,
    limit: u32,
    offset: u32,
    now: i64,
) -> Result<Vec<MessageSummary>> {
    list_filtered(conn, folder_id, focused, None, limit, offset, now)
}

/// `list_messages`, optionally narrowed to "unread" or "flagged" mail.
pub fn list_filtered(
    conn: &Connection,
    folder_id: i64,
    focused: Option<bool>,
    only: Option<&str>,
    limit: u32,
    offset: u32,
    now: i64,
) -> Result<Vec<MessageSummary>> {
    list_sorted(
        conn,
        folder_id,
        focused,
        only,
        Sort::Newest,
        limit,
        offset,
        now,
    )
}

/// Only an unsplit inbox separates out the kind views. An explicit tab (?2) always
/// follows the same focus rule as the individual inbox, even for automatic senders.
fn kind_condition(conn: &Connection, folder_id: i64) -> Result<String> {
    Ok(match folder_id {
        ALL_NEWSLETTERS => format!(" AND m.kind = 'newsletter' AND NOT {FROM_PRIORITY}"),
        ALL_NOTICES => format!(" AND m.kind = 'notice' AND NOT {FROM_PRIORITY}"),
        ALL_INBOXES if crate::settings::separate_inbox_kinds(conn)? =>
            format!(" AND (?2 IS NOT NULL OR coalesce(m.kind, 'person') = 'person' OR {FROM_PRIORITY})"),
        _ => String::new(),
    })
}

// Build the set of answered rows once, even for a page spanning several inboxes.
// Each header stores IDs separated by spaces. Quote before splitting so punctuation
// stays literal. CROSS JOIN keeps the token lookup ahead of the indexed match on
// (account_id, mid), avoiding a rescan of the account per candidate.
const ANSWERED: &str = r#"WITH recent AS MATERIALIZED (
    SELECT x.id, x.account_id, lower(x.message_id) AS mid FROM accounts a CROSS JOIN messages x
    WHERE x.account_id = a.id AND x.date > ?5 - 7 * 86400 AND x.message_id IS NOT NULL
), answered AS MATERIALIZED (
    SELECT x.id FROM messages r
    CROSS JOIN json_each('[' || replace(json_quote(trim(coalesce(r.in_reply_to,'') || ' ' || coalesce(r.refs,''))), ' ', '","') || ']') token
    CROSS JOIN recent x ON x.account_id = r.account_id AND x.mid = lower(token.value) AND x.id != r.id
    WHERE r.refs IS NOT NULL OR r.in_reply_to IS NOT NULL
)"#;

/// "Your move": mail from a person, to you, in the last week, that nothing has answered yet: no
/// message since names it as the one it replies to, neither yours nor theirs.
fn your_move() -> String {
    let automatic: Vec<String> = super::kinds::AUTOMATIC.iter().map(|a| format!("lower(m.from_address) LIKE '{a}%'")).collect();
    format!(
        "m.date > ?5 - 7 * 86400 AND m.unsubscribe = '' AND NOT ({}) AND coalesce(m.message_id, '') != ''
         AND EXISTS (SELECT 1 FROM accounts a WHERE a.id = m.account_id AND lower(m.from_address) != lower(a.address)
               AND (instr(lower(', ' || m.to_addresses || ', ' || m.cc_addresses || ','), ' ' || lower(a.address) || ',') > 0
                 OR instr(lower(m.to_addresses || m.cc_addresses), '<' || lower(a.address) || '>') > 0))
         AND m.id NOT IN answered",
        automatic.join(" OR ")
    )
}

/// The optional WITH clause and condition shared by a page and the whole folder (E11).
pub(super) fn listing_where(conn: &Connection, folder_id: i64, only: Option<&str>) -> Result<(&'static str, String)> {
    // The snoozed view shows exactly what the others hide.
    let snoozed = if matches!(folder_id, ALL_SNOOZED | ALL_TRACKED) {
        "1"
    } else {
        "(m.snoozed_until IS NULL OR m.snoozed_until <= ?5)"
    };
    let priority = match folder_id {
        ALL_PRIORITY => format!(" AND {FROM_PRIORITY}"),
        ALL_TRACKED => format!(" AND EXISTS (SELECT 1 FROM follow_ups u WHERE u.account_id = m.account_id AND u.message_id = m.message_id AND NOT {})", super::follow_ups::REPLIED),
        ALL_FOLLOW_UP => format!(" AND EXISTS (SELECT 1 FROM follow_ups u WHERE u.account_id = m.account_id AND u.message_id = m.message_id AND u.fired = 1 AND NOT {})", super::follow_ups::REPLIED),
        _ => kind_condition(conn, folder_id)?,
    };
    let (prefix, yours) = if only == Some("your_move") {
        (ANSWERED, format!(" OR (?6 = 'your_move' AND {})", your_move()))
    } else {
        ("", String::new())
    };
    let condition = format!(
        "WHERE {}{priority} AND (?2 IS NULL OR (m.focused = 1 OR {FROM_PRIORITY}) = ?2) AND {snoozed} AND (m.screened = 0 OR f.role != 'inbox' OR ?1 = -12)
            AND NOT EXISTS (SELECT 1 FROM drafts d WHERE d.account_id = m.account_id AND d.message_id = m.message_id)
            AND (?6 IS NULL OR (?6 = 'unread' AND m.unread = 1) OR (?6 = 'flagged' AND m.flagged = 1)
                 OR (?6 = 'files' AND m.has_attachment = 1)
                 OR (?6 = 'priority' AND {FROM_PRIORITY}){yours}
                 OR (?6 = 'to_me' AND EXISTS (SELECT 1 FROM accounts a WHERE a.id = m.account_id
                      AND (instr(lower(', ' || m.to_addresses || ','), ' ' || lower(a.address) || ',') > 0
                        OR instr(lower(m.to_addresses), '<' || lower(a.address) || '>') > 0))))",
        in_folder(folder_id)
    );
    Ok((prefix, condition))
}

/// `list_filtered` in the order asked for.
#[allow(clippy::too_many_arguments)]
pub fn list_sorted(
    conn: &Connection,
    folder_id: i64,
    focused: Option<bool>,
    only: Option<&str>,
    sort: Sort,
    limit: u32,
    offset: u32,
    now: i64,
) -> Result<Vec<MessageSummary>> {
    list_ordered(conn, folder_id, focused, only, sort, SortBy::Date, limit, offset, now)
}

/// `list_sorted` by sender, subject, size or flag as well as by date.
#[allow(clippy::too_many_arguments)]
pub fn list_ordered(
    conn: &Connection,
    folder_id: i64,
    focused: Option<bool>,
    only: Option<&str>,
    sort: Sort,
    by: SortBy,
    limit: u32,
    offset: u32,
    now: i64,
) -> Result<Vec<MessageSummary>> {
    let mut stmt = conn.prepare(&ordered_sql(conn, folder_id, sort, by, only)?)?;
    let rows = stmt.query_map(
        params![folder_id, focused, limit, offset, now, only],
        summary,
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The query for one page of a folder: `?3` rows from `?4` on.
#[cfg(test)]
pub(super) fn page_sql(conn: &Connection, folder_id: i64, sort: Sort) -> Result<String> {
    ordered_sql(conn, folder_id, sort, SortBy::Date, None)
}

/// `page_sql` sorted by `by`.
fn ordered_sql(conn: &Connection, folder_id: i64, sort: Sort, by: SortBy, only: Option<&str>) -> Result<String> {
    let order = match sort {
        Sort::Newest => "DESC",
        Sort::Oldest => "ASC",
    };
    // Sorted by something else than the date, ties are newest first.
    let (key, by_date, then) = match by.key() {
        None => ("mf.date".to_string(), format!("mf.date {order}, mf.message_id {order}"), format!("sort_date {order}, sort_id {order}")),
        Some(key) => (key.to_string(), format!("{key} {order}, mf.date DESC, mf.message_id DESC"), format!("sort_key {order}, sort_date DESC, sort_id DESC")),
    };
    let (prefix, condition) = listing_where(conn, folder_id, only)?;
    let Some(role) = unified_role(folder_id) else {
        return Ok(format!(
            "{prefix} {SUMMARY} {condition} ORDER BY {by_date} LIMIT ?3 OFFSET ?4"
        ));
    };
    // Filtering on the role would read and sort every message of every such folder.
    // Instead take the first page of each folder from its date index, then merge those.
    let mut stmt = conn.prepare("SELECT id FROM folders WHERE role = ?1")?;
    let folders: Vec<i64> = stmt
        .query_map([role], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let columns = SUMMARY.replacen(
        " FROM messages m",
        &format!(", {key} AS sort_key, mf.date AS sort_date, mf.message_id AS sort_id FROM messages m"),
        1,
    );
    let rest = condition.replacen(in_folder(folder_id), "?1 < 0", 1);
    let pages: Vec<String> = folders
        .iter()
        .map(|id| {
            format!(
                "SELECT * FROM ({columns} {rest} AND mf.folder_id = {id}
                   ORDER BY {by_date} LIMIT ?3 + ?4)"
            )
        })
        .collect();
    if pages.is_empty() {
        return Ok(format!(
            "{SUMMARY} WHERE 0 AND ?1 AND ?2 AND ?3 AND ?4 AND ?5 AND ?6"
        ));
    }
    Ok(format!(
        "{prefix} {} ORDER BY {then} LIMIT ?3 OFFSET ?4",
        pages.join(" UNION ALL ")
    ))
}

/// The folder role a unified view shows, for the views that are exactly one role.
fn unified_role(folder_id: i64) -> Option<&'static str> {
    match folder_id {
        ALL_INBOXES | ALL_NEWSLETTERS | ALL_NOTICES => Some("inbox"),
        ALL_SENT => Some("sent"),
        ALL_DRAFTS => Some("drafts"),
        ALL_ARCHIVE => Some("archive"),
        ALL_TRASH => Some("trash"),
        _ => None,
    }
}

/// Every message id of a folder under a filter, not only the loaded page (E11: "Select all").
pub fn list_ids(
    conn: &Connection,
    folder_id: i64,
    focused: Option<bool>,
    only: Option<&str>,
    now: i64,
) -> Result<Vec<i64>> {
    let (prefix, condition) = listing_where(conn, folder_id, only)?;
    let sql = format!(
        "{prefix} SELECT m.id FROM messages m JOIN message_folders mf ON mf.message_id = m.id JOIN folders f ON f.id = mf.folder_id
         {condition} AND ?3 IS NULL AND ?4 IS NULL ORDER BY mf.date DESC, mf.message_id DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let none: Option<i64> = None;
    let rows = stmt.query_map(params![folder_id, focused, none, none, now, only], |r| {
        r.get(0)
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Pinned messages of a folder, regardless of paging.
pub fn list_pinned(
    conn: &Connection,
    folder_id: i64,
    focused: Option<bool>,
) -> Result<Vec<MessageSummary>> {
    // The unified views other than the inbox and its kinds have no pinned group.
    if folder_id < ALL_INBOXES && folder_id != ALL_NEWSLETTERS && folder_id != ALL_NOTICES {
        return Ok(Vec::new());
    }
    // Pinned mail is a handful of messages: start from those (a small index) and
    // keep the ones in this folder, instead of walking the whole folder.
    let mut pinned = conn.prepare_cached(
        "SELECT id FROM messages INDEXED BY messages_pinned
         WHERE pinned = 1 AND (snoozed_until IS NULL OR snoozed_until <= ?1)",
    )?;
    let ids: Vec<i64> = pinned
        .query_map([crate::now()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let sql = format!(
        "{SUMMARY} WHERE m.id = ?3 AND {}{} AND (?2 IS NULL OR (m.focused = 1 OR {FROM_PRIORITY}) = ?2)",
        in_folder(folder_id),
        kind_condition(conn, folder_id)?
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let mut out = Vec::new();
    for id in ids {
        out.extend(
            stmt.query_map(params![folder_id, focused, id], summary)?
                .collect::<rusqlite::Result<Vec<_>>>()?,
        );
    }
    out.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(out)
}

pub fn message_detail(conn: &Connection, id: i64) -> Result<MessageDetail> {
    let sql = format!("{SUMMARY} WHERE m.id = ?1 LIMIT 1");
    let summary = conn.query_row(&sql, [id], summary)?;
    let (cc, message_id_header, references, to_addresses, cc_addresses, unsubscribe): (String, Option<String>, Option<String>, String, String, String) = conn.query_row(
        "SELECT cc_list, message_id, refs, to_addresses, cc_addresses, unsubscribe FROM messages WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    )?;
    let confirmed = crate::parse::sender_confirmed(
        summary.auth.as_deref().unwrap_or(""),
        auth_server(conn, summary.account_id)?.as_deref(),
    );
    let options = serde_json::from_str::<Unsubscribe>(&unsubscribe).unwrap_or_default();
    let unsubscribe = options.kind(confirmed).map(str::to_string);
    let unsubscribe_to = unsubscribe
        .as_deref()
        .and_then(|kind| options.destination(kind));
    let (html, plain): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT html, plain FROM bodies WHERE message_id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or((None, None));
    let mut stmt = conn.prepare(
        "SELECT name, mime_type, size FROM attachments WHERE message_id = ?1 ORDER BY id",
    )?;
    let attachments = stmt
        .query_map([id], |r| {
            Ok(Attachment {
                name: r.get(0)?,
                mime_type: r.get(1)?,
                size: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(MessageDetail {
        summary,
        cc,
        html,
        plain: plain.unwrap_or_default(),
        attachments,
        message_id_header,
        references,
        to_addresses,
        cc_addresses,
        unsubscribe,
        unsubscribe_to,
    })
}

/// Where a message is shown: (account id, folder id, folder path, folder role, server UID if known).
pub fn placement(
    conn: &Connection,
    id: i64,
) -> Result<Option<(i64, i64, String, String, Option<u32>)>> {
    Ok(conn
        .query_row(
            "SELECT m.account_id, f.id, f.path, f.role, mf.uid FROM messages m
               JOIN message_folders mf ON mf.message_id = m.id JOIN folders f ON f.id = mf.folder_id WHERE m.id = ?1 LIMIT 1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?)
}

/// Show a message in another folder. `uid` is None until the server confirms the move.
pub fn move_local(conn: &Connection, id: i64, folder_id: i64, uid: Option<u32>) -> Result<()> {
    conn.execute(
        "UPDATE message_folders SET folder_id = ?2, uid = ?3 WHERE message_id = ?1",
        params![id, folder_id, uid],
    )?;
    conn.execute("UPDATE messages SET pinned = 0 WHERE id = ?1", [id])?;
    Ok(())
}

/// Drop the local copy of a message archived to Gmail's All Mail, which nothing here lists.
pub fn forget_in_all_mail(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM messages WHERE id = ?1 AND id IN (SELECT mf.message_id FROM message_folders mf
           JOIN folders f ON f.id = mf.folder_id WHERE f.hidden = 1)",
        [id],
    )?;
    Ok(())
}

pub fn delete_message(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM messages WHERE id = ?1", [id])?;
    Ok(())
}

// ---------- conversations, categories, snooze ----------

/// Every message of the conversation `id` belongs to, itself included, oldest
/// first, across folders (so your own replies in Sent appear), leaving out
/// Deleted, Junk and Drafts. A message filed in several folders (Gmail labels)
/// is listed once.
/// The messages of a thread; `?1` is the open message.
pub(super) fn thread_sql() -> String {
    format!(
        "{SUMMARY} WHERE (m.id = ?1 OR f.role NOT IN ('trash', 'junk', 'drafts'))
            AND m.account_id = (SELECT account_id FROM messages WHERE id = ?1)
            AND m.thread_key = (SELECT thread_key FROM messages WHERE id = ?1)
          -- `+` keeps the date index for ordering out of the way: a thread is found by its key.
          ORDER BY +m.date, m.id"
    )
}

pub fn thread_messages(conn: &Connection, id: i64) -> Result<Vec<MessageSummary>> {
    let mut stmt = conn.prepare(&thread_sql())?;
    let all: Vec<MessageSummary> = stmt
        .query_map([id], summary)?
        .collect::<rusqlite::Result<_>>()?;
    // Copies of one message share sender, date and subject. Keep the open one, else the first.
    let same = |a: &MessageSummary, b: &MessageSummary| {
        a.date == b.date && a.from_address == b.from_address && a.subject == b.subject
    };
    let mut out: Vec<MessageSummary> = Vec::new();
    for m in all {
        match out.iter_mut().find(|kept| same(kept, &m)) {
            Some(kept) if m.id == id => *kept = m,
            Some(_) => {}
            None => out.push(m),
        }
    }
    Ok(out)
}

pub fn set_categories(conn: &Connection, id: i64, categories: &[String]) -> Result<()> {
    conn.execute(
        "UPDATE messages SET categories = ?2 WHERE id = ?1",
        params![id, serde_json::to_string(categories)?],
    )?;
    Ok(())
}

// ---------- labels (E12) ----------

pub fn set_snooze(conn: &Connection, id: i64, until: Option<i64>) -> Result<()> {
    conn.execute(
        "UPDATE messages SET snoozed_until = ?2 WHERE id = ?1",
        params![id, until],
    )?;
    Ok(())
}

/// Bring back messages whose snooze time has passed, as unread. Returns the accounts affected.
pub fn wake_snoozed(conn: &Connection, now: i64) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare("SELECT DISTINCT account_id FROM messages WHERE snoozed_until IS NOT NULL AND snoozed_until <= ?1")?;
    let accounts: Vec<i64> = stmt
        .query_map([now], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    conn.execute("UPDATE messages SET snoozed_until = NULL, unread = 1 WHERE snoozed_until IS NOT NULL AND snoozed_until <= ?1", [now])?;
    Ok(accounts)
}

/// Every message from the same sender in the same folder as `id` (for Sweep).
pub fn same_sender_in_folder(conn: &Connection, id: i64) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT m.id FROM messages m JOIN message_folders mf ON mf.message_id = m.id
          WHERE mf.folder_id = (SELECT folder_id FROM message_folders WHERE message_id = ?1)
            AND m.from_address = (SELECT from_address FROM messages WHERE id = ?1)",
    )?;
    let rows = stmt.query_map([id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Move a sender between Focused and Other: all their mail in this account, its kind kept by
/// the rule of db/kinds.rs.
pub fn set_sender_focus(conn: &Connection, id: i64, focused: bool) -> Result<String> {
    let (account_id, address): (i64, String) = conn.query_row(
        "SELECT account_id, from_address FROM messages WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    conn.execute(
        "UPDATE messages SET focused = ?3, kind = CASE WHEN unsubscribe != '' AND NOT ?4 THEN 'newsletter' WHEN ?4 OR NOT ?3 THEN 'notice' ELSE 'person' END
          WHERE account_id = ?1 AND from_address = ?2",
        params![account_id, address, focused, super::kinds::is_automatic(&address)],
    )?;
    Ok(address)
}
