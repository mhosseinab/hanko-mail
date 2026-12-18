//! Local drafts and the queued upload of each to the server.

use rusqlite::{params, Connection, OptionalExtension};

use super::{enqueue_op, folder_by_role};
use crate::error::Result;
use crate::model::*;

/// Save a draft; `id` is None for a new one. Returns its id.
/// `message_id` is the Message-ID its copy on the server carries; it is set once, when the draft is created.
pub fn save_draft(
    conn: &Connection,
    id: Option<i64>,
    account_id: i64,
    content: &str,
    message_id: &str,
    now: i64,
) -> Result<i64> {
    if let Some(id) = id {
        let updated = conn.execute(
            "UPDATE drafts SET account_id = ?2, content = ?3, updated_at = ?4,
                owner = CASE WHEN account_id = ?2 AND owner IS NOT NULL THEN owner ELSE lower(hex(randomblob(16))) END,
                message_id = coalesce(message_id, ?5) WHERE id = ?1",
            params![id, account_id, content, now, message_id],
        )?;
        if updated > 0 {
            return Ok(id);
        }
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO drafts (id, account_id, content, updated_at, message_id, owner) VALUES ((SELECT last_id+1 FROM mail_sequences WHERE name = 'drafts'), ?1, ?2, ?3, ?4, lower(hex(randomblob(16))))",
        params![account_id, content, now, message_id],
    )?;
    let saved = tx.last_insert_rowid();
    if content.contains(STORED_FILE) {
        recover_discarded(&tx,account_id,saved,content)?;
    }
    tx.commit()?;
    Ok(saved)
}

