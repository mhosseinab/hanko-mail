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

pub const AI_ASK: &str = "ai_ask";
pub const AI_AUTO_DRAFTS: &str = "ai_auto_drafts";
pub const AI_AUTO_DRAFTS_PER_HOUR: &str = "ai_auto_drafts_per_hour";
pub const AI_CONSENT: &str = "ai_consent";
pub const AI_FILES: &str = "ai_files";
pub const AI_LOOK_UP: &str = "ai_look_up";
pub const AI_MEMORY: &str = "ai_memory";
pub const AI_MEMORY_PENDING: &str = "ai_memory_pending";
pub const AI_MEMORY_UNDO: &str = "ai_memory_undo";
pub const AI_MODEL: &str = "ai_model";
pub const AI_NEVER_SEND: &str = "ai_never_send";
pub const AI_PREVIEW: &str = "ai_preview";
pub const AI_SERVER: &str = "ai_server";
pub const AI_THINKING: &str = "ai_thinking";
pub const AI_TRANSLATE_PLAIN: &str = "ai_translate_plain";
pub const AI_WRITE: &str = "ai_write";
/// The key of one account's sender-check server is `auth_server_{account_id}`.
pub const AUTH_SERVER_PREFIX: &str = "auth_server_";
pub const BLOCKED_SENDERS: &str = "blocked_senders";
pub const BODY_DAYS: &str = "body_days";
pub const CLOSE_TO_TRAY: &str = "close_to_tray";
pub const FILES_OLDER: &str = "files_older";
pub const FILES_OLDER_FROM: &str = "files_older_from";
pub const FILES_OLDER_TO: &str = "files_older_to";
pub const FOCUS_OVERRIDES: &str = "focus_overrides";
pub const FOCUSED_INBOX: &str = "focused_inbox";
pub const GOOGLE_CLIENT_ID: &str = "google_client_id";
pub const GOOGLE_CLIENT_SECRET: &str = "google_client_secret";
pub const KIND_VIEWS: &str = "kind_views";
pub const LIST_DENSITY: &str = "list_density";
pub const MICROSOFT_CLIENT_ID: &str = "microsoft_client_id";
pub const NOTIFICATIONS: &str = "notifications";
pub const NOTIFY_DETAILS: &str = "notify_details";
pub const NOTIFY_FOR: &str = "notify_for";
pub const NOTIFY_MUTED: &str = "notify_muted";
pub const ONBOARDED: &str = "onboarded";
pub const PRIORITY_SENDERS: &str = "priority_senders";
pub const READING_PANE: &str = "reading_pane";
pub const SCREEN_ALLOWED: &str = "screen_allowed";
pub const SCREEN_NEW_SENDERS: &str = "screen_new_senders";
pub const SEND_TO_PLACES: &str = "send_to_places";
pub const START_AT_LOGIN: &str = "start_at_login";
pub const TRAY_HINT_SHOWN: &str = "tray_hint_shown";
pub const UPDATE_CHECK: &str = "update_check";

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

/// Questions about the mail. On unless the user switched it off.
pub fn ai_ask_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "ai_ask")?.as_deref() != Some("off"))
}

/// Auto-Drafts: "priority" or "focused" mail gets a suggested reply; None while off.
pub fn ai_auto_drafts(conn: &Connection) -> Result<Option<String>> {
    Ok(db::get_setting(conn, "ai_auto_drafts")?.filter(|v| v == "priority" || v == "focused"))
}

/// How many suggested replies may be asked for in an hour; 20 unless a number was set.
pub fn ai_auto_drafts_per_hour(conn: &Connection) -> Result<i64> {
    Ok(db::get_setting(conn, "ai_auto_drafts_per_hour")?.and_then(|v| v.trim().parse().ok()).filter(|n: &i64| *n >= 0).unwrap_or(20))
}

/// Writing with AI (Help me write) is on unless switched off.
pub fn ai_write_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "ai_write")?.as_deref() != Some("off"))
}

pub fn ai_consent(conn: &Connection) -> Result<String> {
    Ok(text(db::get_setting(conn, "ai_consent")?))
}

