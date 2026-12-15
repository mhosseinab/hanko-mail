//! Categories as the server keeps them: Gmail labels, Outlook categories. Changes made here
//! wait in pending_ops until sent; what the server says never overwrites one still waiting.

use std::collections::HashMap;

use rusqlite::{params, Connection};

use super::Turns;
use crate::error::Result;

/// The op kinds that carry a message's categories to its server.
pub const GMAIL_LABELS: &str = "gmail-labels";
pub const GRAPH_CATEGORIES: &str = "graph-categories";

/// Messages whose categories still wait to be sent are left alone.
const NOT_WAITING: &str = "id NOT IN (SELECT json_extract(payload, '$.id') FROM pending_ops
     WHERE kind IN ('gmail-labels', 'graph-categories'))";

pub fn categories_of(conn: &Connection, id: i64) -> Result<Vec<String>> {
    let json: String =
        conn.query_row("SELECT categories FROM messages WHERE id = ?1", [id], |r| {
            r.get(0)
        })?;
    Ok(serde_json::from_str(&json).unwrap_or_default())
}

/// Messages carrying a category, by any case of its name.
pub fn carrying_category(conn: &Connection, name: &str) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT m.id FROM messages m, json_each(m.categories) c WHERE c.value = ?1 COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([name], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Message-ID header of a message, by which Outlook's own copy is found.
pub fn message_header(conn: &Connection, id: i64) -> Result<Option<String>> {
    Ok(
        conn.query_row("SELECT message_id FROM messages WHERE id = ?1", [id], |r| {
            r.get(0)
        })?,
    )
}

/// Gmail's labels for the message at a UID in a folder. Returns whether anything changed.
pub fn server_categories(
    conn: &Connection,
    folder_id: i64,
    uid: u32,
    names: &[String],
) -> Result<bool> {
    let json = serde_json::to_string(names)?;
    Ok(conn.execute(
        &format!(
            "UPDATE messages SET categories = ?3
              WHERE id IN (SELECT message_id FROM message_folders WHERE folder_id = ?1 AND uid = ?2)
                AND categories <> ?3 AND {NOT_WAITING}"
        ),
        params![folder_id, uid, json],
    )? > 0)
}

/// Outlook's categories for a whole account, by Message-ID header: messages not named
/// carry none. Returns whether anything changed.
pub fn reconcile_categories<'a>(
    db: impl Into<Turns<'a>>,
    account_id: i64,
    by_header: &HashMap<String, Vec<String>>,
) -> Result<bool> {
    let mut changed = false;
    db.into().ranges(|conn, range| {
        let tx = conn.unchecked_transaction()?;
        changed |= reconcile_range(&tx, account_id, range, by_header)?;
        Ok(tx.commit()?)
    })?;
    Ok(changed)
}