pub fn list_drafts(conn: &Connection) -> Result<Vec<LocalDraft>> {
    let mut stmt = conn.prepare(
        "SELECT id, account_id, content, updated_at FROM drafts ORDER BY updated_at DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(LocalDraft {
            id: r.get(0)?,
            account_id: r.get(1)?,
            content: r.get(2)?,
            updated_at: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A draft's account, content (JSON) and server Message-ID.
pub fn draft(conn: &Connection, id: i64) -> Result<Option<(i64, String, Option<String>)>> {
    Ok(conn
        .query_row(
            "SELECT account_id, content, message_id FROM drafts WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?)
}

/// Queue (or re-queue) the upload of a draft to the server's Drafts folder.
pub fn queue_draft_upload(
    conn: &Connection,
    account_id: i64,
    draft_id: i64,
    not_before: i64,
) -> Result<()> {
    conn.execute("DELETE FROM pending_ops WHERE kind = 'draft-upload' AND json_extract(payload, '$.draftId') = ?1", [draft_id])?;
    enqueue_op(
        conn,
        account_id,
        "draft-upload",
        &serde_json::json!({ "draftId": draft_id, "draftOwner": draft_owner(conn,draft_id)? }),
        not_before,
    )?;
    Ok(())
}

/// Delete a draft here and queue the removal of its copy on the server.
/// Returns the account to wake, if there is a server copy to remove.
pub fn delete_draft(conn: &Connection, id: i64) -> Result<Option<i64>> {
    let tx = conn.unchecked_transaction()?;
    let wake = discard(&tx,id)?;
    tx.commit()?;
    Ok(wake)
}

fn discard(conn: &Connection, id: i64) -> Result<Option<i64>> {
    let Some((account_id, _, message_id)) = draft(conn, id)? else {
        return Ok(None);
    };
    let owner = draft_owner(conn,id)?;
    conn.execute("INSERT INTO discarded_files SELECT ?1, path, draft_id, name, mime, bytes
        FROM draft_files WHERE draft_id=?2", params![account_id,id])?;
    conn.execute("DELETE FROM drafts WHERE id = ?1", [id])?;
    conn.execute("DELETE FROM pending_ops WHERE kind = 'draft-upload' AND json_extract(payload, '$.draftId') = ?1", [id])?;
    let (Some(message_id), Some((folder_id, path))) =
        (message_id, folder_by_role(conn, account_id, "drafts")?)
    else {
        return Ok(None);
    };
    let Some(owner) = owner else {
        // Saved before copies were marked: only a single unmarked copy can be told apart.
        enqueue_op(conn, account_id, "draft-delete",
            &serde_json::json!({ "dstPath": path, "messageIdHeader": message_id, "legacy": 1 }), 0)?;
        return Ok(Some(account_id));
    };
    // The synced copy would otherwise reappear in Drafts until the server has removed it.
    conn.execute(
        "DELETE FROM messages WHERE account_id = ?1 AND message_id = ?2 AND draft_owner = ?4 AND id IN (SELECT message_id FROM message_folders WHERE folder_id = ?3)",
        params![account_id, message_id, folder_id, owner],
    )?;
    enqueue_op(
        conn,
        account_id,
        "draft-delete",
        &serde_json::json!({ "dstPath": path, "messageIdHeader": message_id, "draftOwner": owner }),
        0,
    )?;
    Ok(Some(account_id))
}

pub(crate) fn draft_owner(conn: &Connection, id: i64) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT owner FROM drafts WHERE id=?1",[id],|r| r.get(0)).optional()?.flatten())
}

/// Validate a replay snapshot under the same lock used to read the draft.
pub(crate) fn upload_current(conn: &Connection, op: i64, account: i64, draft: i64) -> Result<bool> {
    Ok(conn.query_row("SELECT EXISTS(
        SELECT 1 FROM pending_ops p JOIN drafts d ON d.id=json_extract(p.payload,'$.draftId')
        WHERE p.id=?1 AND p.kind='draft-upload' AND p.account_id=?2 AND d.account_id=?2 AND d.id=?3
          AND (json_extract(p.payload,'$.draftOwner') IS NULL OR json_extract(p.payload,'$.draftOwner')=d.owner))",
        params![op,account,draft], |r| r.get(0))?)
}

pub(crate) fn upload_owner(conn: &Connection, id: i64) -> Result<String> {
    // Pre-22 drafts get a new marker only for the new copy. Old copies remain unverified.
    conn.execute("UPDATE drafts SET owner=lower(hex(randomblob(16))) WHERE id=?1 AND owner IS NULL",[id])?;
    draft_owner(conn,id)?.ok_or(crate::error::Error("Unverified draft.".into()))
}

/// Only the writer holds this in-memory Undo buffer. It disappears on exit
/// and on account removal, and cannot be read as a normal attachment.
pub(crate) fn init_discard_buffer(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("CREATE TEMP TABLE discarded_files(
        account INTEGER, path TEXT PRIMARY KEY, draft INTEGER, name TEXT, mime TEXT, bytes BLOB);
        CREATE TEMP TRIGGER clear_discarded AFTER DELETE ON main.accounts BEGIN
          DELETE FROM discarded_files WHERE account=OLD.id;
        END;")
}

pub(crate) fn forget_discard(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM discarded_files WHERE draft=?1",[id])?;
    Ok(())
}

fn recover_discarded(conn: &Connection, account: i64, saved: i64, content: &str) -> Result<()> {
    let json: serde_json::Value = serde_json::from_str(content)?;
    for item in json["attachments"].as_array().into_iter().flatten() {
        let Some(path) = item.as_str().filter(|p| p.starts_with(STORED_FILE)) else { continue; };
        let copied = conn.execute("INSERT INTO draft_files SELECT path,?1,name,mime,bytes
            FROM discarded_files WHERE account=?2 AND path=?3", params![saved,account,path])?;
        if copied != 1 { return Err("The attachment could not be restored.".into()); }
        conn.execute("DELETE FROM discarded_files WHERE path=?1",[path])?;
    }
    Ok(())
}

pub(crate) const STORED_FILE: &str = "hankomail-draft://";

pub(crate) fn draft_file(conn: &Connection, path: &str) -> Result<crate::smtp::FilePart> {
    Ok(conn.query_row("SELECT name,mime,bytes FROM draft_files WHERE path=?1", [path], |row| {
        Ok(crate::smtp::FilePart { name:row.get(0)?, mime_type:row.get(1)?, data:row.get(2)? })
    })?)
}

/// The queued MIME is the authoritative snapshot. Both picked files and forwarded
/// parts may have disappeared while the message was waiting to leave.
pub(super) fn restore_files(conn: &Connection, id: i64, draft: i64) -> Result<()> {
    let (content,raw): (String,Vec<u8>) = conn.query_row(
        "SELECT content, raw FROM drafts JOIN outbox ON outbox.id=?1 WHERE drafts.id=?2",
        params![id,draft], |r| Ok((r.get(0)?,r.get(1)?)))?;
    let mut json: serde_json::Value = serde_json::from_str(&content)?;
    let count = |value: &serde_json::Value| value.as_array().map_or(0,Vec::len);
    let total = count(&json["attachments"]) + count(&json["forwarded"]["items"]);
    if total == 0 { return Ok(()); }
    let parts = crate::parse::attachment_parts(&raw,&(0..total).collect::<Vec<_>>())
        .ok_or(crate::error::Error("Could not recover every attachment. Kept in Outbox.".into()))?;
    let mut files = Vec::new();
    for (name,mime,bytes) in parts {
        let key: String = conn.query_row("SELECT lower(hex(randomblob(16)))",[],|r| r.get(0))?;
        let path = format!("{STORED_FILE}{key}/{}",name.replace(['/', '\\'], "_"));
        conn.execute("INSERT INTO draft_files(path,draft_id,name,mime,bytes) VALUES(?1,?2,?3,?4,?5)",
            params![path,draft,name,mime,bytes])?;
        files.push(path);
    }
    json["attachments"] = files.into();
    json.as_object_mut().unwrap().remove("forwarded");
    conn.execute("UPDATE drafts SET content=?2 WHERE id=?1",params![draft,json.to_string()])?;
    Ok(())
}