/// Whether a request may hold text of attached files: only when the user switched it on.
pub fn ai_files_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "ai_files")?.as_deref() == Some("on"))
}

/// Whether a reply may look facts up in other mail: only when the user switched it on.
pub fn ai_look_up_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "ai_look_up")?.as_deref() == Some("on"))
}

/// On unless the user switched it off.
pub fn ai_memory_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "ai_memory")?.as_deref() != Some("off"))
}

/// Whether a translation is of the words alone: only when the user chose it. Otherwise it keeps the message's formatting.
pub fn ai_translate_plain_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "ai_translate_plain")?.as_deref() == Some("on"))
}

pub fn ai_model(conn: &Connection) -> Result<String> {
    Ok(text(db::get_setting(conn, "ai_model")?))
}

pub fn ai_never_send<T: DeserializeOwned>(conn: &Connection) -> Result<Vec<T>> {
    Ok(json_or_default(db::get_setting(conn, "ai_never_send")?))
}

/// The places "Send to" may post to.
pub fn send_to_places<T: DeserializeOwned>(conn: &Connection) -> Result<Vec<T>> {
    Ok(json_or_default(db::get_setting(conn, "send_to_places")?))
}

/// Whether the user looks at every request before it leaves: yes, unless they switched it off.
pub fn ai_review_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "ai_preview")?.as_deref() != Some("off"))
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

/// The dates of older mail that may be downloaded again for its files, as Unix seconds: the
/// first one and the first one after them. None unless the user switched it on, and also when a
/// date cannot be read: never download more than was asked for.
pub fn files_older(conn: &Connection) -> Result<Option<(i64, i64)>> {
    if db::get_setting(conn, "files_older")?.as_deref() != Some("on") {
        return Ok(None);
    }
    let from = match text(db::get_setting(conn, "files_older_from")?) {
        day if day.is_empty() => Some(i64::MIN),
        day => crate::ai::day_start(&day),
    };
    let until = match text(db::get_setting(conn, "files_older_to")?) {
        day if day.is_empty() => Some(i64::MAX),
        day => crate::ai::day_end(&day),
    };
    Ok(from.zip(until).filter(|(from, until)| from < until))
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

/// Newsletters and Notifications have their own views unless switched off.
pub fn kind_views_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "kind_views")?.as_deref() != Some("off"))
}

/// With the tabs enabled, a combined read (e.g. Today) includes both tabs.
/// The interface shows the tabs only when the preference is explicitly on.
pub(crate) fn separate_inbox_kinds(conn: &Connection) -> Result<bool> {
    Ok(kind_views_on(conn)? && db::get_setting(conn, FOCUSED_INBOX)?.as_deref() != Some("on"))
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

/// What new mail is announced: "all", "focused" or "priority"; `None` until the user chooses.
pub fn notify_for(conn: &Connection) -> Result<Option<String>> {
    Ok(db::get_setting(conn, NOTIFY_FOR)?.filter(|v| matches!(v.as_str(), "all" | "focused" | "priority")))
}

/// Gatekeeper: whether a first message from someone new waits in the Screener.
pub fn screen_new_senders_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, SCREEN_NEW_SENDERS)?.as_deref() == Some("on"))
}

/// Priority senders: addresses or "@domain" entries, lowercased.
pub fn priority_senders(conn: &Connection) -> Result<Vec<String>> {
    Ok(json_or_default(db::get_setting(conn, PRIORITY_SENDERS)?))
}

/// On unless the user switched it off.
pub fn notifications_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "notifications")?.as_deref() != Some("off"))
}

/// Whether notices may show what they are about (a mail's sender and subject, an event's
/// title): on unless the user switched it off.
pub fn notify_details_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "notify_details")?.as_deref() != Some("off"))
}

/// Whether the welcome screen has been finished or skipped.
pub fn onboarded(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "onboarded")?.as_deref() == Some("yes"))
}

