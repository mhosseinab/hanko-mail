//! Templates: reusable messages the composer inserts.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts", rename = "SavedTemplate"))]
#[serde(rename_all = "camelCase")]
pub struct Template {
    /// 0 for a template that is not saved yet.
    #[serde(default)]
    pub id: i64,
    pub name: String,
    /// Filled in only when the message's subject is empty.
    #[serde(default)]
    pub subject: String,
    pub html: String,
}

pub fn list_templates(conn: &Connection) -> Result<Vec<Template>> {
    let mut stmt = conn.prepare("SELECT id, name, subject, html FROM templates ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], |r| Ok(Template { id: r.get(0)?, name: r.get(1)?, subject: r.get(2)?, html: r.get(3)? }))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Create (id 0) or update a template. Returns its id.
pub fn save_template(conn: &Connection, t: &Template) -> Result<i64> {
    if t.id == 0 {
        conn.execute("INSERT INTO templates (name, subject, html) VALUES (?1, ?2, ?3)", params![t.name, t.subject, t.html])?;
        Ok(conn.last_insert_rowid())
    } else {
        conn.execute("UPDATE templates SET name = ?2, subject = ?3, html = ?4 WHERE id = ?1", params![t.id, t.name, t.subject, t.html])?;
        Ok(t.id)
    }
}

pub fn delete_template(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM templates WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_saved_listed_by_name_and_deleted() {
        let conn = crate::store::open_in_memory().unwrap();
        let t = |name: &str| Template { id: 0, name: name.into(), subject: String::new(), html: "<p>Hi</p>".into() };
        let weekly = save_template(&conn, &t("weekly status")).unwrap();
        save_template(&conn, &t("Invoice reminder")).unwrap();
        let names: Vec<_> = list_templates(&conn).unwrap().into_iter().map(|t| t.name).collect();
        assert_eq!(names, vec!["Invoice reminder", "weekly status"]);
        save_template(&conn, &Template { id: weekly, subject: "Status".into(), ..t("Weekly status") }).unwrap();
        assert_eq!(list_templates(&conn).unwrap()[1].subject, "Status");
        delete_template(&conn, weekly).unwrap();
        assert_eq!(list_templates(&conn).unwrap().len(), 1);
    }
}
