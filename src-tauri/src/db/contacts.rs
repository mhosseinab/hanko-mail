//! Contacts: the people the user has written to, suggested while typing an address.

use rusqlite::{params, Connection};

use crate::error::Result;
use crate::model::*;

/// Remember an address for autocomplete. `weight` is higher for people the user writes to.
pub fn remember_contact(
    conn: &Connection,
    name: &str,
    address: &str,
    weight: i64,
    now: i64,
) -> Result<()> {
    if !address.contains('@') {
        return Ok(());
    }
    let name = if name == address { "" } else { name };
    conn.execute(
        "INSERT INTO contacts (address, name, use_count, last_used) VALUES (lower(?1), ?2, ?3, ?4)
         ON CONFLICT (address) DO UPDATE SET use_count = use_count + ?3, last_used = ?4,
            name = CASE WHEN excluded.name != '' THEN excluded.name ELSE name END",
        params![address, name, weight, now],
    )?;
    Ok(())
}

/// Contacts matching what was typed. Those whose address, name or a word of the name starts
/// with it come first ("an" finds Anna before Hannah); within each group, the most used first.
pub fn suggest_contacts(conn: &Connection, typed: &str, limit: u32) -> Result<Vec<Contact>> {
    let typed = typed.trim().replace(['%', '_'], "");
    let mut stmt = conn.prepare(
        "SELECT name, address FROM contacts WHERE address LIKE '%' || ?1 || '%' OR name LIKE '%' || ?1 || '%'
         ORDER BY (address LIKE ?1 || '%' OR name LIKE ?1 || '%' OR name LIKE '% ' || ?1 || '%') DESC, use_count DESC, last_used DESC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![typed, limit], |r| {
        Ok(Contact {
            name: r.get(0)?,
            address: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contacts_starting_with_the_typed_text_come_first() {
        let conn = crate::store::open_in_memory().unwrap();
        // Hannah is written to most, but only contains "an".
        remember_contact(&conn, "Hannah Weber", "hannah@uni.example", 50, 100).unwrap();
        remember_contact(&conn, "Anna Schmidt", "a.schmidt@uni.example", 2, 100).unwrap();
        remember_contact(&conn, "", "anton@work.example", 1, 100).unwrap();
        remember_contact(&conn, "Jan Andersen", "jan@work.example", 1, 50).unwrap();
        remember_contact(&conn, "Bob", "bob@work.example", 99, 100).unwrap();
        let found: Vec<String> = suggest_contacts(&conn, "an", 8)
            .unwrap()
            .into_iter()
            .map(|c| c.address)
            .collect();
        // Name start, address start, a later word of the name; then the rest by use; Bob does not match.
        assert_eq!(
            found,
            [
                "a.schmidt@uni.example",
                "anton@work.example",
                "jan@work.example",
                "hannah@uni.example"
            ]
        );
        // Case does not matter.
        assert_eq!(
            suggest_contacts(&conn, "ANTON", 8).unwrap()[0].address,
            "anton@work.example"
        );
    }
}
