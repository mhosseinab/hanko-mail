//! All SQL lives here. Functions take a plain connection and never block on the network.

use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;

mod accounts;
mod ai;
pub(crate) mod checkpoints;
pub(crate) mod cells;
mod ask;
mod calendar;
mod calendar_accounts;
mod categories;
mod contacts;
mod drafts;
mod file_search;
mod files;
mod folders;
mod mailbox;
mod messages;
mod ops;
mod outbox;
mod pop3;
mod rows;
mod search;
mod settings;
mod deadlines;
mod follow_ups;
mod kinds;
mod screening;
mod exports;
mod signatures;
mod templates;
mod turns;
mod window;
mod suggestions;

pub use suggestions::{
    ai_suggestion, auto_replies_since, discard_ai_suggestion, next_ai_suggestion,
    queue_ai_suggestions, save_ai_suggestion, suggestion_facts, wait_for_text, SuggestionFacts,
};
pub use accounts::{
    account_exists, account_identity, account_settings, set_delete_from_server, auth_server, default_account_name,
    delete_account, delete_account_messages, fill_sender_name, insert_account, learn_auth_server,
    list_accounts, rename_account, reorder_accounts, set_sender_name, update_account,
};
pub use ai::{
    ai_request_answered, ai_request_counts, ai_request_text, ai_requests, ai_summary, contact_notes,
    contacts_with_notes, known_names, log_ai_request, recent_subjects_from, save_ai_summary,
    set_contact_notes, unlist_ai_request,
};
pub use ask::{ask_newest, ask_source, ask_summary, AskFilter, AskSource};
pub use calendar::{
    account_calendars, calendar_of, calendars, event, events_between, prune_before, replace_window, respond,
    set_change_marker, set_shown, upsert_calendars, CalendarRow, EventRow,
};
pub(crate) use calendar::{event_target, EventTarget};
pub use calendar_accounts::{
    calendar_account, calendar_accounts, disable_calendar, enable_calendar, reminder_rows, set_calendar_reminders,
    set_calendar_sync, ReminderRow,
};
pub use categories::{
    carrying_category, categories_of, message_header, reconcile_categories, server_categories,
    GMAIL_LABELS, GRAPH_CATEGORIES,
};
pub use contacts::{remember_contact, suggest_contacts};
pub use file_search::{file_page, FilePage};
#[cfg(test)]
pub(crate) use drafts::draft_owner;
pub(crate) use drafts::{init_discard_buffer,forget_discard,upload_current,upload_owner,draft_file,STORED_FILE};
pub use drafts::{delete_draft, draft, list_drafts, queue_draft_upload, save_draft};
pub(crate) use files::{message_account, save_file_text_if_current};
pub use files::{
    classify_files, count_try, file_budget, files_progress, files_to_fetch, forget_try, give_up_files, kept_files_to_read,
    pending_pdf, save_file_text, scanned_files, spend, stop_for_day, stopped_on, waiting_files, AttachedFile, FileRange, Remote, LIMIT_REACHED,
    LONGEST_MESSAGE, SERVER_REFUSED,
};
pub(crate) use folders::quarantine_missing;
pub use folders::{
    account_folders, create_label, delete_folder_messages, folder_by_name, folder_by_role,
    folder_imported, folder_path, folder_uid_validity, hide_folder, keep_only_folders, save_folders, list_folders, list_labels,
    mark_folder_read, rename_label, set_favorite, set_folder_imported, set_folder_uid_validity, set_label_colour,
    upsert_folder,
};
pub(crate) use mailbox::{init_body_retries, defer_bodies};
pub use mailbox::{
    bind_moved, body_counts, delete_uids, store_server_flags, ServerFlags, drop_stale_placeholders, has_body, insert_message,
    local_uids, location, missing_bodies, save_body, write_body, unsubscribe_info, uids_with_message_ids, without_body, NewMessage,
};
pub(crate) use messages::filtered_pins;
pub use messages::{
    delete_message, forget_in_all_mail, list_filtered, list_ids, list_messages, list_ordered, list_pinned, list_sorted,
    message_detail, move_local, placement, same_sender_in_folder, set_categories, set_local_flags,
    set_sender_focus, set_snooze, thread_messages, update_flags, wake_snoozed, Sort, SortBy, ALL_ARCHIVE,
    ALL_DRAFTS, ALL_FLAGGED, ALL_DUE, ALL_FOLLOW_UP, ALL_SCREENER, ALL_INBOXES, ALL_NEWSLETTERS, ALL_NOTICES, ALL_PRIORITY, ALL_SENT, ALL_SNOOZED, ALL_TRASH,
};
pub(crate) use ops::{mark_copied, restore_move};
pub use ops::{
    GRAPH_NOT_JUNK,
    delete_rule, due_ops, enqueue_op, fail_op, get_op, list_rules, pending_move_uids, remove_op,
    save_rule, Op,
};
#[cfg(test)]
pub(crate) use outbox::queue;
#[cfg(test)]
pub(crate) use outbox::queue_editable;
pub(crate) use outbox::{queue_for_owner, outbox_with_filing, retry_filing, claim_outgoing, awaiting_filing, restore_outgoing};
pub use outbox::{
    due_outgoing, fail_outgoing, list_outbox, queue_outgoing, remove_outgoing, send_outgoing_now, take_back_outgoing,
    Queued,
};
pub(crate) use pop3::{active_uids, keep_unverified, uncertain_deletions, set_quitting, store_sent_copy_if_current};
pub use pop3::{
    add_pop3_folders, first_round_done, known_pop3_uids, leave_on_server, mark_first_round_done, mark_off_server, pop3_original, server_deletions, store_pop3_download,
    store_sent_copy,
};
pub use search::{search, search_page};
pub use settings::{
    announcement, forget_old_picks, get_setting, remember_picked, set_setting, setting_allowed,
    was_picked,
};
pub use signatures::{
    delete_signature, list_signatures, save_signature, set_signature_defaults, signature_defaults,
};

