//! Small recovery index separate from the (possibly much larger) checkpoint.
use rusqlite::{params, Connection, OptionalExtension};
use crate::error::Result;

const WEEK: i64 = 7 * 86400;

pub(crate) fn save(conn: &mut Connection, token: &str, preview: &[u8], work: &[u8]) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("INSERT OR REPLACE INTO ask_checkpoints(token, saved_at, preview, work) VALUES(?1,?2,?3,?4)",
        params![token, crate::now(), preview, work])?;
    tx.execute("DELETE FROM ask_checkpoints WHERE rowid NOT IN
        (SELECT rowid FROM ask_checkpoints ORDER BY saved_at DESC, rowid DESC LIMIT 4)", [])?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn list(conn: &mut Connection) -> Result<Vec<(String, Vec<u8>)>> {
    conn.execute("DELETE FROM ask_checkpoints WHERE saved_at < ?1", [crate::now() - WEEK])?;
    let mut query = conn.prepare("SELECT token, preview FROM ask_checkpoints ORDER BY saved_at, rowid")?;
    let rows = query.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Move ownership without a gap in which a second exit would lose all progress.
pub(crate) fn claim(conn: &mut Connection, old: &str, new: &str) -> Result<Option<Vec<u8>>> {
    let tx = conn.transaction()?;
    let saved = tx.query_row("SELECT work FROM ask_checkpoints WHERE token=?1 AND saved_at >= ?2",
        params![old, crate::now() - WEEK], |r| r.get(0)).optional()?;
    if saved.is_some() {
        tx.execute("UPDATE ask_checkpoints SET token=?1 WHERE token=?2", params![new, old])?;
    }
    tx.commit()?;
    Ok(saved)
}

pub(crate) fn discard(conn: &Connection, token: &str) -> Result<()> {
    conn.execute("DELETE FROM ask_checkpoints WHERE token=?1", [token])?;
    Ok(())
}
