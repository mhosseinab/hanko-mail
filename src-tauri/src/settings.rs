//! The settings the engine reads, one typed reader each. Every key is named here; nothing else
//! parses a setting's stored text. Each reader keeps its key as a literal in the call, so the
//! contract snapshot (`tests/contract/settings.txt`) still finds the key.
//!
//! A reader returns what the call site did before it: `Result`, so a site that ignored a
//! database error does `.unwrap_or(default)` and the same default stays in force.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::de::DeserializeOwned;

use crate::db;
use crate::error::Result;

pub const AI_CONSENT: &str = "ai_consent";
pub const AI_MEMORY: &str = "ai_memory";
pub const AI_MEMORY_PENDING: &str = "ai_memory_pending";
pub const AI_MEMORY_UNDO: &str = "ai_memory_undo";
pub const AI_MODEL: &str = "ai_model";
pub const AI_NEVER_SEND: &str = "ai_never_send";
pub const AI_SERVER: &str = "ai_server";
pub const AI_THINKING: &str = "ai_thinking";
/// The key of one account's sender-check server is `auth_server_{account_id}`.
pub const AUTH_SERVER_PREFIX: &str = "auth_server_";
pub const BLOCKED_SENDERS: &str = "blocked_senders";
pub const BODY_DAYS: &str = "body_days";
pub const CLOSE_TO_TRAY: &str = "close_to_tray";
pub const FOCUS_OVERRIDES: &str = "focus_overrides";
pub const FOCUSED_INBOX: &str = "focused_inbox";
pub const GOOGLE_CLIENT_ID: &str = "google_client_id";
pub const GOOGLE_CLIENT_SECRET: &str = "google_client_secret";
pub const LIST_DENSITY: &str = "list_density";
pub const MICROSOFT_CLIENT_ID: &str = "microsoft_client_id";
pub const NOTIFICATIONS: &str = "notifications";
pub const NOTIFY_DETAILS: &str = "notify_details";
pub const NOTIFY_MUTED: &str = "notify_muted";
pub const ONBOARDED: &str = "onboarded";
pub const READING_PANE: &str = "reading_pane";
pub const START_AT_LOGIN: &str = "start_at_login";
pub const STATS_INSTALL_WEEK: &str = "stats_install_week";
pub const STATS_LAST_DAY: &str = "stats_last_day";
pub const STATS_LAST_MONTH: &str = "stats_last_month";
pub const STATS_LAST_WEEK: &str = "stats_last_week";
pub const TRAY_HINT_SHOWN: &str = "tray_hint_shown";
pub const UPDATE_CHECK: &str = "update_check";
pub const USAGE_CHOICE_KEPT: &str = "usage_choice_kept";
pub const USAGE_STATS: &str = "usage_stats";

/// A client ID or secret the user typed: trimmed, and blank counts as not entered.
fn entered(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// A stored text, trimmed; absent is empty.
fn text(value: Option<String>) -> String {
    value.unwrap_or_default().trim().to_string()
}

/// A stored JSON value; absent or unreadable is the empty one.
fn json_or_default<T: DeserializeOwned + Default>(value: Option<String>) -> T {
    value
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Any setting by its key, for the keys only the interface reads. The engine's own keys have
/// a reader below.
pub fn stored(conn: &Connection, key: &str) -> Result<Option<String>> {
    db::get_setting(conn, key)
}

/// Save any setting by its key; the caller has checked the value with `db::setting_allowed`.
pub fn store(conn: &Connection, key: &str, value: &str) -> Result<()> {
    db::set_setting(conn, key, value)
}

pub fn ai_consent(conn: &Connection) -> Result<String> {
    Ok(text(db::get_setting(conn, "ai_consent")?))
}

/// On unless the user switched it off.
pub fn ai_memory_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "ai_memory")?.as_deref() != Some("off"))
}

pub fn ai_model(conn: &Connection) -> Result<String> {
    Ok(text(db::get_setting(conn, "ai_model")?))
}

pub fn ai_never_send<T: DeserializeOwned>(conn: &Connection) -> Result<Vec<T>> {
    Ok(json_or_default(db::get_setting(conn, "ai_never_send")?))
}

pub fn ai_server(conn: &Connection) -> Result<String> {
    Ok(text(db::get_setting(conn, "ai_server")?))
}

pub fn ai_thinking(conn: &Connection) -> Result<String> {
    Ok(text(db::get_setting(conn, "ai_thinking")?))
}

