//! Folders and labels: the folder list, favourites, sync bookkeeping and the user's labels.

use rusqlite::{params, Connection, OptionalExtension};

use super::turns::PART;
use super::{enqueue_op, Turns};
use crate::error::Result;
use crate::model::*;

pub fn upsert_folder(
    conn: &Connection,
    account_id: i64,
    path: &str,
    name: &str,
    role: &str,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO folders (account_id, path, name, role, favorite) VALUES (?1, ?2, ?3, ?4, ?4 = 'inbox')
         ON CONFLICT (account_id, path) DO UPDATE SET name = excluded.name, role = excluded.role",
        params![account_id, path, name, role],
    )?;
    Ok(conn.query_row(
        "SELECT id FROM folders WHERE account_id = ?1 AND path = ?2",
        params![account_id, path],
        |r| r.get(0),
    )?)
}

/// Save the server's folders (path, name, role) and return those to sync, with the ids of all
/// to keep. Gmail's All Mail (role "all") is kept hidden as the archive: it is only where
/// archived mail goes, and syncing it would show all mail twice.
pub fn save_folders<'a>(
    conn: &Connection,
    account_id: i64,
    remote: impl Iterator<Item = (&'a str, &'a str, &'a str)>,
) -> Result<(Vec<(i64, String, String)>, Vec<i64>)> {
    let (mut synced, mut kept) = (Vec::new(), Vec::new());
    for (path, name, role) in remote {
        let all = role == "all";
        let id = upsert_folder(conn, account_id, path, name, if all { "archive" } else { role })?;
        kept.push(id);
        if all {
            hide_folder(conn, id)?;
        } else {
            synced.push((id, path.to_string(), name.to_string()));
        }
    }
    Ok((synced, kept))
}

/// Keep a folder out of the folder list and out of sync (Gmail's All Mail).
pub fn hide_folder(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("UPDATE folders SET hidden = 1 WHERE id = ?1", [id])?;
    Ok(())
}

