//! Settings stored as key and value, and the files the user chose in the file dialog.

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;

pub fn remember_picked(conn: &Connection, path: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO picked_files (path, picked_at) VALUES (?1, ?2) ON CONFLICT (path) DO UPDATE SET picked_at = excluded.picked_at",
        params![path, chrono::Utc::now().timestamp()],
    )?;
    Ok(())
}

/// How long a chosen file is remembered when no draft uses it.
const KEEP_PICKS_FOR: i64 = 7 * 86_400;

/// Forget files chosen more than a week ago that no saved draft still attaches. The list
/// is a history of the user's files, so it is kept only as long as it is needed.
pub fn forget_old_picks(conn: &Connection, now: i64) -> Result<usize> {
    Ok(conn.execute(
        "DELETE FROM picked_files WHERE picked_at < ?1
           AND NOT EXISTS (SELECT 1 FROM drafts d WHERE instr(d.content, json_quote(picked_files.path)) > 0)",
        [now - KEEP_PICKS_FOR],
    )?)
}

/// True when the user chose this file in the file dialog at some point.
pub fn was_picked(conn: &Connection, path: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM picked_files WHERE path = ?1)",
        [path],
        |r| r.get(0),
    )?)
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value", params![key, value])?;
    Ok(())
}

/// What a notification of new mail says, under the reader's settings (E5): nothing when
/// notifications are off, or off for this account ("notify_muted", a JSON list of account ids);
/// the sender and subject only when "notify_details" is not off.
pub fn announcement(
    conn: &Connection,
    account_id: i64,
    account_name: &str,
    mail: &[(String, String)],
) -> Result<Option<(String, String)>> {
    if mail.is_empty() || get_setting(conn, "notifications")?.as_deref() == Some("off") {
        return Ok(None);
    }
    let muted: Vec<i64> = get_setting(conn, "notify_muted")?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    if muted.contains(&account_id) {
        return Ok(None);
    }
    if get_setting(conn, "notify_details")?.as_deref() == Some("off") {
        let title = if mail.len() == 1 {
            "New mail".to_string()
        } else {
            format!("{} new messages", mail.len())
        };
        return Ok(Some((title, format!("In {account_name}"))));
    }
    Ok(Some(match mail {
        [(from, subject)] => (from.clone(), subject.clone()),
        many => (
            format!("{} new messages", many.len()),
            many.iter()
                .take(3)
                .map(|m| m.0.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ),
    }))
}

/// Settings with a fixed set of choices (E8); any other key takes any value.
pub fn setting_allowed(key: &str, value: &str) -> bool {
    match key {
        "ai_files" | "ai_look_up" | "ai_translate_plain" | "files_older" => matches!(value, "on" | "off"),
        "list_density" => matches!(value, "roomy" | "cozy" | "compact"),
        "reading_pane" => matches!(value, "right" | "below" | "full"),
        "notify_for" => matches!(value, "all" | "focused" | "priority"),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::insert_account;
    use crate::model::AccountSettings;

    #[test]
    fn new_mail_is_announced_as_the_settings_say() {
        let conn = crate::store::open_in_memory().unwrap();
        let one = [("Lena Meyer".to_string(), "Launch checklist".to_string())];
        assert_eq!(
            announcement(&conn, 2, "Work", &one).unwrap(),
            Some(("Lena Meyer".into(), "Launch checklist".into()))
        );
        // Off for this account: nothing; another account still is announced.
        set_setting(&conn, "notify_muted", "[2]").unwrap();
        assert_eq!(announcement(&conn, 2, "Work", &one).unwrap(), None);
        assert!(announcement(&conn, 1, "Personal", &one).unwrap().is_some());
        // Without sender and subject.
        set_setting(&conn, "notify_details", "off").unwrap();
        assert_eq!(
            announcement(&conn, 1, "Personal", &one).unwrap(),
            Some(("New mail".into(), "In Personal".into()))
        );
        // All off.
        set_setting(&conn, "notifications", "off").unwrap();
        assert_eq!(announcement(&conn, 1, "Personal", &one).unwrap(), None);
    }

    #[test]
    fn chosen_files_are_forgotten_after_a_week_unless_a_draft_attaches_them() {
        let conn = crate::store::open_in_memory().unwrap();
        let account = insert_account(
            &conn,
            "ann@example.test",
            "Ann",
            "imap",
            &AccountSettings::default(),
        )
        .unwrap();
        for path in [
            "/home/ann/old.pdf",
            "/home/ann/in draft.pdf",
            "/home/ann/new.pdf",
        ] {
            remember_picked(&conn, path).unwrap();
        }
        conn.execute(
            "UPDATE picked_files SET picked_at = 0 WHERE path != '/home/ann/new.pdf'",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO drafts (account_id, content, updated_at) VALUES (?1, ?2, 0)",
            params![account, r#"{"attachments":["/home/ann/in draft.pdf"]}"#],
        )
        .unwrap();
        assert_eq!(
            forget_old_picks(&conn, chrono::Utc::now().timestamp()).unwrap(),
            1
        );
        assert!(!was_picked(&conn, "/home/ann/old.pdf").unwrap());
        assert!(was_picked(&conn, "/home/ann/in draft.pdf").unwrap());
        assert!(was_picked(&conn, "/home/ann/new.pdf").unwrap());
    }

    #[test]
    fn density_and_reading_pane_take_only_their_choices() {
        assert!(
            setting_allowed("list_density", "compact")
                && setting_allowed("list_density", "roomy")
                && setting_allowed("list_density", "cozy")
        );
        assert!(!setting_allowed("list_density", "tiny"));
        assert!(
            setting_allowed("reading_pane", "below")
                && setting_allowed("reading_pane", "full")
                && setting_allowed("reading_pane", "right")
        );
        assert!(!setting_allowed("reading_pane", "left"));
        assert!(setting_allowed("theme", "anything"));
    }
}