pub use deadlines::{announce_deadlines, list_deadlines, notice_time, set_deadline, Deadline};
pub use exports::{message_for_export, Exported};
pub use screening::{allow_senders, screen_allowed, screened_senders, set_screened, start_screening, stop_screening};
pub use kinds::{message_kinds, sender_ids, MessageKind};
pub use follow_ups::{fire_due_follow_ups, fired_follow_ups, follow_up_of, message_key, set_follow_up, FollowUp};
pub use templates::{delete_template, list_templates, save_template, Template};
pub use turns::Turns;
pub use window::{Rows, Table, Window, FUNCTIONS};
#[cfg(test)]
pub(crate) use turns::turns_of_another;

/// The one database connection. Lock it briefly; never hold it across an `.await`.
pub type Db = Arc<Mutex<Connection>>;

pub fn lock(db: &Db) -> MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use rusqlite::params;

    /// Two accounts with one folder of each role; one message per folder and account,
    /// dated so that account 2's is the newer. Returns the connection.
    fn two_accounts() -> Connection {
        let conn = crate::store::open_in_memory().unwrap();
        let roles = ["inbox", "sent", "drafts", "archive", "trash", "junk"];
        for account in [1_i64, 2] {
            conn.execute("INSERT INTO accounts (id, address, display_name, kind) VALUES (?1, ?2, 'A', 'imap')", params![account, format!("a{account}@example.com")]).unwrap();
            for (i, role) in roles.iter().enumerate() {
                let folder = account * 10 + i as i64;
                conn.execute("INSERT INTO folders (id, account_id, path, name, role) VALUES (?1, ?2, ?3, ?3, ?4)", params![folder, account, role.to_uppercase(), role]).unwrap();
                let id = folder;
                let date = 1000 + account * 100 + i as i64;
                conn.execute("INSERT INTO messages (id, account_id, subject, date, flagged) VALUES (?1, ?2, ?3, ?4, ?5)", params![id, account, format!("{role} {account}"), date, *role == "inbox" || *role == "trash"]).unwrap();
                conn.execute(
                    "INSERT INTO message_folders (message_id, folder_id, date) VALUES (?1, ?2, ?3)",
                    params![id, folder, date],
                )
                .unwrap();
            }
        }
        conn
    }

    fn subjects(list: &[MessageSummary]) -> Vec<String> {
        list.iter().map(|m| m.subject.clone()).collect()
    }

    #[test]
    fn each_unified_view_lists_both_accounts_and_only_its_role() {
        let conn = two_accounts();
        for (view, role) in [
            (ALL_INBOXES, "inbox"),
            (ALL_SENT, "sent"),
            (ALL_DRAFTS, "drafts"),
            (ALL_ARCHIVE, "archive"),
            (ALL_TRASH, "trash"),
        ] {
            let list = list_filtered(&conn, view, None, None, 50, 0, 0).unwrap();
            assert_eq!(
                subjects(&list),
                vec![format!("{role} 2"), format!("{role} 1")],
                "view {view}"
            );
        }
    }

    #[test]
    fn flagged_view_lists_flagged_mail_of_both_accounts_but_not_trash() {
        let conn = two_accounts();
        // Gmail-style: the flagged inbox message is also in Archive; it is listed once.
        conn.execute(
            "INSERT INTO message_folders (message_id, folder_id, date) VALUES (10, 13, 1110)",
            [],
        )
        .unwrap();
        let list = list_filtered(&conn, ALL_FLAGGED, None, None, 50, 0, 0).unwrap();
        assert_eq!(subjects(&list), vec!["inbox 2", "inbox 1"]);
    }

    #[test]
    fn snoozed_view_lists_what_the_other_views_hide() {
        let conn = two_accounts();
        conn.execute(
            "UPDATE messages SET snoozed_until = 5000 WHERE id IN (13, 23)",
            [],
        )
        .unwrap();
        let snoozed = list_filtered(&conn, ALL_SNOOZED, None, None, 50, 0, 2000).unwrap();
        assert_eq!(subjects(&snoozed), vec!["archive 2", "archive 1"]);
        assert!(list_filtered(&conn, ALL_ARCHIVE, None, None, 50, 0, 2000)
            .unwrap()
            .is_empty());
        assert!(list_filtered(&conn, ALL_SNOOZED, None, None, 50, 0, 6000)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn focused_inbox_hides_a_pinned_notice_only_while_snoozed() {
        let conn = two_accounts();
        set_setting(&conn, "kind_views", "on").unwrap();
        set_setting(&conn, "focused_inbox", "on").unwrap();
        conn.execute(
            "UPDATE messages SET kind = 'notice', focused = 1, pinned = 1 WHERE id IN (10, 20)",
            [],
        ).unwrap();
        let pinned = || subjects(&list_pinned(&conn, ALL_INBOXES, Some(true)).unwrap());
        assert_eq!(pinned(), ["inbox 2", "inbox 1"]);

        let now = crate::now();
        set_snooze(&conn, 20, Some(now + 3600)).unwrap();
        assert_eq!(list_ids(&conn, ALL_INBOXES, Some(true), None, now).unwrap(), [10]);
        assert_eq!(pinned(), ["inbox 1"]);

        set_snooze(&conn, 20, Some(now)).unwrap();
        assert_eq!(pinned(), ["inbox 2", "inbox 1"]);
    }

    #[test]
    fn set_aside_mail_waits_in_snoozed_and_never_wakes_on_its_own() {
        // The interface's SET_ASIDE: 9999-12-31 23:59:59 UTC.
        const SET_ASIDE: i64 = 253_402_300_799;
        let conn = two_accounts();
        set_snooze(&conn, 13, Some(SET_ASIDE)).unwrap();
        let far = 4_102_444_800; // 2100
        assert!(wake_snoozed(&conn, far).unwrap().is_empty());
        let snoozed = list_filtered(&conn, ALL_SNOOZED, None, None, 50, 0, far).unwrap();
        assert_eq!(subjects(&snoozed), vec!["archive 1"]);
    }

    #[test]
    fn oldest_first_is_newest_first_reversed() {
        let conn = two_accounts();
        for view in [ALL_INBOXES, ALL_SENT, 10] {
            let newest = list_sorted(&conn, view, None, None, Sort::Newest, 50, 0, 0).unwrap();
            let mut oldest = list_sorted(&conn, view, None, None, Sort::Oldest, 50, 0, 0).unwrap();
            oldest.reverse();
            assert_eq!(subjects(&newest), subjects(&oldest));
        }
        let all = list_sorted(&conn, 10, None, None, Sort::Oldest, 50, 0, 0).unwrap();
        assert_eq!(subjects(&all), vec!["inbox 1"]);
    }

    #[test]
    fn has_files_and_to_me_narrow_a_list_and_its_ids() {
        let conn = two_accounts();
        conn.execute("UPDATE messages SET has_attachment = (id = 10)", []).unwrap();
        // "to me" is the account's own address, not one that merely ends with it.
        conn.execute("UPDATE messages SET to_addresses = 'B <ba1@example.com>, x@y.example' WHERE id = 10", []).unwrap();
        conn.execute("UPDATE messages SET to_addresses = 'x@y.example, A <A2@example.com>' WHERE id = 20", []).unwrap();
        let files = list_filtered(&conn, ALL_INBOXES, None, Some("files"), 50, 0, 0).unwrap();
        assert_eq!(subjects(&files), vec!["inbox 1"]);
        let to_me = list_filtered(&conn, ALL_INBOXES, None, Some("to_me"), 50, 0, 0).unwrap();
        assert_eq!(subjects(&to_me), vec!["inbox 2"]);
        assert_eq!(list_ids(&conn, ALL_INBOXES, None, Some("files"), 0).unwrap(), vec![10]);
        assert_eq!(list_ids(&conn, ALL_INBOXES, None, Some("to_me"), 0).unwrap(), vec![20]);
    }

    #[test]
    fn priority_narrows_to_priority_senders_by_address_or_domain() {
        let conn = two_accounts();
        conn.execute("UPDATE messages SET from_address = 'Lena@Work.example' WHERE id = 10", []).unwrap();
        conn.execute("UPDATE messages SET from_address = 'kai@eu.studio.example' WHERE id = 20", []).unwrap();
        let none = list_filtered(&conn, ALL_INBOXES, None, Some("priority"), 50, 0, 0).unwrap();
        assert!(none.is_empty());
        set_setting(&conn, "priority_senders", r#"["lena@work.example"]"#).unwrap();
        let one = list_filtered(&conn, ALL_PRIORITY, None, None, 50, 0, 0).unwrap();
        assert_eq!(subjects(&one), vec!["inbox 1"]);
        set_setting(&conn, "priority_senders", r#"["lena@work.example", "@studio.example"]"#).unwrap();
        let both = list_filtered(&conn, ALL_INBOXES, None, Some("priority"), 50, 0, 0).unwrap();
        assert_eq!(subjects(&both), vec!["inbox 2", "inbox 1"]);
        assert_eq!(list_ids(&conn, ALL_PRIORITY, None, None, 0).unwrap(), vec![20, 10]);
    }

    #[test]
    fn today_includes_future_reminders_before_they_fire() {
        let conn = two_accounts();
        conn.execute("UPDATE messages SET message_id = 'out-11' WHERE id = 11", []).unwrap();
        set_follow_up(&conn, 1, "out-11", "sent 1", Some(5000)).unwrap();
        assert_eq!(list_ids(&conn, messages::ALL_TRACKED, None, None, 100).unwrap(), vec![11]);
    }

    #[test]
    fn follow_up_lists_sent_mail_whose_reminder_fired_without_a_reply() {
        let conn = two_accounts();
        conn.execute("UPDATE messages SET message_id = 'out-' || id WHERE id IN (11, 21)", []).unwrap();
        set_follow_up(&conn, 1, "out-11", "sent 1", Some(50)).unwrap();
        set_follow_up(&conn, 2, "out-21", "sent 2", Some(5000)).unwrap();
        assert!(list_filtered(&conn, ALL_FOLLOW_UP, None, None, 50, 0, 0).unwrap().is_empty());
        fire_due_follow_ups(&conn, 100).unwrap();
        let waiting = list_filtered(&conn, ALL_FOLLOW_UP, None, None, 50, 0, 100).unwrap();
        assert_eq!(subjects(&waiting), vec!["sent 1"]);
        assert_eq!(list_ids(&conn, ALL_FOLLOW_UP, None, None, 100).unwrap(), vec![11]);
    }

    #[test]
    fn today_checks_replies_without_scanning_the_mailbox_for_each_candidate() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let conn = two_accounts();
        conn.execute_batch("WITH RECURSIVE seq(id) AS (VALUES(100) UNION ALL SELECT id+1 FROM seq WHERE id < 4099)
            INSERT INTO messages (id, account_id, date, message_id, from_address, to_addresses, focused, refs)
            SELECT id, 1, 1000000, 'msg-' || id, 'sender@example.org', 'a1@example.com', 1,
                CASE WHEN id >= 300 THEN 'older previous-' || id END FROM seq;
            INSERT INTO message_folders (message_id, folder_id, date) SELECT id, 10, date FROM messages WHERE id BETWEEN 100 AND 299;
            UPDATE messages SET refs = 'older MSG-102 last', in_reply_to = 'msg-101' WHERE id = 300;
            UPDATE messages SET refs = 'msg-103' WHERE id = 20;
            UPDATE messages SET refs = 'msg-104' WHERE id = 104;").unwrap();
        // A progress callback every 1,000 virtual machine steps gives a stable work budget
        // independent of hardware and concurrent tests. A scan per candidate took 15.9M.
        let ticks = std::sync::Arc::new(AtomicUsize::new(0));
        let counter = ticks.clone();
        conn.progress_handler(1000, Some(move || { counter.fetch_add(1, Ordering::Relaxed); false }));
        let ids = list_ids(&conn, ALL_INBOXES, Some(true), Some("your_move"), 1000000).unwrap();
        let steps = ticks.load(Ordering::Relaxed);
        assert_eq!(ids.len(), 198);
        assert!(!ids.contains(&101) && !ids.contains(&102));
        assert!(ids.contains(&103) && ids.contains(&104));
        assert!(steps < 1500, "repeated mailbox scans: {steps} thousand steps");
    }

    #[test]
    fn your_move_matches_whole_literal_message_ids_in_the_same_account() {
        let conn = two_accounts();
        conn.execute_batch("UPDATE messages SET from_address = 'a@work.example', to_addresses = 'a1@example.com',
            message_id = 'a_b%z@x' WHERE id = 10;
            UPDATE messages SET from_address = 'b@work.example', to_addresses = 'a2@example.com',
            message_id = 'a_b%z@x' WHERE id = 20;
            UPDATE messages SET refs = 'other aBbbz@x a_b%z@xy' WHERE id = 11;
            UPDATE messages SET in_reply_to = 'other a_B%z@x' WHERE id = 21;").unwrap();
        let ids = list_ids(&conn, ALL_INBOXES, Some(true), Some("your_move"), 2000).unwrap();
        assert_eq!(ids, vec![10]);
        let page = list_filtered(&conn, ALL_INBOXES, Some(true), Some("your_move"), 4, 0, 2000).unwrap();
        assert_eq!(subjects(&page), vec!["inbox 1"]);
        let sender = sender_ids(&conn, ALL_INBOXES, Some(true), Some("your_move"), "a@work.example", 2000).unwrap();
        assert_eq!(sender, ids);
    }

    #[test]
    fn your_move_is_recent_mail_from_people_to_you_that_you_have_not_answered() {
        let conn = two_accounts();
        let now = 1_000_000;
        // id, from, to, cc, unsubscribe, focused, days old, in reply to
        let inbox: [(i64, &str, &str, &str, &str, bool, i64, &str); 12] = [
            (30, "lena@work.example", "A <a1@example.com>", "", "", true, 1, ""),
            (31, "no-reply@shop.example", "a1@example.com", "", "", true, 1, ""),
            (32, "news@paper.example", "a1@example.com", "", "<mailto:leave@paper.example>", true, 1, ""),
            (33, "kai@work.example", "a1@example.com", "", "", true, 8, ""),
            (34, "bo@work.example", "a1@example.com", "", "", true, 2, ""),
            (35, "mia@work.example", "team@work.example", "A1@Example.com", "", true, 3, ""),
            (36, "al@work.example", "team@work.example", "", "", true, 1, ""),
            (37, "a1@example.com", "a1@example.com", "", "", true, 1, ""),
            (38, "sam@work.example", "a1@example.com", "", "", true, 4, ""),
            (39, "sam@work.example", "a1@example.com", "", "", true, 3, "in-38@x"),
            (40, "zoe@home.example", "a1@example.com", "", "", false, 1, ""),
            (41, "eve@work.example", "xa1@example.com", "", "", true, 1, ""),
        ];
        for (id, from, to, cc, unsubscribe, focused, days, reply) in inbox {
            let date = now - days * 86_400;
            conn.execute(
                "INSERT INTO messages (id, account_id, subject, from_address, to_addresses, cc_addresses, unsubscribe, focused, date, message_id, in_reply_to)
                 VALUES (?1, 1, 'in ' || ?1, ?2, ?3, ?4, ?5, ?6, ?7, 'in-' || ?1 || '@x', nullif(?8, ''))",
                params![id, from, to, cc, unsubscribe, focused, date, reply],
            ).unwrap();
            conn.execute("INSERT INTO message_folders (message_id, folder_id, date) VALUES (?1, 10, ?2)", params![id, date]).unwrap();
        }
        // Your answer to Bo, in Sent, names his message among its references.
        conn.execute("UPDATE messages SET from_address = 'A1@example.com', message_id = 'out-11@x', refs = 'in-0@x in-34@x' WHERE id = 11", []).unwrap();
        let yours = list_filtered(&conn, ALL_INBOXES, Some(true), Some("your_move"), 50, 0, now).unwrap();
        assert_eq!(subjects(&yours), vec!["in 30", "in 39", "in 35"]);
        assert_eq!(list_ids(&conn, ALL_INBOXES, Some(true), Some("your_move"), now).unwrap(), vec![30, 39, 35]);
    }

    #[test]
    fn due_lists_mail_with_a_deadline_once_and_not_from_trash() {
        let conn = two_accounts();
        set_deadline(&conn, &[10, 14], Some(500)).unwrap(); // 14: account 1's trash
        conn.execute("INSERT INTO message_folders (message_id, folder_id, date) VALUES (10, 13, 1110)", []).unwrap();
        let due = list_filtered(&conn, ALL_DUE, None, None, 50, 0, 0).unwrap();
        assert_eq!(subjects(&due), vec!["inbox 1"]);
    }

    #[test]
    fn screened_mail_waits_in_the_screener_not_in_the_inbox() {
        let conn = two_accounts();
        set_screened(&conn, &[10, 15]).unwrap(); // account 1's inbox and junk
        assert_eq!(subjects(&list_filtered(&conn, ALL_INBOXES, None, None, 50, 0, 0).unwrap()), vec!["inbox 2"]);
        assert_eq!(subjects(&list_filtered(&conn, ALL_SCREENER, None, None, 50, 0, 0).unwrap()), vec!["inbox 1"]);
        assert_eq!(subjects(&list_filtered(&conn, 15, None, None, 50, 0, 0).unwrap()), vec!["junk 1"]);
    }

    #[test]
    fn a_priority_sender_s_mail_is_focused_while_they_are_on_the_list() {
        let conn = two_accounts();
        conn.execute("UPDATE messages SET focused = (id <> 10), from_address = CASE id WHEN 10 THEN 'Lena@Work.example' ELSE 'x@y.example' END", []).unwrap();
        conn.execute("UPDATE messages SET pinned = 1 WHERE id = 10", []).unwrap();
        let tab = |focused| subjects(&list_filtered(&conn, ALL_INBOXES, Some(focused), None, 50, 0, 0).unwrap());
        let pinned = |focused| subjects(&list_pinned(&conn, 10, Some(focused)).unwrap());
        let ids = |focused| list_ids(&conn, ALL_INBOXES, Some(focused), None, 0).unwrap();
        assert_eq!((tab(true), tab(false)), (vec!["inbox 2".to_string()], vec!["inbox 1".to_string()]));
        set_setting(&conn, "priority_senders", r#"["@work.example"]"#).unwrap();
        assert_eq!((tab(true), tab(false)), (vec!["inbox 2".to_string(), "inbox 1".to_string()], vec![]));
        assert_eq!((pinned(true), pinned(false)), (vec!["inbox 1".to_string()], vec![]));
        assert_eq!((ids(true), ids(false)), (vec![20, 10], vec![]));
        set_setting(&conn, "priority_senders", "[]").unwrap();
        assert_eq!((tab(true), tab(false)), (vec!["inbox 2".to_string()], vec!["inbox 1".to_string()]));
    }

    #[test]
    fn a_list_sorts_by_from_subject_size_or_flag_then_newest() {
        let conn = two_accounts();
        conn.execute("UPDATE messages SET subject = 'beta', from_name = 'Carol', size = 300 WHERE id = 10", []).unwrap();
        conn.execute("UPDATE messages SET subject = 'Alpha', from_name = 'bob', size = 100, flagged = 0 WHERE id = 20", []).unwrap();
        conn.execute("INSERT INTO messages (id, account_id, subject, from_address, size, date) VALUES (99, 1, 'gamma', 'al@x.example', 200, 900)", []).unwrap();
        conn.execute("INSERT INTO message_folders (message_id, folder_id, date) VALUES (99, 10, 900)", []).unwrap();
        let by = |view, sort, by, limit, offset| subjects(&list_ordered(&conn, view, None, None, sort, by, limit, offset, 0).unwrap());
        assert_eq!(by(ALL_INBOXES, Sort::Oldest, SortBy::Subject, 50, 0), vec!["Alpha", "beta", "gamma"]);
        assert_eq!(by(ALL_INBOXES, Sort::Oldest, SortBy::From, 50, 0), vec!["gamma", "Alpha", "beta"]);
        assert_eq!(by(ALL_INBOXES, Sort::Newest, SortBy::Size, 50, 0), vec!["beta", "gamma", "Alpha"]);
        assert_eq!(by(ALL_INBOXES, Sort::Newest, SortBy::Flag, 50, 0), vec!["beta", "Alpha", "gamma"]);
        assert_eq!(by(ALL_INBOXES, Sort::Newest, SortBy::Date, 50, 0), vec!["Alpha", "beta", "gamma"]);
        assert_eq!(by(ALL_INBOXES, Sort::Oldest, SortBy::Subject, 1, 1), vec!["beta"]);
        assert_eq!(by(10, Sort::Newest, SortBy::Subject, 50, 0), vec!["gamma", "beta"]);
    }

    #[test]
    fn every_id_of_a_folder_under_a_filter_beyond_the_page() {
        let conn = two_accounts();
        assert_eq!(
            list_ids(&conn, ALL_INBOXES, None, None, 0).unwrap(),
            vec![20, 10]
        );
        conn.execute("UPDATE messages SET unread = (id = 10)", [])
            .unwrap();
        assert_eq!(
            list_ids(&conn, ALL_INBOXES, None, Some("unread"), 0).unwrap(),
            vec![10]
        );
        assert_eq!(
            list_ids(&conn, ALL_FLAGGED, None, None, 0).unwrap(),
            vec![20, 10]
        );
    }

    /// The query plan of a page of `view`, one step per line.
    fn page_plan(conn: &Connection, view: i64) -> String {
        let sql = format!(
            "EXPLAIN QUERY PLAN {}",
            messages::page_sql(conn, view, Sort::Newest).unwrap()
        );
        let mut stmt = conn.prepare(&sql).unwrap();
        let none: Option<i64> = None;
        stmt.query_map(params![view, none, 100, 0, 0, none], |r| {
            r.get::<_, String>(3)
        })
        .unwrap()
        .map(|r| r.unwrap())
        .collect::<Vec<_>>()
        .join("\n")
    }

    #[test]
    fn a_page_of_a_unified_view_reads_each_folder_by_date_not_the_whole_mailbox() {
        let conn = two_accounts();
        for view in [ALL_INBOXES, ALL_SENT, ALL_DRAFTS, ALL_ARCHIVE, ALL_TRASH] {
            let plan = page_plan(&conn, view);
            assert!(
                !plan.contains("SCAN mf"),
                "view {view} scans every message:\n{plan}"
            );
            assert!(
                plan.contains("message_folders_by_date"),
                "view {view}:\n{plan}"
            );
        }
    }

    #[test]
    fn a_unified_view_pages_across_accounts() {
        let conn = two_accounts();
        for (offset, want) in [(0, "inbox 2"), (1, "inbox 1")] {
            let page = list_filtered(&conn, ALL_INBOXES, None, None, 1, offset, 0).unwrap();
            assert_eq!(subjects(&page), vec![want]);
        }
        assert!(list_filtered(&conn, ALL_INBOXES, None, None, 1, 2, 0)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_unified_view_with_no_such_folder_is_empty() {
        let conn = crate::store::open_in_memory().unwrap();
        assert!(list_filtered(&conn, ALL_INBOXES, None, None, 50, 0, 0)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_thread_is_read_from_the_thread_index() {
        let conn = two_accounts();
        let sql = format!("EXPLAIN QUERY PLAN {}", messages::thread_sql());
        let mut stmt = conn.prepare(&sql).unwrap();
        let plan = stmt
            .query_map([10], |r| r.get::<_, String>(3))
            .unwrap()
            .map(|r| r.unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(plan.contains("messages_by_thread_key"), "{plan}");
        assert!(
            !plan.contains("SCAN m\n") && !plan.ends_with("SCAN m"),
            "{plan}"
        );
    }
}

#[cfg(test)]
mod reliability;