fn reconcile_range(
    conn: &Connection,
    account_id: i64,
    (first, last): (i64, i64),
    by_header: &HashMap<String, Vec<String>>,
) -> Result<bool> {
    let rows: Vec<(i64, Option<String>, String)> = {
        let mut stmt = conn.prepare(&format!(
            "SELECT id, message_id, categories FROM messages WHERE id BETWEEN ?2 AND ?3 AND account_id = ?1 AND {NOT_WAITING}"
        ))?;
        let found = stmt
            .query_map([account_id, first, last], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        found
    };
    let mut changed = false;
    for (id, header, json) in rows {
        let wanted = header
            .and_then(|h| by_header.get(&h))
            .map(serde_json::to_string)
            .transpose()?
            .unwrap_or_else(|| "[]".into());
        if wanted != json {
            conn.execute(
                "UPDATE messages SET categories = ?2 WHERE id = ?1",
                params![id, wanted],
            )?;
            changed = true;
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{
        enqueue_op, insert_account, insert_message, set_categories, upsert_folder, NewMessage,
    };
    use crate::model::AccountSettings;
    use crate::parse::Header;

    fn message(conn: &Connection, folder: i64, uid: u32, header: &str) -> i64 {
        let header = Header {
            message_id: Some(header.into()),
            ..Default::default()
        };
        insert_message(
            conn,
            &NewMessage {
                account_id: 1,
                folder_id: folder,
                uid: Some(uid),
                header: &header,
                fallback_date: 0,
                size: 0,
                unread: false,
                flagged: false,
            },
        )
        .unwrap()
    }

    fn setup() -> (Connection, i64) {
        let conn = crate::store::open_in_memory().unwrap();
        insert_account(&conn, "k@x.test", "K", "imap", &AccountSettings::default()).unwrap();
        let folder = upsert_folder(&conn, 1, "INBOX", "Inbox", "inbox").unwrap();
        (conn, folder)
    }

    #[test]
    fn the_server_sets_categories_except_on_messages_still_waiting_to_send_theirs() {
        let (conn, folder) = setup();
        let a = message(&conn, folder, 1, "a@x");
        let b = message(&conn, folder, 2, "b@x");
        set_categories(&conn, b, &["Mine".into()]).unwrap();
        enqueue_op(&conn, 1, GMAIL_LABELS, &serde_json::json!({ "id": b }), 0).unwrap();

        assert!(server_categories(&conn, folder, 1, &["Work".into()]).unwrap());
        assert!(!server_categories(&conn, folder, 1, &["Work".into()]).unwrap());
        assert!(!server_categories(&conn, folder, 2, &[]).unwrap());
        assert_eq!(categories_of(&conn, a).unwrap(), ["Work"]);
        assert_eq!(categories_of(&conn, b).unwrap(), ["Mine"]);
        assert_eq!(message_header(&conn, a).unwrap().as_deref(), Some("a@x"));
    }

    #[test]
    fn outlook_names_every_categorised_message_and_the_rest_carry_none() {
        let (conn, folder) = setup();
        let a = message(&conn, folder, 1, "a@x");
        let b = message(&conn, folder, 2, "b@x");
        let c = message(&conn, folder, 3, "c@x");
        set_categories(&conn, b, &["Old".into()]).unwrap();
        set_categories(&conn, c, &["Kept".into()]).unwrap();
        enqueue_op(
            &conn,
            1,
            GRAPH_CATEGORIES,
            &serde_json::json!({ "id": c }),
            0,
        )
        .unwrap();
        let server = HashMap::from([("a@x".to_string(), vec!["Red".to_string()])]);

        assert!(reconcile_categories(&conn, 1, &server).unwrap());
        assert!(!reconcile_categories(&conn, 1, &server).unwrap());
        assert_eq!(categories_of(&conn, a).unwrap(), ["Red"]);
        assert!(categories_of(&conn, b).unwrap().is_empty());
        assert_eq!(categories_of(&conn, c).unwrap(), ["Kept"]);
    }

    #[test]
    fn categories_made_before_they_synced_are_sent_once_and_not_overwritten() {
        let conn = crate::store::open_in_memory().unwrap();
        let gmail =
            r#"{"imap":{"host":"imap.gmail.com","port":993,"security":"tls","username":"g"}}"#;
        let outlook = r#"{"oauth":true,"provider":"microsoft"}"#;
        conn.execute_batch(&format!(
            "INSERT INTO accounts (id, address, kind, settings) VALUES
               (1, 'g@x', 'gmail', '{gmail}'), (2, 'o@x', 'imap', '{outlook}'), (3, 'i@x', 'imap', '{{}}')"
        ))
        .unwrap();
        let mut ids = Vec::new();
        for account in [1, 2, 3] {
            let folder = upsert_folder(&conn, account, "INBOX", "Inbox", "inbox").unwrap();
            let header = Header::default();
            let message = NewMessage {
                account_id: account,
                folder_id: folder,
                uid: Some(9),
                header: &header,
                fallback_date: 0,
                size: 0,
                unread: false,
                flagged: false,
            };
            let id = insert_message(&conn, &message).unwrap();
            set_categories(&conn, id, &["Old".into()]).unwrap();
            ids.push(id);
            insert_message(
                &conn,
                &NewMessage {
                    uid: Some(10),
                    ..message
                },
            )
            .unwrap();
        }
        conn.execute_batch(include_str!(
            "../../migrations/0002_send_local_categories.sql"
        ))
        .unwrap();
        let ops: Vec<(i64, String, String)> = conn
            .prepare("SELECT account_id, kind, payload FROM pending_ops ORDER BY account_id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let payload = |v: serde_json::Value| v.to_string();
        assert_eq!(
            ops.iter()
                .map(|(a, k, p)| (
                    *a,
                    k.as_str(),
                    serde_json::from_str::<serde_json::Value>(p)
                        .unwrap()
                        .to_string()
                ))
                .collect::<Vec<_>>(),
            [
                (
                    1,
                    GMAIL_LABELS,
                    payload(serde_json::json!({ "id": ids[0], "srcPath": "INBOX", "uid": 9 }))
                ),
                (
                    2,
                    GRAPH_CATEGORIES,
                    payload(serde_json::json!({ "id": ids[1] }))
                ),
            ]
        );
        let folder = upsert_folder(&conn, 1, "INBOX", "Inbox", "inbox").unwrap();
        assert!(!server_categories(&conn, folder, 9, &[]).unwrap());
    }

    #[test]
    fn the_categories_of_a_large_account_are_compared_in_parts() {
        let (conn, folder) = setup();
        for uid in 1..=200 {
            message(&conn, folder, uid, &format!("m{uid}@x"));
        }
        let db: crate::db::Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        let server: HashMap<_, _> = (1..=200).map(|uid| (format!("m{uid}@x"), vec!["Red".to_string()])).collect();
        let (changed, others) = crate::db::turns_of_another(&db, || reconcile_categories(&db, 1, &server));
        assert!(changed.unwrap());
        assert!(others >= 3, "{others}");
        let red: i64 = crate::db::lock(&db).query_row("SELECT count(*) FROM messages WHERE categories = '[\"Red\"]'", [], |r| r.get(0)).unwrap();
        assert_eq!(red, 200);
    }
}