pub fn blocked_senders(conn: &Connection) -> Result<Vec<String>> {
    Ok(json_or_default(db::get_setting(conn, "blocked_senders")?))
}

pub fn set_blocked_senders(conn: &Connection, entries: &[String]) -> Result<()> {
    db::set_setting(conn, "blocked_senders", &serde_json::to_string(entries)?)
}

/// How many days of message text to keep; 0 (also when absent or unreadable) means everything.
pub fn body_days(conn: &Connection) -> Result<i64> {
    Ok(db::get_setting(conn, "body_days")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0))
}

/// On unless the user switched it off.
pub fn close_to_tray_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "close_to_tray")?.as_deref() != Some("off"))
}

pub fn focus_overrides(conn: &Connection) -> Result<HashMap<String, bool>> {
    Ok(json_or_default(db::get_setting(conn, "focus_overrides")?))
}

pub fn set_focus_overrides(conn: &Connection, overrides: &HashMap<String, bool>) -> Result<()> {
    db::set_setting(conn, "focus_overrides", &serde_json::to_string(overrides)?)
}

/// On unless the user switched it off.
pub fn focused_inbox_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "focused_inbox")?.as_deref() != Some("off"))
}

pub fn google_client_id(conn: &Connection) -> Result<Option<String>> {
    Ok(entered(db::get_setting(conn, "google_client_id")?))
}

pub fn google_client_secret(conn: &Connection) -> Result<Option<String>> {
    Ok(entered(db::get_setting(conn, "google_client_secret")?))
}

pub fn microsoft_client_id(conn: &Connection) -> Result<Option<String>> {
    Ok(entered(db::get_setting(conn, "microsoft_client_id")?))
}

/// On unless the user switched it off.
pub fn notifications_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "notifications")?.as_deref() != Some("off"))
}

/// Whether the welcome screen has been finished or skipped.
pub fn onboarded(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "onboarded")?.as_deref() == Some("yes"))
}

/// On unless the user switched it off.
pub fn start_at_login_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "start_at_login")?.as_deref() != Some("off"))
}

pub fn stats_install_week(conn: &Connection) -> Result<Option<String>> {
    db::get_setting(conn, "stats_install_week")
}

pub fn set_stats_install_week(conn: &Connection, value: &str) -> Result<()> {
    db::set_setting(conn, "stats_install_week", value)
}

pub fn stats_last_day(conn: &Connection) -> Result<Option<String>> {
    db::get_setting(conn, "stats_last_day")
}

pub fn set_stats_last_day(conn: &Connection, value: &str) -> Result<()> {
    db::set_setting(conn, "stats_last_day", value)
}

pub fn stats_last_month(conn: &Connection) -> Result<Option<String>> {
    db::get_setting(conn, "stats_last_month")
}

pub fn set_stats_last_month(conn: &Connection, value: &str) -> Result<()> {
    db::set_setting(conn, "stats_last_month", value)
}

pub fn stats_last_week(conn: &Connection) -> Result<Option<String>> {
    db::get_setting(conn, "stats_last_week")
}

pub fn set_stats_last_week(conn: &Connection, value: &str) -> Result<()> {
    db::set_setting(conn, "stats_last_week", value)
}

/// Whether the tray hint has been shown once.
pub fn tray_hint_shown(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "tray_hint_shown")?.is_some())
}

pub fn set_tray_hint_shown(conn: &Connection) -> Result<()> {
    db::set_setting(conn, "tray_hint_shown", "yes")
}

/// On unless the user switched it off.
pub fn update_check_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "update_check")?.as_deref() != Some("off"))
}

/// Whether the one-time carry-over of the earlier usage-count default has run.
pub fn usage_choice_kept(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "usage_choice_kept")?.is_some())
}

pub fn set_usage_choice_kept(conn: &Connection) -> Result<()> {
    db::set_setting(conn, "usage_choice_kept", "yes")
}

/// Whether the user has chosen at all, yes or no.
pub fn usage_stats_chosen(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "usage_stats")?.is_some())
}

/// Off unless the user said yes.
pub fn usage_stats_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "usage_stats")?.as_deref() == Some("on"))
}

