//! What kind of mail a message is, for sorting Other into Newsletters and Notifications and for
//! their own views (frame 7). Stored when mail arrives, by this rule: a List-Unsubscribe header
//! makes a newsletter, unless the sender is an automatic one ("no-reply", "notifications",
//! "billing", …); other bulk mail and mail from automatic senders are notifications; the rest is
//! from people.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct MessageKind {
    pub id: i64,
    #[cfg_attr(test, ts(type = "\"person\" | \"newsletter\" | \"notice\""))]
    pub kind: String,
}

/// Local parts of automatic senders (the part before "@", at its start).
pub(super) const AUTOMATIC: [&str; 16] = ["noreply", "no-reply", "no_reply", "donotreply", "do-not-reply", "notification", "notify", "alert", "mailer-daemon", "billing", "receipt", "invoice", "security", "account", "order", "postmaster"];

/// Whether an address is an automatic sender's.
pub(crate) fn is_automatic(from: &str) -> bool {
    let local = from.split('@').next().unwrap_or_default().to_lowercase();
    AUTOMATIC.iter().any(|a| local.starts_with(a))
}

/// The kind of a message from its sender, whether it can be unsubscribed from, and Focused.
pub(crate) fn kind_of(from: &str, unsubscribe: bool, focused: bool) -> &'static str {
    let automatic = is_automatic(from);
    if unsubscribe && !automatic { "newsletter" } else if automatic || !focused { "notice" } else { "person" }
}

/// The stored kind of each message (migration 0018), or the rule's for mail stored without one.
pub fn message_kinds(conn: &Connection, ids: &[i64]) -> Result<Vec<MessageKind>> {
    let mut stmt = conn.prepare_cached("SELECT kind, from_address, unsubscribe != '', focused FROM messages WHERE id = ?1")?;
    let mut out = Vec::with_capacity(ids.len());
    for &id in ids {
        // A message that is gone is left out; any other error is reported.
        let Some((stored, from, unsubscribe, focused)) = stmt.query_row([id], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?, r.get::<_, bool>(3)?))).optional()? else { continue };
        let kind = stored.unwrap_or_else(|| kind_of(&from, unsubscribe, focused).into());
        out.push(MessageKind { id, kind });
    }
    Ok(out)
}

