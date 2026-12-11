//! Signatures and which account uses which.

use rusqlite::{params, Connection};

use crate::error::Result;
use crate::model::*;

pub fn list_signatures(conn: &Connection) -> Result<Vec<Signature>> {
    let mut stmt = conn.prepare("SELECT id, name, html, layout, image, raw_html FROM signatures ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], |r| {
        Ok(Signature {
            id: r.get(0)?,
            name: r.get(1)?,
            html: r.get(2)?,
            layout: r.get(3)?,
            image: r.get(4)?,
            raw_html: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Create (id 0) or update a signature. Returns its id.
pub fn save_signature(conn: &Connection, s: &Signature, plain: &str) -> Result<i64> {
    if s.id == 0 {
        conn.execute("INSERT INTO signatures (name, html, plain, layout, image, raw_html) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![s.name, s.html, plain, s.layout, s.image, s.raw_html])?;
        Ok(conn.last_insert_rowid())
    } else {
        conn.execute("UPDATE signatures SET name = ?2, html = ?3, plain = ?4, layout = ?5, image = ?6, raw_html = ?7 WHERE id = ?1", params![s.id, s.name, s.html, plain, s.layout, s.image, s.raw_html])?;
        Ok(s.id)
    }
}

pub fn delete_signature(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM signatures WHERE id = ?1", [id])?;
    Ok(())
}

pub fn signature_defaults(conn: &Connection) -> Result<Vec<SignatureDefaults>> {
    let mut stmt = conn.prepare("SELECT account_id, new_id, reply_id FROM signature_defaults")?;
    let rows = stmt.query_map([], |r| {
        Ok(SignatureDefaults {
            account_id: r.get(0)?,
            new_id: r.get(1)?,
            reply_id: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn set_signature_defaults(conn: &Connection, d: &SignatureDefaults) -> Result<()> {
    conn.execute(
        "INSERT INTO signature_defaults (account_id, new_id, reply_id) VALUES (?1, ?2, ?3)
         ON CONFLICT (account_id) DO UPDATE SET new_id = excluded.new_id, reply_id = excluded.reply_id",
        params![d.account_id, d.new_id, d.reply_id],
    )?;
    Ok(())
}