/// One successful LIST may still be truncated. Keep the cache until a second
/// successful listing confirms the omission. Any sighting resets the grace period.
pub(crate) fn confirm_omissions(conn: &Connection, account: i64, mut kept: Vec<i64>) -> Result<Vec<i64>> {
    let tx = conn.unchecked_transaction()?;
    let mut stmt = tx.prepare("SELECT id,missing_from_list FROM folders WHERE account_id=?1")?;
    let rows = stmt.query_map([account],|r| Ok((r.get::<_,i64>(0)?,r.get::<_,bool>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);
    for (id,previous) in rows {
        let missing = !kept.contains(&id);
        if missing != previous {
            tx.execute("UPDATE folders SET missing_from_list=?2 WHERE id=?1",params![id,missing])?;
            if missing { kept.push(id); }
        }
    }
    tx.commit()?;
    Ok(kept)
}

/// Drop local folders that no longer exist on the server.
pub fn keep_only_folders<'a>(db: impl Into<Turns<'a>>, account_id: i64, keep: &[i64]) -> Result<()> {
    let db = db.into();
    let local: Vec<i64> = db.turn(|conn| {
        let mut stmt = conn.prepare("SELECT id FROM folders WHERE account_id = ?1")?;
        let rows = stmt.query_map([account_id], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    })?;
    for id in local.into_iter().filter(|id| !keep.contains(id)) {
        delete_folder_messages(db, id)?;
        db.turn(|conn| Ok(conn.execute("DELETE FROM folders WHERE id = ?1", [id])?))?;
    }
    Ok(())
}

/// Every folder with its unread count, in the order of the folder list.
const FOLDERS: &str = "SELECT f.id, f.account_id, f.name, f.role, f.favorite, COALESCE(u.unread, 0)
           FROM folders f JOIN accounts a ON a.id = f.account_id
           LEFT JOIN (SELECT mf.folder_id, count(*) AS unread FROM messages m
                        JOIN message_folders mf ON mf.message_id = m.id JOIN folders fs ON fs.id = mf.folder_id
                       WHERE m.unread = 1 AND (m.screened = 0 OR fs.role != 'inbox') GROUP BY mf.folder_id) u ON u.folder_id = f.id
          WHERE f.hidden = 0
          ORDER BY a.position, a.id,
                   CASE f.role WHEN 'inbox' THEN 0 WHEN 'drafts' THEN 1 WHEN 'sent' THEN 2 WHEN 'trash' THEN 3
                               WHEN 'junk' THEN 4 WHEN 'archive' THEN 5 ELSE 6 END,
                   f.name COLLATE NOCASE";

pub fn list_folders(conn: &Connection) -> Result<Vec<Folder>> {
    let mut stmt = conn.prepare(FOLDERS)?;
    let rows = stmt.query_map([], |r| {
        Ok(Folder {
            id: r.get(0)?,
            account_id: r.get(1)?,
            name: r.get(2)?,
            role: r.get(3)?,
            favorite: r.get(4)?,
            unread: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Mark every message in a folder (or in all inboxes) as read here, and queue the
/// same for the server. Returns the accounts to wake.
pub fn mark_folder_read(conn: &Connection, folder_id: i64) -> Result<Vec<i64>> {
    let tx = conn.unchecked_transaction()?;
    let ids = super::list_ids(&tx, folder_id, None, Some("unread"), crate::now())?;
    let mut accounts = std::collections::BTreeSet::new();
    let mut groups = std::collections::BTreeMap::new();
    for id in ids {
        super::set_local_flags(&tx, id, Some(false), None, None)?;
        if let Some(loc) = super::location(&tx, id)? {
            groups.entry((loc.account_id,loc.folder_path,loc.validity)).or_insert_with(Vec::new).push(loc.uid);
        }
    }
    for ((account,path,validity),uids) in groups {
        accounts.insert(account);
        for batch in uids.chunks(250) {
            let payload = serde_json::json!({"srcPath":path,"uidValidity":validity,
                "uid":batch[0],"uids":batch,"flag":"\\Seen","on":true});
            enqueue_op(&tx,account,"flag",&payload,0)?;
        }
    }
    tx.commit()?;
    Ok(accounts.into_iter().collect())
}

pub fn set_favorite(conn: &Connection, folder_id: i64, favorite: bool) -> Result<()> {
    conn.execute(
        "UPDATE folders SET favorite = ?2 WHERE id = ?1",
        params![folder_id, favorite],
    )?;
    Ok(())
}

pub fn folder_uid_validity(conn: &Connection, folder_id: i64) -> Result<Option<u32>> {
    Ok(conn.query_row(
        "SELECT uid_validity FROM folders WHERE id = ?1",
        [folder_id],
        |r| r.get(0),
    )?)
}

pub fn set_folder_uid_validity(
    conn: &Connection,
    folder_id: i64,
    uid_validity: Option<u32>,
) -> Result<()> {
    conn.execute(
        // A new UIDVALIDITY means a new first import.
        "UPDATE folders SET imported = imported AND uid_validity IS ?2, uid_validity = ?2 WHERE id = ?1",
        params![folder_id, uid_validity],
    )?;
    Ok(())
}

/// Whether the folder's first import completed under its current UIDVALIDITY.
pub fn folder_imported(conn: &Connection, folder_id: i64) -> Result<bool> {
    Ok(conn.query_row("SELECT imported FROM folders WHERE id = ?1", [folder_id], |r| r.get(0))?)
}

/// The folder's first import has completed.
pub fn set_folder_imported(conn: &Connection, folder_id: i64) -> Result<()> {
    conn.execute("UPDATE folders SET imported = 1 WHERE id = ?1", [folder_id])?;
    Ok(())
}

/// Delete every message of a folder, a part at a time. Cut short, it is done by the next call.
pub fn delete_folder_messages<'a>(db: impl Into<Turns<'a>>, folder_id: i64) -> Result<()> {
    let db = db.into();
    let part = |conn: &Connection| {
        Ok(conn.execute(
            "DELETE FROM messages WHERE id IN (SELECT message_id FROM message_folders WHERE folder_id = ?1 LIMIT ?2)",
            params![folder_id, PART as i64],
        )?)
    };
    while db.turn(part)? > 0 {}
    Ok(())
}

pub fn folder_by_role(
    conn: &Connection,
    account_id: i64,
    role: &str,
) -> Result<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, path FROM folders WHERE account_id = ?1 AND role = ?2 ORDER BY id LIMIT 1",
            params![account_id, role],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub fn folder_by_name(conn: &Connection, account_id: i64, name: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM folders WHERE account_id = ?1 AND (name = ?2 COLLATE NOCASE OR role = lower(?2)) ORDER BY id LIMIT 1",
            params![account_id, name],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn folder_path(conn: &Connection, folder_id: i64) -> Result<(i64, String)> {
    Ok(conn.query_row(
        "SELECT account_id, path FROM folders WHERE id = ?1",
        [folder_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

pub fn account_folders(conn: &Connection, account_id: i64) -> Result<Vec<(i64, String)>> {
    let mut stmt = conn.prepare("SELECT id, path FROM folders WHERE account_id = ?1")?;
    let rows = stmt.query_map([account_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The colours a label may have: the interface's tones.
pub const LABEL_COLOURS: [&str; 6] = ["brand", "success", "warning", "danger", "ai", "muted"];

fn label_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err(crate::error::Error(
            "A label needs a name of 1 to 60 characters.".into(),
        ));
    }
    Ok(name.to_string())
}

fn label_colour(colour: &str) -> Result<&str> {
    LABEL_COLOURS
        .iter()
        .copied()
        .find(|c| *c == colour)
        .ok_or_else(|| crate::error::Error(format!("\"{colour}\" is not a label colour.")))
}

/// Every label: those created, then any a message carries that was never created (shown muted).
/// The label lists messages carry; read from an index of only the labelled messages.
const CARRIED_LABELS: &str = "SELECT DISTINCT categories FROM messages WHERE categories <> '[]'";

pub fn list_labels(conn: &Connection) -> Result<Vec<Label>> {
    let mut stmt = conn.prepare(
        "SELECT name, colour, in_nav FROM labels ORDER BY position, name COLLATE NOCASE",
    )?;
    let mut labels: Vec<Label> = stmt
        .query_map([], |r| {
            Ok(Label {
                name: r.get(0)?,
                colour: r.get(1)?,
                in_nav: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(CARRIED_LABELS)?;
    let mut carried: Vec<String> = Vec::new();
    for json in stmt.query_map([], |r| r.get::<_, String>(0))? {
        for name in serde_json::from_str::<Vec<String>>(&json?).unwrap_or_default() {
            if !labels.iter().any(|l| l.name.eq_ignore_ascii_case(&name))
                && !carried.iter().any(|c| c.eq_ignore_ascii_case(&name))
            {
                carried.push(name);
            }
        }
    }
    carried.sort_by_key(|n| n.to_lowercase());
    labels.extend(carried.into_iter().map(|name| Label {
        name,
        colour: "muted".into(),
        in_nav: false,
    }));
    Ok(labels)
}

/// Create a label; an existing one of the same name (any case) is an error.
pub fn create_label(conn: &Connection, name: &str, colour: &str) -> Result<Label> {
    let name = label_name(name)?;
    let colour = label_colour(colour)?;
    if list_labels(conn)?
        .iter()
        .any(|l| l.name.eq_ignore_ascii_case(&name))
    {
        return Err(crate::error::Error(format!(
            "There is already a label \"{name}\"."
        )));
    }
    conn.execute("INSERT INTO labels (name, colour, position) VALUES (?1, ?2, (SELECT COALESCE(MAX(position), 0) + 1 FROM labels))", params![name, colour])?;
    Ok(Label {
        name,
        colour: colour.into(),
        in_nav: true,
    })
}

/// Rename a label, on every message that carries it too.
pub fn rename_label(conn: &Connection, from: &str, to: &str) -> Result<()> {
    let to = label_name(to)?;
    if !from.eq_ignore_ascii_case(&to)
        && list_labels(conn)?
            .iter()
            .any(|l| l.name.eq_ignore_ascii_case(&to))
    {
        return Err(crate::error::Error(format!(
            "There is already a label \"{to}\"."
        )));
    }
    let tx = conn.unchecked_transaction()?;
    if tx.execute(
        "UPDATE labels SET name = ?2 WHERE name = ?1",
        params![from, to],
    )? == 0
    {
        tx.execute(
            "INSERT INTO labels (name, colour, position, in_nav) VALUES (?1, 'muted', 0, 0)",
            params![to],
        )?;
    }
    let rows: Vec<(i64, String)> = {
        let mut stmt =
            tx.prepare("SELECT id, categories FROM messages WHERE categories <> '[]'")?;
        let found = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        found
    };
    for (id, json) in rows {
        let mut names: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
        if !names.iter().any(|n| n.eq_ignore_ascii_case(from)) {
            continue;
        }
        names.retain(|n| !n.eq_ignore_ascii_case(from) && !n.eq_ignore_ascii_case(&to));
        names.push(to.clone());
        tx.execute(
            "UPDATE messages SET categories = ?2 WHERE id = ?1",
            params![id, serde_json::to_string(&names)?],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Give a label a colour; a label only carried by messages is created with it.
pub fn set_label_colour(conn: &Connection, name: &str, colour: &str) -> Result<()> {
    let colour = label_colour(colour)?;
    if conn.execute(
        "UPDATE labels SET colour = ?2 WHERE name = ?1",
        params![name, colour],
    )? == 0
    {
        let name = label_name(name)?;
        conn.execute("INSERT INTO labels (name, colour, position, in_nav) VALUES (?1, ?2, (SELECT COALESCE(MAX(position), 0) + 1 FROM labels), 0)", params![name, colour])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::db::{insert_account, lock, turns_of_another, Db};

    fn plan(conn: &Connection, sql: &str) -> String {
        let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        stmt.query_map([], |r| r.get::<_, String>(3))
            .unwrap()
            .map(|r| r.unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn unread_counts_read_the_unread_mail_once_not_once_per_folder() {
        let conn = crate::store::open_in_memory().unwrap();
        let plan = plan(&conn, FOLDERS);
        assert!(!plan.contains("CORRELATED"), "{plan}");
    }

    #[test]
    fn carried_labels_come_from_an_index_not_every_message() {
        let conn = crate::store::open_in_memory().unwrap();
        let plan: String = conn
            .query_row(&format!("EXPLAIN QUERY PLAN {CARRIED_LABELS}"), [], |r| {
                r.get(3)
            })
            .unwrap();
        assert!(
            plan.contains("COVERING INDEX messages_by_categories"),
            "{plan}"
        );
    }

    #[test]
    fn labels_are_created_renamed_on_their_messages_and_coloured() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'a@b.example', 'imap')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO messages (id, account_id, date, categories) VALUES (7, 1, 0, '[\"Travel\",\"Work\"]')", []).unwrap();
        // A label only a message carries is listed, muted.
        assert_eq!(
            list_labels(&conn).unwrap(),
            vec![
                Label {
                    name: "Travel".into(),
                    colour: "muted".into(),
                    in_nav: false
                },
                Label {
                    name: "Work".into(),
                    colour: "muted".into(),
                    in_nav: false
                }
            ]
        );
        create_label(&conn, " Launch ", "brand").unwrap();
        assert!(
            create_label(&conn, "launch", "ai").is_err(),
            "names are unique, any case"
        );
        assert!(
            create_label(&conn, "work", "ai").is_err(),
            "a carried label counts too"
        );
        assert!(create_label(&conn, "", "ai").is_err());
        assert!(
            create_label(&conn, "Other", "pink").is_err(),
            "only the interface's colours"
        );
        assert_eq!(
            list_labels(&conn).unwrap()[0],
            Label {
                name: "Launch".into(),
                colour: "brand".into(),
                in_nav: true
            }
        );

        rename_label(&conn, "Work", "Office").unwrap();
        let carried: String = conn
            .query_row("SELECT categories FROM messages WHERE id = 7", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Vec<String>>(&carried).unwrap(),
            ["Travel", "Office"]
        );
        assert!(rename_label(&conn, "Office", "launch").is_err());

        set_label_colour(&conn, "Travel", "danger").unwrap();
        set_label_colour(&conn, "Launch", "success").unwrap();
        assert!(set_label_colour(&conn, "Launch", "red").is_err());
        let names: Vec<(String, String, bool)> = list_labels(&conn)
            .unwrap()
            .into_iter()
            .map(|l| (l.name, l.colour, l.in_nav))
            .collect();
        // Only the label made here is listed in the navigation.
        assert_eq!(
            names,
            [
                ("Office".into(), "muted".into(), false),
                ("Launch".into(), "success".into(), true),
                ("Travel".into(), "danger".into(), false)
            ]
        );
    }

    /// A mailbox with two folders of mail, for work that gives the database away between parts.
    fn shared() -> (Db, i64, i64) {
        let mut conn = crate::store::open_in_memory().unwrap();
        let account = insert_account(&conn, "a@example.com", "A", "imap", &AccountSettings::default()).unwrap();
        let inbox = upsert_folder(&conn, account, "INBOX", "Inbox", "inbox").unwrap();
        let old = upsert_folder(&conn, account, "Old", "Old", "custom").unwrap();
        for folder in [inbox, old] {
            crate::sample_data::fill(&mut conn, account, folder, 100, 1_700_000_000).unwrap();
        }
        (Arc::new(Mutex::new(conn)), inbox, old)
    }

    #[test]
    fn emptying_a_large_folder_gives_the_database_away_between_parts() {
        let (db, inbox, old) = shared();
        let (done, others) = turns_of_another(&db, || delete_folder_messages(&db, old));
        done.unwrap();
        assert!(others >= 5, "{others}");
        let conn = lock(&db);
        let left = |folder: i64| conn.query_row("SELECT count(*) FROM message_folders WHERE folder_id = ?1", [folder], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((left(inbox), left(old)), (100, 0));
    }

    #[test]
    fn a_folder_gone_from_the_server_goes_in_parts_too() {
        let (db, inbox, _) = shared();
        let (done, others) = turns_of_another(&db, || keep_only_folders(&db, 1, &[inbox]));
        done.unwrap();
        assert!(others >= 5, "{others}");
        let conn = lock(&db);
        assert_eq!(conn.query_row("SELECT count(*) FROM folders", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert_eq!(conn.query_row("SELECT count(*) FROM messages", [], |r| r.get::<_, i64>(0)).unwrap(), 100);
    }

    #[test]
    fn gmails_all_mail_is_saved_as_a_hidden_archive_that_is_neither_listed_nor_synced() {
        let conn = crate::store::open_in_memory().unwrap();
        let account = insert_account(&conn, "k@x.test", "K", "imap", &Default::default()).unwrap();
        let remote = [("INBOX", "Inbox", "inbox"), ("[Gmail]/Alle Nachrichten", "Alle Nachrichten", "all")];
        let (synced, kept) = save_folders(&conn, account, remote.into_iter()).unwrap();
        assert_eq!(synced.iter().map(|f| f.1.as_str()).collect::<Vec<_>>(), ["INBOX"]);
        assert_eq!(kept.len(), 2);
        assert_eq!(folder_by_role(&conn, account, "archive").unwrap().unwrap(), (kept[1], "[Gmail]/Alle Nachrichten".into()));
        assert_eq!(list_folders(&conn).unwrap().iter().map(|f| f.id).collect::<Vec<_>>(), [kept[0]]);
    }
}
