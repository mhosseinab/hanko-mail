//! Gatekeeper: people allowed to reach the inbox ("screen_allowed", lowercased addresses), and
//! the messages that wait in the Screener until their sender is allowed or blocked.

use rusqlite::Connection;

use super::{get_setting, set_setting};
use crate::error::Result;

pub fn screen_allowed(conn: &Connection) -> Result<Vec<String>> {
    Ok(get_setting(conn, "screen_allowed")?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
}

fn save_allowed(conn: &Connection, mut list: Vec<String>) -> Result<()> {
    list.sort();
    list.dedup();
    set_setting(conn, "screen_allowed", &serde_json::to_string(&list)?)
}

/// Turn screening on: everyone already known is allowed (people you wrote to, priority senders,
/// and whoever is in an inbox now), so only someone new is screened from here on.
pub fn start_screening(conn: &Connection) -> Result<()> {
    let mut known = screen_allowed(conn)?;
    let mut stmt = conn.prepare(
        "SELECT DISTINCT lower(m.from_address) FROM messages m JOIN message_folders mf ON mf.message_id = m.id JOIN folders f ON f.id = mf.folder_id
          WHERE f.role = 'inbox' AND m.from_address != ''
         UNION SELECT address FROM contacts WHERE use_count >= 5",
    )?;
    known.extend(stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?);
    known.extend(crate::settings::priority_senders(conn)?);
    save_allowed(conn, known)?;
    set_setting(conn, "screen_new_senders", "on")
}

/// Turn screening off: every waiting message goes to the inbox.
pub fn stop_screening(conn: &Connection) -> Result<()> {
    conn.execute("UPDATE messages SET screened = 0 WHERE screened = 1", [])?;
    set_setting(conn, "screen_new_senders", "off")
}

/// Allow these addresses (people you write to are allowed as you send); their waiting mail moves in.
pub fn allow_senders(conn: &Connection, addresses: &[String]) -> Result<()> {
    let mut list = screen_allowed(conn)?;
    for a in addresses {
        let a = a.trim().to_lowercase();
        conn.execute("UPDATE messages SET screened = 0 WHERE screened = 1 AND lower(from_address) = ?1", [&a])?;
        list.push(a);
    }
    save_allowed(conn, list)
}

pub fn set_screened(conn: &Connection, ids: &[i64]) -> Result<()> {
    for id in ids {
        conn.execute("UPDATE messages SET screened = 1 WHERE id = ?1", [id])?;
    }
    Ok(())
}

/// How many people wait in the Screener: as it lists them, in an inbox (or in no folder yet).
/// Blocked, deleted or filed mail no longer waits.
pub fn screened_senders(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT count(DISTINCT lower(from_address)) FROM messages m WHERE screened = 1
           AND NOT EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = m.id AND f.role IN ('junk', 'trash'))
           AND (EXISTS (SELECT 1 FROM message_folders mf JOIN folders f ON f.id = mf.folder_id WHERE mf.message_id = m.id AND f.role = 'inbox')
             OR NOT EXISTS (SELECT 1 FROM message_folders mf WHERE mf.message_id = m.id))", [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox');
             INSERT INTO messages (id, account_id, from_address, date) VALUES (1, 1, 'Lena@Work.example', 1), (2, 1, 'kai@new.example', 2), (3, 1, 'kai@new.example', 3);
             INSERT INTO message_folders (message_id, folder_id, date) VALUES (1, 10, 1);
             INSERT INTO contacts (address, use_count) VALUES ('theo@work.example', 5), ('once@x.example', 1);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn starting_allows_inbox_senders_and_people_you_wrote_to_only() {
        let conn = store();
        start_screening(&conn).unwrap();
        assert_eq!(screen_allowed(&conn).unwrap(), vec!["lena@work.example", "theo@work.example"]);
        assert_eq!(get_setting(&conn, "screen_new_senders").unwrap().as_deref(), Some("on"));
    }

    #[test]
    fn allowing_moves_all_their_waiting_mail_in_and_stopping_moves_the_rest() {
        let conn = store();
        set_screened(&conn, &[2, 3]).unwrap();
        assert_eq!(screened_senders(&conn).unwrap(), 1);
        allow_senders(&conn, &["KAI@new.example".into()]).unwrap();
        assert_eq!(screened_senders(&conn).unwrap(), 0);
        assert!(screen_allowed(&conn).unwrap().contains(&"kai@new.example".to_string()));
        set_screened(&conn, &[1]).unwrap();
        stop_screening(&conn).unwrap();
        assert_eq!(screened_senders(&conn).unwrap(), 0);
    }

    #[test]
    fn a_blocked_first_time_sender_no_longer_waits_and_their_junk_counts_as_unread() {
        let conn = store();
        conn.execute_batch(
            "INSERT INTO folders (id, account_id, path, name, role) VALUES (11, 1, 'Junk', 'Junk', 'junk');
             INSERT INTO message_folders (message_id, folder_id, date) VALUES (2, 11, 2);
             UPDATE messages SET unread = 1 WHERE id = 2;",
        )
        .unwrap();
        set_screened(&conn, &[2]).unwrap();
        assert_eq!(screened_senders(&conn).unwrap(), 0);
        let junk = crate::db::list_folders(&conn).unwrap().into_iter().find(|f| f.id == 11).unwrap();
        assert_eq!(junk.unread, 1);
    }

    #[test]
    fn a_waiting_message_moved_out_of_the_inbox_no_longer_waits() {
        let conn = store();
        conn.execute_batch(
            "INSERT INTO folders (id, account_id, path, name, role) VALUES (12, 1, 'Receipts', 'Receipts', 'custom');
             INSERT INTO message_folders (message_id, folder_id, date) VALUES (2, 10, 2);",
        )
        .unwrap();
        set_screened(&conn, &[2]).unwrap();
        assert_eq!(screened_senders(&conn).unwrap(), 1);
        conn.execute("UPDATE message_folders SET folder_id = 12 WHERE message_id = 2", []).unwrap();
        assert_eq!(screened_senders(&conn).unwrap(), 0);
    }
}
