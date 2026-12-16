//! What "Send to" may send of a message: its subject, sender, date and plain text.

use rusqlite::{Connection, OptionalExtension};

use crate::error::Result;

pub struct Exported {
    pub subject: String,
    pub from: String,
    pub date: i64,
    pub text: String,
}

pub fn message_for_export(conn: &Connection, id: i64) -> Result<Option<Exported>> {
    Ok(conn
        .query_row(
            "SELECT m.subject, CASE WHEN m.from_name != '' THEN m.from_name || ' <' || m.from_address || '>' ELSE m.from_address END, m.date, coalesce(b.plain, m.preview)
               FROM messages m LEFT JOIN bodies b ON b.message_id = m.id WHERE m.id = ?1",
            [id],
            |r| Ok(Exported { subject: r.get(0)?, from: r.get(1)?, date: r.get(2)?, text: r.get(3)? }),
        )
        .optional()?)
}
