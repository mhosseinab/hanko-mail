//! Queued server operations (moves, expunges, draft uploads) and the rules stored beside them.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::rows::{op_row, OP_COLUMNS};
use crate::error::Result;

/// Tells Outlook, over Graph, that a message moved out of Junk is not junk.
pub const GRAPH_NOT_JUNK: &str = "graph-not-junk";

pub struct Op {
    pub id: i64,
    pub kind: String,
    pub payload: serde_json::Value,
    pub attempts: i64,
}

pub fn enqueue_op(
    conn: &Connection,
    account_id: i64,
    kind: &str,
    payload: &serde_json::Value,
    not_before: i64,
) -> Result<i64> {
    let mut payload = payload.clone();
    if let Some(path) = payload["srcPath"].as_str().filter(|_| payload.get("uidValidity").is_none()) {
        let validity: Option<u32> = conn.query_row(
            "SELECT uid_validity FROM folders WHERE account_id=?1 AND path=?2",
            params![account_id,path], |r| r.get(0),
        ).optional()?.flatten();
        if let Some(value) = validity { payload["uidValidity"] = value.into(); }
    }
    conn.execute(
        "INSERT INTO pending_ops (id, account_id, kind, payload, not_before) VALUES ((SELECT last_id+1 FROM mail_sequences WHERE name = 'pending_ops'), ?1, ?2, ?3, ?4)",
        params![account_id, kind, payload.to_string(), not_before],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn due_ops(conn: &Connection, account_id: i64, now: i64) -> Result<Vec<Op>> {
    let mut stmt = conn.prepare(&format!("SELECT {OP_COLUMNS} FROM pending_ops WHERE account_id = ?1 AND not_before <= ?2 ORDER BY id"))?;
    let rows = stmt.query_map(params![account_id, now], op_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Restore only the unclaimed placeholder, in the same mailbox generation.
pub(crate) fn restore_move(conn: &Connection, op: i64) -> Result<bool> {
    let changed = conn.execute(
        "UPDATE message_folders AS mf
         SET folder_id=json_extract(p.payload,'$.srcFolderId'), uid=json_extract(p.payload,'$.uid')
         FROM pending_ops p
         JOIN folders src ON src.id=json_extract(p.payload,'$.srcFolderId') AND src.account_id=p.account_id
         JOIN folders dst ON dst.path=json_extract(p.payload,'$.dstPath') AND dst.account_id=p.account_id
         JOIN messages m ON m.id=json_extract(p.payload,'$.messageId') AND m.account_id=p.account_id
         WHERE p.id=?1 AND p.kind='move' AND coalesce(json_extract(p.payload,'$.claimed'),0)=0
           AND mf.message_id=m.id AND mf.folder_id=dst.id AND mf.uid IS NULL
           AND src.path=json_extract(p.payload,'$.srcPath')
           AND src.uid_validity IS json_extract(p.payload,'$.uidValidity')
           AND json_extract(p.payload,'$.uid') BETWEEN 1 AND 4294967295
           AND NOT EXISTS (SELECT 1 FROM message_folders used
               WHERE used.folder_id=src.id AND used.uid=json_extract(p.payload,'$.uid'))",
        [op],
    )?;
    Ok(changed == 1 && remove_op(conn, op)?)
}

pub fn get_op(conn: &Connection, id: i64) -> Result<Option<Op>> {
    Ok(conn
        .query_row(
            &format!("SELECT {OP_COLUMNS} FROM pending_ops WHERE id = ?1"),
            [id],
            op_row,
        )
        .optional()?)
}

/// Returns false when the operation was already carried out or removed.
pub fn remove_op(conn: &Connection, id: i64) -> Result<bool> {
    Ok(conn.execute("DELETE FROM pending_ops WHERE id = ?1", [id])? > 0)
}

/// The COPY of a move went through: a retry only removes the source.
pub(crate) fn mark_copied(conn: &Connection, id: i64, mapping: Option<(u32, u32)>) -> Result<()> {
    conn.execute(
        "UPDATE pending_ops SET payload = json_set(payload, '$.copied', 1, '$.copyGeneration', ?2, '$.copyUid', ?3) WHERE id = ?1",
        params![id, mapping.map(|m| m.0), mapping.map(|m| m.1)],
    )?;
    Ok(())
}

pub fn fail_op(conn: &Connection, id: i64, error: &str) -> Result<()> {
    conn.execute(
        "UPDATE pending_ops SET attempts = attempts + 1, last_error = ?2 WHERE id = ?1",
        params![id, error],
    )?;
    Ok(())
}

/// UIDs in a folder that are queued to move away. Sync must not re-add them.
pub fn pending_move_uids(
    conn: &Connection,
    account_id: i64,
    folder_path: &str,
) -> Result<HashSet<u32>> {
    let mut stmt = conn.prepare(
        "SELECT json_extract(payload, '$.uid') FROM pending_ops
          WHERE account_id = ?1 AND kind IN ('move', 'expunge') AND json_extract(payload, '$.srcPath') = ?2
          AND json_extract(payload,'$.uidValidity') IS (SELECT uid_validity FROM folders WHERE account_id=?1 AND path=?2)",
    )?;
    let rows = stmt.query_map(params![account_id, folder_path], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn list_rules(conn: &Connection) -> Result<Vec<crate::rules::Rule>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, enabled, conditions, actions FROM rules ORDER BY position, id",
    )?;
    let rows = stmt.query_map([], |r| {
        let conditions: serde_json::Value =
            serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default();
        let actions: serde_json::Value =
            serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default();
        let text =
            |v: &serde_json::Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
        Ok(crate::rules::Rule {
            id: r.get(0)?,
            name: r.get(1)?,
            enabled: r.get(2)?,
            from_contains: text(&conditions, "from"),
            subject_contains: text(&conditions, "subject"),
            action: text(&actions, "action"),
            target: text(&actions, "target"),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn save_rule(conn: &Connection, rule: &crate::rules::Rule) -> Result<i64> {
    let conditions =
        serde_json::json!({ "from": rule.from_contains, "subject": rule.subject_contains })
            .to_string();
    let actions = serde_json::json!({ "action": rule.action, "target": rule.target }).to_string();
    if rule.id == 0 {
        conn.execute(
            "INSERT INTO rules (name, enabled, conditions, actions) VALUES (?1, ?2, ?3, ?4)",
            params![rule.name, rule.enabled, conditions, actions],
        )?;
        Ok(conn.last_insert_rowid())
    } else {
        conn.execute(
            "UPDATE rules SET name = ?2, enabled = ?3, conditions = ?4, actions = ?5 WHERE id = ?1",
            params![rule.id, rule.name, rule.enabled, conditions, actions],
        )?;
        Ok(rule.id)
    }
}

pub fn delete_rule(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM rules WHERE id = ?1", [id])?;
    Ok(())
}