/// On unless the user switched it off.
pub fn start_at_login_on(conn: &Connection) -> Result<bool> {
    Ok(db::get_setting(conn, "start_at_login")?.as_deref() != Some("off"))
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
            AI_ASK,
            AI_AUTO_DRAFTS,
            AI_AUTO_DRAFTS_PER_HOUR,
            AI_CONSENT,
            AI_FILES,
            AI_LOOK_UP,
            AI_MEMORY,
            AI_MEMORY_PENDING,
            AI_MEMORY_UNDO,
            AI_MODEL,
            AI_NEVER_SEND,
            AI_PREVIEW,
            AI_SERVER,
            AI_THINKING,
            AI_TRANSLATE_PLAIN,
            AI_WRITE,
            BLOCKED_SENDERS,
            BODY_DAYS,
            CLOSE_TO_TRAY,
            FILES_OLDER,
            FILES_OLDER_FROM,
            FILES_OLDER_TO,
            FOCUS_OVERRIDES,
            FOCUSED_INBOX,
            GOOGLE_CLIENT_ID,
            GOOGLE_CLIENT_SECRET,
            KIND_VIEWS,
            LIST_DENSITY,
            MICROSOFT_CLIENT_ID,
            NOTIFICATIONS,
            NOTIFY_DETAILS,
            NOTIFY_MUTED,
            ONBOARDED,
            READING_PANE,
            SCREEN_ALLOWED,
            SCREEN_NEW_SENDERS,
            SEND_TO_PLACES,
            START_AT_LOGIN,
            TRAY_HINT_SHOWN,
            UPDATE_CHECK,
        ];
        let snapshot = include_str!("../tests/contract/settings.txt");
        let mut keys: Vec<&str> = snapshot.lines().filter(|k| !k.contains('{')).collect();
        named.sort_unstable();
        keys.sort_unstable();
        assert_eq!(named, keys);
        assert_eq!(AUTH_SERVER_PREFIX, "auth_server_");
    }

    #[test]
    fn auto_drafts_are_off_unless_chosen_and_capped_at_twenty_an_hour() {
        let conn = conn();
        assert_eq!((ai_auto_drafts(&conn).unwrap(), ai_auto_drafts_per_hour(&conn).unwrap()), (None, 20));
        put(&conn, "ai_auto_drafts", "off");
        put(&conn, "ai_auto_drafts_per_hour", "lots");
        assert_eq!((ai_auto_drafts(&conn).unwrap(), ai_auto_drafts_per_hour(&conn).unwrap()), (None, 20));
        put(&conn, "ai_auto_drafts", "priority");
        put(&conn, "ai_auto_drafts_per_hour", " 3 ");
        assert_eq!((ai_auto_drafts(&conn).unwrap().as_deref(), ai_auto_drafts_per_hour(&conn).unwrap()), (Some("priority"), 3));
        assert!(ai_write_on(&conn).unwrap());
        put(&conn, "ai_write", "off");
        assert!(!ai_write_on(&conn).unwrap());
    }

    #[test]
    fn files_are_kept_from_the_ai_unless_the_user_switched_it_on() {
        let conn = crate::store::open_in_memory().unwrap();
        assert!(!ai_files_on(&conn).unwrap(), "absent is off");
        for (value, on) in [("off", false), ("", false), ("yes", false), ("on", true)] {
            store(&conn, AI_FILES, value).unwrap();
            assert_eq!(ai_files_on(&conn).unwrap(), on, "{value:?}");
        }
    }

    #[test]
    fn a_reply_looks_nothing_up_unless_the_user_switched_it_on() {
        let conn = crate::store::open_in_memory().unwrap();
        assert!(!ai_look_up_on(&conn).unwrap(), "absent is off");
        for (value, on) in [("off", false), ("", false), ("yes", false), ("on", true)] {
            store(&conn, AI_LOOK_UP, value).unwrap();
            assert_eq!(ai_look_up_on(&conn).unwrap(), on, "{value:?}");
        }
        assert!(!db::setting_allowed(AI_LOOK_UP, "yes"));
    }

    #[test]
    fn a_translation_keeps_the_formatting_unless_the_user_chose_plain_text() {
        let conn = crate::store::open_in_memory().unwrap();
        assert!(!ai_translate_plain_on(&conn).unwrap(), "absent keeps the formatting");
        for (value, plain) in [("off", false), ("", false), ("yes", false), ("on", true)] {
            store(&conn, AI_TRANSLATE_PLAIN, value).unwrap();
            assert_eq!(ai_translate_plain_on(&conn).unwrap(), plain, "{value:?}");
        }
        assert!(!db::setting_allowed(AI_TRANSLATE_PLAIN, "yes"));
    }

    #[test]
    fn older_mail_is_downloaded_again_only_for_the_days_asked_for() {
        use chrono::TimeZone;
        let day = |d| chrono::Local.with_ymd_and_hms(2026, 3, d, 0, 0, 0).unwrap().timestamp();
        let all = Some((i64::MIN, i64::MAX));
        for (on, from, to, expected) in [
            ("", "", "", None),
            ("off", "", "", None),
            ("yes", "", "", None),
            ("on", "", "", all),
            ("on", "2026-03-02", "", Some((day(2), i64::MAX))),
            ("on", "", "2026-03-04", Some((i64::MIN, day(5)))),
            ("on", "2026-03-02", "2026-03-04", Some((day(2), day(5)))),
            ("on", "2026-03-02", "2026-03-02", Some((day(2), day(3)))),
            ("on", "2026-03-04", "2026-03-02", None),
            ("on", "2.3.2026", "", None),
            ("on", "", "soon", None),
            ("on", "2026-02-30", "", None),
        ] {
            let conn = crate::store::open_in_memory().unwrap();
            assert_eq!(files_older(&conn).unwrap(), None, "absent is off");
            store(&conn, FILES_OLDER, on).unwrap();
            store(&conn, FILES_OLDER_FROM, from).unwrap();
            store(&conn, FILES_OLDER_TO, to).unwrap();
            assert_eq!(files_older(&conn).unwrap(), expected, "{on:?} {from:?} {to:?}");
        }
    }

    #[test]
    fn attached_files_are_read_only_when_that_was_switched_on() {
        let conn = crate::store::open_in_memory().unwrap();
        assert!(ai_ask_on(&conn).unwrap() && !ai_files_on(&conn).unwrap());
        db::set_setting(&conn, AI_ASK, "off").unwrap();
        db::set_setting(&conn, AI_FILES, "on").unwrap();
        assert!(!ai_ask_on(&conn).unwrap() && ai_files_on(&conn).unwrap());
    }

    #[test]
    fn gatekeeper_screens_new_senders_only_once_switched_on() {
        let conn = conn();
        assert!(!screen_new_senders_on(&conn).unwrap(), "absent is off");
        for (value, on) in [("off", false), ("", false), ("on", true)] {
            put(&conn, SCREEN_NEW_SENDERS, value);
            assert_eq!(screen_new_senders_on(&conn).unwrap(), on, "{value:?}");
        }
    }

    #[test]
    fn notify_for_is_one_of_three_choices_or_none() {
        let conn = conn();
        assert_eq!(notify_for(&conn).unwrap(), None);
        put(&conn, NOTIFY_FOR, "priority");
        assert_eq!(notify_for(&conn).unwrap().as_deref(), Some("priority"));
        put(&conn, NOTIFY_FOR, "loud");
        assert_eq!(notify_for(&conn).unwrap(), None);
        put(&conn, PRIORITY_SENDERS, "[\"@studio.example\"]");
        assert_eq!(priority_senders(&conn).unwrap(), vec!["@studio.example".to_string()]);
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

    /// Newsletters and Notifications have views of their own until switched off (frame 7).
    #[test]
    fn kind_views_are_on_unless_switched_off() {
        let conn = conn();
        assert!(kind_views_on(&conn).unwrap());
        put(&conn, KIND_VIEWS, "on");
        assert!(kind_views_on(&conn).unwrap());
        put(&conn, KIND_VIEWS, "off");
        assert!(!kind_views_on(&conn).unwrap());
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
    fn flags_that_only_exist_once_set() {
        let conn = conn();
        assert!(!tray_hint_shown(&conn).unwrap());
        set_tray_hint_shown(&conn).unwrap();
        assert!(tray_hint_shown(&conn).unwrap());
        // Any stored value counts, not only "yes".
        put(&conn, TRAY_HINT_SHOWN, "whatever");
        assert!(tray_hint_shown(&conn).unwrap());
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