pub fn set_usage_stats_on(conn: &Connection) -> Result<()> {
    db::set_setting(conn, "usage_stats", "on")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        crate::store::open_in_memory().unwrap()
    }

    fn put(conn: &Connection, key: &str, value: &str) {
        db::set_setting(conn, key, value).unwrap();
    }

    #[test]
    fn any_key_is_stored_and_read_back_as_written() {
        let conn = conn();
        assert_eq!(stored(&conn, "interface_only").unwrap(), None);
        store(&conn, "interface_only", "yes").unwrap();
        assert_eq!(
            stored(&conn, "interface_only").unwrap().as_deref(),
            Some("yes")
        );
        store(&conn, "interface_only", "no").unwrap();
        assert_eq!(
            stored(&conn, "interface_only").unwrap().as_deref(),
            Some("no")
        );
    }

    #[test]
    fn every_key_in_the_snapshot_has_a_constant() {
        let mut named = vec![
            AI_CONSENT,
            AI_MEMORY,
            AI_MEMORY_PENDING,
            AI_MEMORY_UNDO,
            AI_MODEL,
            AI_NEVER_SEND,
            AI_SERVER,
            AI_THINKING,
            BLOCKED_SENDERS,
            BODY_DAYS,
            CLOSE_TO_TRAY,
            FOCUS_OVERRIDES,
            FOCUSED_INBOX,
            GOOGLE_CLIENT_ID,
            GOOGLE_CLIENT_SECRET,
            LIST_DENSITY,
            MICROSOFT_CLIENT_ID,
            NOTIFICATIONS,
            NOTIFY_DETAILS,
            NOTIFY_MUTED,
            ONBOARDED,
            READING_PANE,
            START_AT_LOGIN,
            STATS_INSTALL_WEEK,
            STATS_LAST_DAY,
            STATS_LAST_MONTH,
            STATS_LAST_WEEK,
            TRAY_HINT_SHOWN,
            UPDATE_CHECK,
            USAGE_CHOICE_KEPT,
            USAGE_STATS,
        ];
        let snapshot = include_str!("../tests/contract/settings.txt");
        let mut keys: Vec<&str> = snapshot.lines().filter(|k| !k.contains('{')).collect();
        named.sort_unstable();
        keys.sort_unstable();
        assert_eq!(named, keys);
        assert_eq!(AUTH_SERVER_PREFIX, "auth_server_");
    }

    /// Every on-unless-off reader: absent is on, "off" is off, "on" and anything else is on.
    #[test]
    fn on_unless_off_readers() {
        type Reader = fn(&Connection) -> Result<bool>;
        let readers: [(&str, Reader); 6] = [
            (AI_MEMORY, ai_memory_on),
            (CLOSE_TO_TRAY, close_to_tray_on),
            (FOCUSED_INBOX, focused_inbox_on),
            (NOTIFICATIONS, notifications_on),
            (START_AT_LOGIN, start_at_login_on),
            (UPDATE_CHECK, update_check_on),
        ];
        for (key, reader) in readers {
            let conn = conn();
            assert!(reader(&conn).unwrap(), "{key} absent");
            put(&conn, key, "off");
            assert!(!reader(&conn).unwrap(), "{key} off");
            put(&conn, key, "on");
            assert!(reader(&conn).unwrap(), "{key} on");
            put(&conn, key, "Off");
            assert!(reader(&conn).unwrap(), "{key} unexpected");
        }
    }

    #[test]
    fn onboarded_only_after_yes() {
        let conn = conn();
        assert!(!onboarded(&conn).unwrap());
        put(&conn, ONBOARDED, "yes");
        assert!(onboarded(&conn).unwrap());
        put(&conn, ONBOARDED, "no");
        assert!(!onboarded(&conn).unwrap());
    }

    #[test]
    fn usage_stats_only_on_a_yes() {
        let conn = conn();
        assert!(!usage_stats_on(&conn).unwrap());
        assert!(!usage_stats_chosen(&conn).unwrap());
        put(&conn, USAGE_STATS, "off");
        assert!(!usage_stats_on(&conn).unwrap());
        assert!(usage_stats_chosen(&conn).unwrap());
        put(&conn, USAGE_STATS, "maybe");
        assert!(!usage_stats_on(&conn).unwrap());
        set_usage_stats_on(&conn).unwrap();
        assert!(usage_stats_on(&conn).unwrap());
    }

    #[test]
    fn flags_that_only_exist_once_set() {
        let conn = conn();
        assert!(!usage_choice_kept(&conn).unwrap());
        assert!(!tray_hint_shown(&conn).unwrap());
        set_usage_choice_kept(&conn).unwrap();
        set_tray_hint_shown(&conn).unwrap();
        assert!(usage_choice_kept(&conn).unwrap());
        assert!(tray_hint_shown(&conn).unwrap());
        // Any stored value counts, not only "yes".
        put(&conn, TRAY_HINT_SHOWN, "whatever");
        assert!(tray_hint_shown(&conn).unwrap());
    }

    #[test]
    fn stats_texts_round_trip_and_start_absent() {
        let conn = conn();
        assert_eq!(stats_last_day(&conn).unwrap(), None);
        assert_eq!(stats_last_week(&conn).unwrap(), None);
        assert_eq!(stats_last_month(&conn).unwrap(), None);
        assert_eq!(stats_install_week(&conn).unwrap(), None);
        set_stats_last_day(&conn, "d").unwrap();
        set_stats_last_week(&conn, "w").unwrap();
        set_stats_last_month(&conn, "m").unwrap();
        set_stats_install_week(&conn, "i").unwrap();
        assert_eq!(stats_last_day(&conn).unwrap().as_deref(), Some("d"));
        assert_eq!(stats_last_week(&conn).unwrap().as_deref(), Some("w"));
        assert_eq!(stats_last_month(&conn).unwrap().as_deref(), Some("m"));
        assert_eq!(stats_install_week(&conn).unwrap().as_deref(), Some("i"));
    }

    #[test]
    fn client_settings_are_trimmed_and_blank_is_absent() {
        let conn = conn();
        type Reader = fn(&Connection) -> Result<Option<String>>;
        let readers: [(&str, Reader); 3] = [
            (GOOGLE_CLIENT_ID, google_client_id),
            (GOOGLE_CLIENT_SECRET, google_client_secret),
            (MICROSOFT_CLIENT_ID, microsoft_client_id),
        ];
        for (key, reader) in readers {
            assert_eq!(reader(&conn).unwrap(), None, "{key} absent");
            put(&conn, key, "  \t ");
            assert_eq!(reader(&conn).unwrap(), None, "{key} blank");
            put(&conn, key, "  abc \n");
            assert_eq!(reader(&conn).unwrap().as_deref(), Some("abc"), "{key} set");
        }
    }

    #[test]
    fn ai_texts_are_trimmed_and_absent_is_empty() {
        let conn = conn();
        type Reader = fn(&Connection) -> Result<String>;
        let readers: [(&str, Reader); 3] = [
            (AI_CONSENT, ai_consent),
            (AI_MODEL, ai_model),
            (AI_SERVER, ai_server),
        ];
        for (key, reader) in readers {
            assert_eq!(reader(&conn).unwrap(), "", "{key} absent");
            put(&conn, key, " yes ");
            assert_eq!(reader(&conn).unwrap(), "yes", "{key} set");
        }
        assert_eq!(ai_thinking(&conn).unwrap(), "");
        put(&conn, AI_THINKING, "off");
        assert_eq!(ai_thinking(&conn).unwrap(), "off");
        put(&conn, AI_THINKING, "on");
        assert_eq!(ai_thinking(&conn).unwrap(), "on");
    }

    #[test]
    fn body_days_is_zero_unless_a_number() {
        let conn = conn();
        assert_eq!(body_days(&conn).unwrap(), 0);
        put(&conn, BODY_DAYS, "30");
        assert_eq!(body_days(&conn).unwrap(), 30);
        put(&conn, BODY_DAYS, "forever");
        assert_eq!(body_days(&conn).unwrap(), 0);
    }

    #[test]
    fn json_lists_default_to_empty() {
        let conn = conn();
        assert!(blocked_senders(&conn).unwrap().is_empty());
        assert!(focus_overrides(&conn).unwrap().is_empty());
        assert!(ai_never_send::<String>(&conn).unwrap().is_empty());

        set_blocked_senders(&conn, &["@a.example".to_string()]).unwrap();
        assert_eq!(blocked_senders(&conn).unwrap(), ["@a.example"]);
        let mut overrides = HashMap::new();
        overrides.insert("a@b.example".to_string(), true);
        set_focus_overrides(&conn, &overrides).unwrap();
        assert_eq!(focus_overrides(&conn).unwrap(), overrides);
        put(&conn, AI_NEVER_SEND, r#"["x"]"#);
        assert_eq!(ai_never_send::<String>(&conn).unwrap(), ["x"]);

        for key in [BLOCKED_SENDERS, FOCUS_OVERRIDES, AI_NEVER_SEND] {
            put(&conn, key, "not json");
        }
        assert!(blocked_senders(&conn).unwrap().is_empty());
        assert!(focus_overrides(&conn).unwrap().is_empty());
        assert!(ai_never_send::<String>(&conn).unwrap().is_empty());
    }
}
