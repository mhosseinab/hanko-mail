//! Readers that turn a database row into a value, and the column lists they read.

use rusqlite::Row;

use super::Op;
use crate::model::MessageSummary;

pub(super) const SUMMARY: &str = "SELECT m.id, m.account_id, f.id, f.name, a.address, m.from_name, m.from_address, m.to_list, m.subject,
        m.preview, m.date, m.unread, m.flagged, m.pinned, m.focused, m.has_attachment, m.categories, m.snoozed_until, m.auth
   FROM messages m JOIN message_folders mf ON mf.message_id = m.id
   JOIN folders f ON f.id = mf.folder_id JOIN accounts a ON a.id = m.account_id";

pub(super) fn summary(r: &Row) -> rusqlite::Result<MessageSummary> {
    Ok(MessageSummary {
        id: r.get(0)?,
        account_id: r.get(1)?,
        folder_id: r.get(2)?,
        folder_name: r.get(3)?,
        account_address: r.get(4)?,
        from_name: r.get(5)?,
        from_address: r.get(6)?,
        to: r.get(7)?,
        subject: r.get(8)?,
        preview: r.get(9)?,
        date: r.get(10)?,
        unread: r.get(11)?,
        flagged: r.get(12)?,
        pinned: r.get(13)?,
        focused: r.get(14)?,
        has_attachment: r.get(15)?,
        categories: serde_json::from_str(&r.get::<_, String>(16)?).unwrap_or_default(),
        snoozed_until: r.get(17)?,
        auth: r.get(18)?,
        matched_file: None,
    })
}

/// The columns `op_row` reads, in its order.
pub(super) const OP_COLUMNS: &str = "id, kind, payload, attempts";

pub(super) fn op_row(r: &Row) -> rusqlite::Result<Op> {
    let payload: String = r.get(2)?;
    Ok(Op {
        id: r.get(0)?,
        kind: r.get(1)?,
        payload: serde_json::from_str(&payload).unwrap_or_default(),
        attempts: r.get(3)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The strings below are the ones engine-refactor/main sends today.
    #[test]
    fn queries_built_from_the_column_constants_send_the_same_text() {
        assert_eq!(
            format!("{SUMMARY} WHERE m.id = ?1 LIMIT 1"),
            "SELECT m.id, m.account_id, f.id, f.name, a.address, m.from_name, m.from_address, m.to_list, m.subject,
        m.preview, m.date, m.unread, m.flagged, m.pinned, m.focused, m.has_attachment, m.categories, m.snoozed_until, m.auth
   FROM messages m JOIN message_folders mf ON mf.message_id = m.id
   JOIN folders f ON f.id = mf.folder_id JOIN accounts a ON a.id = m.account_id WHERE m.id = ?1 LIMIT 1"
        );
        assert_eq!(
            format!("SELECT {OP_COLUMNS} FROM pending_ops WHERE account_id = ?1 AND not_before <= ?2 ORDER BY id"),
            "SELECT id, kind, payload, attempts FROM pending_ops WHERE account_id = ?1 AND not_before <= ?2 ORDER BY id"
        );
        assert_eq!(
            format!("SELECT {OP_COLUMNS} FROM pending_ops WHERE id = ?1"),
            "SELECT id, kind, payload, attempts FROM pending_ops WHERE id = ?1"
        );
    }
}
