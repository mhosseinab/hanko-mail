//! Accounts: adding, editing, ordering, removing, and the mail server whose sender checks they trust.

use std::collections::HashMap;

use rusqlite::{params, Connection};

use super::{get_setting, set_setting, Turns};
use crate::error::Result;
use crate::model::*;

pub fn insert_account(
    conn: &Connection,
    address: &str,
    display_name: &str,
    kind: &str,
    settings: &AccountSettings,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO accounts (address, display_name, kind, settings, position)
         VALUES (?1, ?2, ?3, ?4, (SELECT coalesce(max(position), 0) + 1 FROM accounts))",
        params![
            address,
            display_name,
            kind,
            serde_json::to_string(settings)?
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Replace an account's name and servers. Its address, mail, folders and place stay.
pub fn update_account(
    conn: &Connection,
    account_id: i64,
    display_name: &str,
    kind: &str,
    settings: &AccountSettings,
) -> Result<()> {
    conn.execute(
        // The delete-from-server choice has its own switch; an edit started before it was
        // flipped must not undo it.
        "UPDATE accounts SET display_name = ?2, kind = ?3, settings = json_set(?4, '$.deleteFromServer',
           CASE WHEN json_extract(settings, '$.deleteFromServer') THEN json('true') ELSE json('false') END)
         WHERE id = ?1",
        params![
            account_id,
            display_name,
            kind,
            serde_json::to_string(settings)?
        ],
    )?;
    Ok(())
}

pub fn list_accounts(conn: &Connection) -> Result<Vec<Account>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.address, a.display_name, a.kind, (SELECT value FROM settings WHERE key = 'auth_server_' || a.id), a.settings,
                (SELECT value FROM settings WHERE key = 'account_name_' || a.id)
           FROM accounts a ORDER BY a.position, a.id",
    )?;
    let rows = stmt.query_map([], |r| {
        let settings =
            serde_json::from_str::<AccountSettings>(&r.get::<_, String>(5)?).unwrap_or_default();
        // The table stores an Outlook account as "imap"; its settings say it is Outlook.
        let kind = match settings.kind() {
            "outlook" => "outlook".to_string(),
            "pop3" => "pop3".to_string(),
            _ => r.get(3)?,
        };
        let address: String = r.get(1)?;
        let display_name: String = r.get(2)?;
        let name = r
            .get::<_, Option<String>>(6)?
            .unwrap_or_else(|| default_account_name(&kind, &address, &display_name));
        Ok(Account {
            id: r.get(0)?,
            address,
            name,
            display_name,
            kind,
            auth_server: r.get(4)?,
            oauth: settings.provider().is_some(),
            imap: settings.imap.clone(),
            smtp: settings.smtp.clone(),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What an account is called in the app until it is named: for a Gmail or Outlook sign-in the
/// person's name from the provider, otherwise (or with no name) its address.
pub fn default_account_name(kind: &str, address: &str, display_name: &str) -> String {
    match (kind, display_name.trim()) {
        ("gmail" | "outlook", name) if !name.is_empty() => name.into(),
        _ => address.into(),
    }
}

/// Name an account in the app; a blank name goes back to the default. Recipients never see it.
pub fn rename_account(conn: &Connection, account_id: i64, name: &str) -> Result<()> {
    let key = format!("account_name_{account_id}");
    match name.trim() {
        "" => conn.execute("DELETE FROM settings WHERE key = ?1", [key])?,
        name => {
            set_setting(conn, &key, name)?;
            0
        }
    };
    Ok(())
}

/// The name recipients see on mail sent from the account.
pub fn set_sender_name(conn: &Connection, account_id: i64, name: &str) -> Result<()> {
    conn.execute(
        "UPDATE accounts SET display_name = ?2 WHERE id = ?1",
        params![account_id, name.trim()],
    )?;
    Ok(())
}

/// Give an account the provider's name for the person when it has none yet. True when it did.
pub fn fill_sender_name(conn: &Connection, account_id: i64, name: &str) -> Result<bool> {
    let changed = conn.execute(
        "UPDATE accounts SET display_name = ?2 WHERE id = ?1 AND trim(display_name) = '' AND ?2 <> ''",
        params![account_id, name.trim()],
    )?;
    Ok(changed > 0)
}

/// Put the accounts in the given order. Accounts that are not named keep their place after them.
pub fn reorder_accounts(conn: &mut Connection, ids: &[i64]) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE accounts SET position = position + ?1",
        [ids.len() as i64],
    )?;
    for (index, id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE accounts SET position = ?1 WHERE id = ?2",
            params![index as i64 + 1, id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// The mail server whose sender checks this account trusts.
pub fn auth_server(conn: &Connection, account_id: i64) -> Result<Option<String>> {
    get_setting(conn, &format!("auth_server_{account_id}"))
}

/// Fewest messages with sender checks before a server is learned, and the share of
/// them (in percent) that it must have written. A sender who can write the topmost
/// Authentication-Results header (the provider adds none, or keeps forged ones) would
/// otherwise choose the trusted server by sending a handful of messages.
const LEARN_AT_LEAST: i64 = 50;

const LEARN_SHARE_PERCENT: i64 = 80;

/// The server that writes the sender checks for providers known to add them, so that
/// for these accounts nothing is learned from the mailbox at all.
pub fn known_auth_server(settings: &AccountSettings) -> Option<&'static str> {
    match settings.kind() {
        "gmail" => Some("mx.google.com"),
        "outlook" => Some("mx.microsoft.com"),
        _ => None,
    }
}

/// Decide whose sender checks to believe for an account: the provider's known server,
/// or, for other providers, the server named in nearly all of its mail. Returns true
/// when the choice changed.
pub fn learn_auth_server<'a>(db: impl Into<Turns<'a>>, account_id: i64) -> Result<bool> {
    let db = db.into();
    let (_, settings) = db.turn(|conn| account_settings(conn, account_id))?;
    let learned = match known_auth_server(&settings) {
        Some(server) => Some(server.to_string()),
        None => most_named_server(db, account_id)?,
    };
    db.turn(|conn| {
        if learned == auth_server(conn, account_id)? {
            return Ok(false);
        }
        let key = format!("auth_server_{account_id}");
        match learned {
            Some(server) => set_setting(conn, &key, &server)?,
            None => {
                conn.execute("DELETE FROM settings WHERE key = ?1", [key])?;
            }
        }
        Ok(true)
    })
}

/// The server named in nearly all of an account's sender checks, when there are enough of them.
fn most_named_server(db: Turns, account_id: i64) -> Result<Option<String>> {
    let (mut checked, mut named) = (0, HashMap::<String, i64>::new());
    db.ranges(|conn, (first, last)| {
        let mut stmt = conn.prepare_cached(
            "SELECT CASE WHEN auth LIKE 'id=%' THEN substr(auth, 4, instr(auth || ';', ';') - 4) END AS server, count(*)
               FROM messages WHERE id BETWEEN ?2 AND ?3 AND account_id = ?1 AND auth IS NOT NULL GROUP BY server",
        )?;
        let rows = stmt.query_map([account_id, first, last], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (server, count) = row?;
            checked += count;
            if let Some(server) = server {
                *named.entry(server).or_default() += count;
            }
        }
        Ok(())
    })?;
    let top = named.into_iter().max_by_key(|(_, n)| *n);
    Ok(top.filter(|(_, n)| *n >= LEARN_AT_LEAST && *n * 100 >= checked * LEARN_SHARE_PERCENT).map(|(server, _)| server))
}

/// The account's address and server settings.
pub fn account_settings(conn: &Connection, account_id: i64) -> Result<(String, AccountSettings)> {
    let (address, json): (String, String) = conn.query_row(
        "SELECT address, settings FROM accounts WHERE id = ?1",
        [account_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((address, serde_json::from_str(&json)?))
}

/// Whether a message deleted here is also deleted on the (POP3) server.
pub fn set_delete_from_server(conn: &Connection, account_id: i64, on: bool) -> Result<()> {
    let (_, mut settings) = account_settings(conn, account_id)?;
    settings.delete_from_server = on;
    conn.execute(
        "UPDATE accounts SET settings = ?2 WHERE id = ?1",
        params![account_id, serde_json::to_string(&settings)?],
    )?;
    Ok(())
}

/// Delete up to `limit` of an account's messages; returns how many went. A large mailbox is
/// removed in such steps, so the database is not held for the whole removal.
pub fn delete_account_messages(conn: &Connection, account_id: i64, limit: usize) -> Result<usize> {
    Ok(conn.execute(
        "DELETE FROM messages WHERE id IN (SELECT id FROM messages WHERE account_id = ?1 LIMIT ?2)",
        params![account_id, limit as i64],
    )?)
}

/// Delete an account and everything stored for it.
pub fn delete_account(conn: &Connection, account_id: i64) -> Result<()> {
    conn.execute("DELETE FROM messages WHERE account_id = ?1", [account_id])?;
    conn.execute("DELETE FROM accounts WHERE id = ?1", [account_id])?;
    conn.execute(
        "DELETE FROM settings WHERE key = ?1",
        [format!("account_name_{account_id}")],
    )?;
    Ok(())
}

pub fn account_exists(conn: &Connection, account_id: i64) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?1)",
        [account_id],
        |r| r.get(0),
    )?)
}

pub fn account_identity(conn: &Connection, account_id: i64) -> Result<(String, String, String)> {
    Ok(conn.query_row(
        "SELECT address, display_name, kind FROM accounts WHERE id = ?1",
        [account_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::upsert_folder;

    fn add_mail_checked_by(conn: &Connection, account: i64, server: &str, count: usize) {
        for _ in 0..count {
            conn.execute(
                "INSERT INTO messages (account_id, date, auth) VALUES (?1, 0, ?2)",
                params![account, format!("id={server};dmarc=pass")],
            )
            .unwrap();
        }
    }

    #[test]
    fn a_handful_of_forged_checks_does_not_choose_the_trusted_server() {
        let conn = crate::store::open_in_memory().unwrap();
        let account = insert_account(
            &conn,
            "ann@small.example",
            "Ann",
            "imap",
            &AccountSettings::default(),
        )
        .unwrap();
        add_mail_checked_by(&conn, account, "mx.attacker.example", 10);
        assert!(!learn_auth_server(&conn, account).unwrap());
        assert_eq!(
            auth_server(&conn, account).unwrap(),
            None,
            "10 messages are far too few"
        );

        // The provider's own server, in nearly all of a larger mailbox, is learned.
        add_mail_checked_by(&conn, account, "mx.small.example", 60);
        assert!(learn_auth_server(&conn, account).unwrap());
        assert_eq!(
            auth_server(&conn, account).unwrap().as_deref(),
            Some("mx.small.example")
        );

        // A server named in only a part of the mail is not believed, even when it is the most common.
        add_mail_checked_by(&conn, account, "mx.attacker.example", 20);
        assert!(learn_auth_server(&conn, account).unwrap());
        assert_eq!(
            auth_server(&conn, account).unwrap(),
            None,
            "60 of 90 is less than 80%"
        );
    }

    #[test]
    fn the_trusted_server_is_learned_in_parts() {
        let conn = crate::store::open_in_memory().unwrap();
        let account = insert_account(&conn, "ann@small.example", "Ann", "imap", &AccountSettings::default()).unwrap();
        add_mail_checked_by(&conn, account, "mx.small.example", 190);
        add_mail_checked_by(&conn, account, "mx.other.example", 10);
        let db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        let (learned, others) = crate::db::turns_of_another(&db, || learn_auth_server(&db, account));
        assert!(learned.unwrap());
        assert!(others >= 4, "{others}");
        assert_eq!(auth_server(&crate::db::lock(&db), account).unwrap().as_deref(), Some("mx.small.example"));
    }

    #[test]
    fn gmail_trusts_googles_server_without_learning() {
        let conn = crate::store::open_in_memory().unwrap();
        let settings: AccountSettings = serde_json::from_value(serde_json::json!({ "imap": { "host": "imap.gmail.com", "port": 993, "security": "tls", "username": "ann@gmail.com" } })).unwrap();
        let account = insert_account(&conn, "ann@gmail.com", "Ann", "gmail", &settings).unwrap();
        add_mail_checked_by(&conn, account, "mx.attacker.example", 100);
        learn_auth_server(&conn, account).unwrap();
        assert_eq!(
            auth_server(&conn, account).unwrap().as_deref(),
            Some("mx.google.com")
        );
    }

    #[test]
    fn a_microsoft_account_trusts_microsofts_server_without_learning() {
        use crate::model::Provider;
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings {
            oauth: true,
            provider: Some(Provider::Microsoft),
            ..Default::default()
        };
        let account = insert_account(&conn, "katy@outlook.com", "Katy", "imap", &settings).unwrap();
        add_mail_checked_by(&conn, account, "mx.attacker.example", 100);
        learn_auth_server(&conn, account).unwrap();
        assert_eq!(
            auth_server(&conn, account).unwrap().as_deref(),
            Some("mx.microsoft.com")
        );
    }

    #[test]
    fn an_outlook_account_fits_the_table_and_is_listed_as_outlook() {
        use crate::model::Provider;
        let conn = crate::store::open_in_memory().unwrap();
        let outlook = AccountSettings {
            oauth: true,
            provider: Some(Provider::Microsoft),
            ..Default::default()
        };
        let google = AccountSettings {
            oauth: true,
            ..Default::default()
        };
        // The table accepts only the kinds it was made with.
        assert!(insert_account(&conn, "x@example.test", "x", "outlook", &outlook).is_err());
        insert_account(
            &conn,
            "katy@outlook.com",
            "Katy",
            outlook.stored_kind(),
            &outlook,
        )
        .unwrap();
        insert_account(
            &conn,
            "katy@gmail.com",
            "Katy",
            google.stored_kind(),
            &google,
        )
        .unwrap();
        insert_account(
            &conn,
            "katy@example.test",
            "Katy",
            AccountSettings::default().stored_kind(),
            &AccountSettings::default(),
        )
        .unwrap();
        let kinds: Vec<String> = list_accounts(&conn)
            .unwrap()
            .into_iter()
            .map(|a| a.kind)
            .collect();
        assert_eq!(kinds, ["outlook", "gmail", "imap"]);
    }

    #[test]
    fn editing_an_account_keeps_its_mail_and_its_place() {
        let mut conn = crate::store::open_in_memory().unwrap();
        let first = insert_account(
            &conn,
            "ann@example.test",
            "Ann",
            "imap",
            &AccountSettings::default(),
        )
        .unwrap();
        let second = insert_account(
            &conn,
            "bob@example.test",
            "Bob",
            "imap",
            &AccountSettings::default(),
        )
        .unwrap();
        let folder = upsert_folder(&conn, first, "INBOX", "Inbox", "inbox").unwrap();
        crate::sample_data::fill(&mut conn, first, folder, 5, 1_700_000_000).unwrap();
        let settings: AccountSettings = serde_json::from_value(serde_json::json!({
            "imap": { "host": "imap.example.test", "port": 143, "security": "starttls", "username": "ann@example.test" },
            "smtp": { "host": "smtp.new.example", "port": 465, "security": "tls", "username": "ann@example.test" }
        }))
        .unwrap();
        update_account(&conn, first, "Ann B", settings.stored_kind(), &settings).unwrap();

        let accounts = list_accounts(&conn).unwrap();
        assert_eq!(
            accounts.iter().map(|a| a.id).collect::<Vec<_>>(),
            [first, second],
            "the order stays"
        );
        let ann = &accounts[0];
        assert_eq!(
            (ann.address.as_str(), ann.display_name.as_str()),
            ("ann@example.test", "Ann B")
        );
        assert_eq!(ann.imap.as_ref().map(|s| s.port), Some(143));
        assert_eq!(
            ann.smtp.as_ref().map(|s| s.host.as_str()),
            Some("smtp.new.example")
        );
        // Its mail is still there, under the same account.
        let count: i64 = conn
            .query_row(
                "SELECT count(*) FROM messages WHERE account_id = ?1",
                [first],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 5);
    }

    #[test]
    fn accounts_are_listed_in_the_order_the_user_chose() {
        let mut conn = crate::store::open_in_memory().unwrap();
        let ids: Vec<i64> = ["a", "b", "c"]
            .iter()
            .map(|n| {
                insert_account(
                    &conn,
                    &format!("{n}@example.test"),
                    n,
                    "imap",
                    &AccountSettings::default(),
                )
                .unwrap()
            })
            .collect();
        let order = |conn: &Connection| {
            list_accounts(conn)
                .unwrap()
                .iter()
                .map(|a| a.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&conn), ids);
        reorder_accounts(&mut conn, &[ids[2], ids[0], ids[1]]).unwrap();
        assert_eq!(order(&conn), [ids[2], ids[0], ids[1]]);
        // An account that the list leaves out stays after the named ones, and a new one goes last.
        reorder_accounts(&mut conn, &[ids[1], ids[2]]).unwrap();
        let new = insert_account(
            &conn,
            "d@example.test",
            "d",
            "imap",
            &AccountSettings::default(),
        )
        .unwrap();
        assert_eq!(order(&conn), [ids[1], ids[2], ids[0], new]);
    }

    #[test]
    fn removing_an_account_in_steps_leaves_nothing_of_it_and_keeps_the_others() {
        let mut conn = crate::store::open_in_memory().unwrap();
        let gone = insert_account(
            &conn,
            "old@example.test",
            "Old",
            "imap",
            &AccountSettings::default(),
        )
        .unwrap();
        let kept = insert_account(
            &conn,
            "kept@example.test",
            "Kept",
            "imap",
            &AccountSettings::default(),
        )
        .unwrap();
        for account in [gone, kept] {
            let folder = upsert_folder(&conn, account, "INBOX", "Inbox", "inbox").unwrap();
            crate::sample_data::fill(&mut conn, account, folder, 25, 1_700_000_000).unwrap();
        }
        let mut steps = 0;
        while delete_account_messages(&conn, gone, 10).unwrap() > 0 {
            steps += 1;
        }
        assert_eq!(steps, 3);
        delete_account(&conn, gone).unwrap();
        assert!(!account_exists(&conn, gone).unwrap());
        let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(count("SELECT count(*) FROM messages"), 25);
        assert_eq!(count("SELECT count(*) FROM folders"), 1);
        assert_eq!(
            count("SELECT count(*) FROM bodies"),
            count("SELECT count(*) FROM bodies WHERE message_id IN (SELECT id FROM messages)")
        );
        assert_eq!(count("SELECT count(*) FROM message_folders"), 25);
        assert!(account_exists(&conn, kept).unwrap());
    }

    #[test]
    fn an_account_name_is_its_own_and_not_the_name_recipients_see() {
        let conn = crate::store::open_in_memory().unwrap();
        let account = insert_account(
            &conn,
            "ann@small.example",
            "Ann",
            "imap",
            &AccountSettings::default(),
        )
        .unwrap();
        let name = |conn: &Connection| list_accounts(conn).unwrap()[0].name.clone();
        assert_eq!(name(&conn), "ann@small.example", "until named, the address");

        rename_account(&conn, account, "  Work ").unwrap();
        assert_eq!(name(&conn), "Work");
        assert_eq!(list_accounts(&conn).unwrap()[0].display_name, "Ann");

        set_sender_name(&conn, account, " Ann Lee ").unwrap();
        assert_eq!(list_accounts(&conn).unwrap()[0].display_name, "Ann Lee");
        assert_eq!(name(&conn), "Work");

        rename_account(&conn, account, " ").unwrap();
        assert_eq!(
            name(&conn),
            "ann@small.example",
            "a blank name goes back to the default"
        );

        rename_account(&conn, account, "Work").unwrap();
        delete_account(&conn, account).unwrap();
        assert_eq!(
            get_setting(&conn, &format!("account_name_{account}")).unwrap(),
            None
        );
    }

    #[test]
    fn a_provider_account_is_named_after_the_person_or_else_its_address() {
        assert_eq!(
            default_account_name("gmail", "a@gmail.com", "Ann Lee"),
            "Ann Lee"
        );
        assert_eq!(
            default_account_name("outlook", "a@outlook.com", " "),
            "a@outlook.com"
        );
        assert_eq!(
            default_account_name("imap", "a@b.example", "Ann"),
            "a@b.example"
        );
    }

    #[test]
    fn a_reconnect_fills_a_missing_sender_name_and_keeps_a_chosen_one() {
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings::default();
        let blank = insert_account(&conn, "a@gmail.com", "", "gmail", &settings).unwrap();
        let named = insert_account(&conn, "b@gmail.com", "Bee", "gmail", &settings).unwrap();
        assert!(fill_sender_name(&conn, blank, " Ann Lee ").unwrap());
        assert!(!fill_sender_name(&conn, named, "Someone Else").unwrap());
        assert!(!fill_sender_name(&conn, blank, "Later").unwrap());
        let names: Vec<_> = list_accounts(&conn)
            .unwrap()
            .into_iter()
            .map(|a| (a.display_name, a.name))
            .collect();
        assert_eq!(
            names,
            [
                ("Ann Lee".into(), "Ann Lee".into()),
                ("Bee".into(), "Bee".into())
            ]
        );
    }

    #[test]
    fn a_pop3_account_is_stored_and_listed_as_pop3() {
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings {
            pop3: Some(ServerSettings {
                host: "pop.example.test".into(),
                port: 995,
                security: Security::Tls,
                username: "ann".into(),
                trusted_certificate: None,
            }),
            ..Default::default()
        };
        insert_account(&conn, "ann@example.test", "Ann", settings.stored_kind(), &settings).unwrap();
        let listed = list_accounts(&conn).unwrap();
        assert_eq!(listed[0].kind, "pop3");
        assert!(!settings.delete_from_server, "server copies are kept unless asked");
    }

    #[test]
    fn deleting_from_the_server_is_turned_on_and_off_and_kept() {
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings::default();
        let id = insert_account(&conn, "ann@example.test", "Ann", "imap", &settings).unwrap();
        set_delete_from_server(&conn, id, true).unwrap();
        assert!(account_settings(&conn, id).unwrap().1.delete_from_server);
        set_delete_from_server(&conn, id, false).unwrap();
        assert!(!account_settings(&conn, id).unwrap().1.delete_from_server);
    }

    #[test]
    fn an_account_edit_keeps_the_delete_from_server_choice_made_meanwhile() {
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings::default();
        let id = insert_account(&conn, "ann@example.test", "Ann", "imap", &settings).unwrap();
        // The edit was planned from settings read before the choice changed.
        set_delete_from_server(&conn, id, true).unwrap();
        update_account(&conn, id, "Ann", "imap", &settings).unwrap();
        assert!(account_settings(&conn, id).unwrap().1.delete_from_server);
    }
}