/// Every message id from one sender in a folder or view under a filter, beyond the loaded page:
/// what a sender group's actions cover (frame 7c). The mail the list shows, as `list_ids` reads it.
pub fn sender_ids(conn: &Connection, folder_id: i64, focused: Option<bool>, only: Option<&str>, sender: &str, now: i64) -> Result<Vec<i64>> {
    let (prefix, condition) = super::messages::listing_where(conn, folder_id, only)?;
    let sql = format!(
        "{prefix} SELECT m.id FROM messages m JOIN message_folders mf ON mf.message_id = m.id JOIN folders f ON f.id = mf.folder_id
         {condition} AND lower(m.from_address) = lower(?3) AND ?4 IS NULL ORDER BY mf.date DESC, mf.message_id DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let none: Option<i64> = None;
    let rows = stmt.query_map(rusqlite::params![folder_id, focused, sender, none, now, only], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focused_inboxes_keep_notices_and_senders_moved_to_focused() {
        use crate::db::{list_filtered, list_ids, list_pinned, set_sender_focus, set_setting, ALL_INBOXES, ALL_NEWSLETTERS, ALL_NOTICES};
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'a@example.test', 'imap'), (2, 'b@example.test', 'imap');
             INSERT INTO folders (id, account_id, path, name, role) VALUES
               (10, 1, 'INBOX', 'Inbox', 'inbox'), (20, 2, 'INBOX', 'Inbox', 'inbox');
             INSERT INTO messages (id, account_id, from_address, kind, focused, unread, pinned, date, unsubscribe) VALUES
               (1, 1, 'no-reply@jobs.test', 'notice', 1, 1, 1, 1331, ''),
               (2, 1, 'sam@jobs.test', 'person', 1, 0, 0, 840, ''),
               (3, 2, 'team@shop.test', 'newsletter', 0, 1, 0, 901, 'leave'),
               (4, 2, 'alerts@shop.test', 'notice', 0, 1, 0, 902, '');
             INSERT INTO message_folders (message_id, folder_id, date) SELECT id, account_id * 10, date FROM messages;"
        ).unwrap();
        set_setting(&conn, "kind_views", "on").unwrap();
        set_sender_focus(&conn, 3, true).unwrap();
        let page = |folder, focus, offset| list_filtered(&conn, folder, Some(focus), None, 2, offset, 2000)
            .unwrap().into_iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(page(10, true, 0), [1, 2]);
        assert_eq!(page(20, true, 0), [3]);
        assert_eq!(page(ALL_INBOXES, true, 0), [1, 3]);
        assert_eq!(page(ALL_INBOXES, true, 2), [2]);
        assert_eq!(page(ALL_INBOXES, false, 0), [4]);
        assert_eq!(list_ids(&conn, ALL_INBOXES, Some(true), Some("unread"), 2000).unwrap(), [1, 3]);
        assert_eq!(sender_ids(&conn, ALL_INBOXES, Some(true), None, "no-reply@jobs.test", 2000).unwrap(), [1]);
        assert_eq!(list_pinned(&conn, ALL_INBOXES, Some(true)).unwrap()[0].id, 1);
        assert_eq!(list_ids(&conn, ALL_NOTICES, None, None, 2000).unwrap(), [1, 4]);
        assert_eq!(list_ids(&conn, ALL_NEWSLETTERS, None, None, 2000).unwrap(), [3]);
        // Today requests the combined inbox without narrowing it to either tab.
        set_setting(&conn, "focused_inbox", "on").unwrap();
        assert_eq!(list_ids(&conn, ALL_INBOXES, None, None, 2000).unwrap(), [1, 4, 3, 2]);
    }

    #[test]
    fn mail_is_a_newsletter_a_notice_or_from_a_person() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, from_address, unsubscribe, focused, date) VALUES
               (1, 1, 'news@shop.example', '<mailto:leave@shop.example>', 0, 1),
               (2, 1, 'no-reply@bank.example', '<https://bank.example/u>', 0, 1),
               (3, 1, 'builds@ci.example', '', 0, 1),
               (4, 1, 'Notifications@github.example', '', 1, 1),
               (5, 1, 'lena@work.example', '', 1, 1);",
        )
        .unwrap();
        let kinds: Vec<String> = message_kinds(&conn, &[1, 2, 3, 4, 5, 99]).unwrap().into_iter().map(|k| k.kind).collect();
        assert_eq!(kinds, vec!["newsletter", "notice", "notice", "notice", "person"]);
    }

    #[test]
    fn a_missing_message_is_skipped_but_a_database_error_is_reported() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, from_address, focused, date) VALUES (1, 1, 'lena@work.example', 1, 1), (2, 1, 'kai@new.example', 'yes', 1);",
        )
        .unwrap();
        assert_eq!(message_kinds(&conn, &[1, 99]).unwrap().len(), 1);
        assert!(message_kinds(&conn, &[1, 2]).is_err());
    }

    /// Mail keeps its kind from when it arrived, and a sender moved between Focused and Other
    /// keeps the rule: a person moved to Other is a notice, a newsletter stays one.
    #[test]
    fn mail_is_stored_with_its_kind_and_keeps_it_in_step_with_focused() {
        use crate::parse::Header;
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch("INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap'); INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox');").unwrap();
        let arrive = |from: &str, unsubscribe: &str, focused: bool| {
            let header = Header { from_address: from.into(), unsubscribe: unsubscribe.into(), focused, ..Default::default() };
            crate::db::insert_message(&conn, &crate::db::NewMessage { account_id: 1, folder_id: 10, uid: None, header: &header, fallback_date: 1, size: 0, unread: true, flagged: false }).unwrap()
        };
        let ids = [arrive("news@shop.example", "{}", false), arrive("billing@shop.example", "", true), arrive("lena@work.example", "", true)];
        let stored = |conn: &Connection| -> Vec<String> { ids.iter().map(|id| conn.query_row("SELECT kind FROM messages WHERE id = ?1", [id], |r| r.get(0)).unwrap()).collect() };
        assert_eq!(stored(&conn), ["newsletter", "notice", "person"]);
        crate::db::set_sender_focus(&conn, ids[2], false).unwrap();
        crate::db::set_sender_focus(&conn, ids[0], true).unwrap();
        assert_eq!(stored(&conn), ["newsletter", "notice", "notice"]);
        crate::db::set_sender_focus(&conn, ids[2], true).unwrap();
        assert_eq!(stored(&conn)[2], "person");
        // What is stored is what the interface is told.
        conn.execute("UPDATE messages SET kind = 'newsletter' WHERE id = ?1", [ids[2]]).unwrap();
        assert_eq!(message_kinds(&conn, &[ids[2]]).unwrap()[0].kind, "newsletter");
    }

    /// Newsletters and Notifications list inbox mail of their kind (frame 7): not from priority
    /// senders, not waiting in the Screener, not snoozed, not in Junk or Trash. With "kind_views"
    /// on, All inboxes keeps only the rest.
    #[test]
    fn newsletters_and_notifications_are_views_of_their_own() {
        use crate::db::{list_filtered, list_ids, set_setting, ALL_INBOXES, ALL_NEWSLETTERS, ALL_NOTICES};
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox'), (11, 1, 'Junk', 'Junk', 'junk'), (12, 1, 'Trash', 'Trash', 'trash');
             INSERT INTO messages (id, account_id, subject, from_address, kind, unread, screened, snoozed_until, date) VALUES
               (1, 1, 'digest', 'news@shop.example', 'newsletter', 1, 0, NULL, 1),
               (2, 1, 'old digest', 'news@shop.example', 'newsletter', 0, 0, NULL, 2),
               (3, 1, 'receipt', 'billing@shop.example', 'notice', 1, 0, NULL, 3),
               (4, 1, 'alert', 'alerts@studio.example', 'notice', 1, 0, NULL, 4),
               (5, 1, 'hello', 'lena@work.example', 'person', 1, 0, NULL, 5),
               (6, 1, 'first digest', 'news@new.example', 'newsletter', 1, 1, NULL, 6),
               (7, 1, 'junk digest', 'news@spam.example', 'newsletter', 1, 0, NULL, 7),
               (8, 1, 'deleted receipt', 'billing@shop.example', 'notice', 1, 0, NULL, 8),
               (9, 1, 'later digest', 'news@shop.example', 'newsletter', 1, 0, 5000, 9),
               (10, 1, 'no kind yet', 'kai@new.example', NULL, 1, 0, NULL, 10);
             INSERT INTO message_folders (message_id, folder_id, date) SELECT id, CASE id WHEN 7 THEN 11 WHEN 8 THEN 12 ELSE 10 END, date FROM messages;",
        )
        .unwrap();
        set_setting(&conn, "priority_senders", r#"["@studio.example"]"#).unwrap();
        set_setting(&conn, "kind_views", "off").unwrap();
        let list = |view| list_filtered(&conn, view, None, None, 50, 0, 100).unwrap().into_iter().map(|m| m.subject).collect::<Vec<_>>();
        assert_eq!(list(ALL_NEWSLETTERS), ["old digest", "digest"]);
        assert_eq!(list(ALL_NOTICES), ["receipt"]);
        assert_eq!(list(ALL_INBOXES), ["no kind yet", "hello", "alert", "receipt", "old digest", "digest"]);
        set_setting(&conn, "kind_views", "on").unwrap();
        assert_eq!(list(ALL_INBOXES), ["no kind yet", "hello", "alert"]);
        assert_eq!(list_ids(&conn, ALL_INBOXES, None, None, 100).unwrap(), [10, 5, 4]);
        // The sidebar's counts: unread mail only.
        assert_eq!(list_ids(&conn, ALL_NEWSLETTERS, None, Some("unread"), 100).unwrap(), [1]);
        assert_eq!(list_ids(&conn, ALL_NOTICES, None, Some("unread"), 100).unwrap(), [3]);
    }

    /// A pinned newsletter is pinned in its view, and with the views on not in All inboxes.
    #[test]
    fn a_pinned_newsletter_is_pinned_in_its_view() {
        use crate::db::{list_pinned, set_setting, ALL_INBOXES, ALL_NEWSLETTERS, ALL_NOTICES};
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox');
             INSERT INTO messages (id, account_id, subject, from_address, kind, pinned, date) VALUES (1, 1, 'digest', 'news@shop.example', 'newsletter', 1, 1);
             INSERT INTO message_folders (message_id, folder_id, date) VALUES (1, 10, 1);",
        )
        .unwrap();
        set_setting(&conn, "kind_views", "off").unwrap();
        let pinned = |view| list_pinned(&conn, view, None).unwrap().len();
        assert_eq!((pinned(ALL_NEWSLETTERS), pinned(ALL_NOTICES), pinned(ALL_INBOXES)), (1, 0, 1));
        set_setting(&conn, "kind_views", "on").unwrap();
        assert_eq!(pinned(ALL_INBOXES), 0);
    }

    /// A sender group's actions cover all of the sender's mail in the view, not only the loaded
    /// page (frame 7c): the same mail the list shows, whatever the case of the address.
    #[test]
    fn a_senders_mail_in_a_view_is_listed_as_the_list_shows_it() {
        use crate::db::{sender_ids, set_setting, ALL_INBOXES, ALL_NEWSLETTERS};
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox'), (11, 1, 'Junk', 'Junk', 'junk'), (12, 1, 'Trash', 'Trash', 'trash');
             INSERT INTO messages (id, account_id, subject, from_address, kind, focused, unread, screened, snoozed_until, date) VALUES
               (1, 1, 'digest', 'news@shop.example', 'newsletter', 0, 1, 0, NULL, 1),
               (2, 1, 'old digest', 'News@Shop.example', 'newsletter', 0, 0, 0, NULL, 2),
               (3, 1, 'other sender', 'news@else.example', 'newsletter', 0, 1, 0, NULL, 3),
               (4, 1, 'snoozed digest', 'news@shop.example', 'newsletter', 0, 1, 0, 5000, 4),
               (5, 1, 'junk digest', 'news@shop.example', 'newsletter', 0, 1, 0, NULL, 5),
               (6, 1, 'deleted digest', 'news@shop.example', 'newsletter', 0, 1, 0, NULL, 6),
               (7, 1, 'screened digest', 'news@shop.example', 'newsletter', 0, 1, 1, NULL, 7),
               (8, 1, 'focused digest', 'news@shop.example', 'newsletter', 1, 0, 0, NULL, 8);
             INSERT INTO message_folders (message_id, folder_id, date) SELECT id, CASE id WHEN 5 THEN 11 WHEN 6 THEN 12 ELSE 10 END, date FROM messages;",
        )
        .unwrap();
        set_setting(&conn, "kind_views", "off").unwrap();
        let ids = |view, focused, only| sender_ids(&conn, view, focused, only, "news@shop.example", 100).unwrap();
        // Other: not snoozed, not in Junk or Trash, not waiting in the Screener, not in Focused.
        assert_eq!(ids(ALL_INBOXES, Some(false), None), [2, 1]);
        assert_eq!(ids(ALL_INBOXES, Some(false), Some("unread")), [1]);
        assert_eq!(ids(10, None, None), [8, 2, 1]);
        assert_eq!(ids(ALL_NEWSLETTERS, None, None), [8, 2, 1]);
        // A priority sender's mail stays in the inbox, out of the view; with the views on, All
        // inboxes leaves the view's mail out.
        set_setting(&conn, "priority_senders", r#"["news@shop.example"]"#).unwrap();
        assert_eq!(ids(ALL_NEWSLETTERS, None, None), Vec::<i64>::new());
        set_setting(&conn, "priority_senders", "[]").unwrap();
        set_setting(&conn, "kind_views", "on").unwrap();
        assert_eq!(ids(ALL_INBOXES, None, None), Vec::<i64>::new());
        assert_eq!(ids(ALL_NEWSLETTERS, None, None), [8, 2, 1]);
    }

    /// With the views on, the Other tab still lists its newsletters and notifications (sorted
    /// there under their headings); All inboxes and Focused leave them out.
    #[test]
    fn the_other_tab_keeps_its_newsletters_and_notifications_with_the_views_on() {
        use crate::db::{list_filtered, list_ids, list_pinned, sender_ids, set_setting, ALL_INBOXES};
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox');
             INSERT INTO messages (id, account_id, subject, from_address, kind, focused, pinned, date) VALUES
               (1, 1, 'digest', 'news@shop.example', 'newsletter', 0, 1, 1),
               (2, 1, 'receipt', 'no-reply@bank.example', 'notice', 0, 0, 2),
               (3, 1, 'hello', 'lena@studio.example', 'person', 1, 0, 3);
             INSERT INTO message_folders (message_id, folder_id, date) SELECT id, 10, date FROM messages;",
        )
        .unwrap();
        set_setting(&conn, "kind_views", "on").unwrap();
        let page = |focused| list_filtered(&conn, ALL_INBOXES, focused, None, 50, 0, 100).unwrap().into_iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(page(Some(false)), [2, 1]);
        assert_eq!(page(Some(true)), [3]);
        assert_eq!(page(None), [3]);
        assert_eq!(list_ids(&conn, ALL_INBOXES, Some(false), None, 100).unwrap(), [2, 1]);
        assert_eq!(sender_ids(&conn, ALL_INBOXES, Some(false), None, "news@shop.example", 100).unwrap(), [1]);
        assert_eq!(list_pinned(&conn, ALL_INBOXES, Some(false)).unwrap().len(), 1);
    }
}
