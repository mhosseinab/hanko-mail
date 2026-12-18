//! What newly arrived mail goes through, for IMAP and POP3 alike: blocked senders to Junk,
//! Focused choices, rules and the new-mail notice.

use std::collections::HashMap;

use crate::db::{self, Db};
use crate::error::Result;
use crate::parse::Header;
use crate::sync::Notifier;

/// What one folder's new headers need to know and collect: who is blocked, which senders
/// the user pinned to Focused or Other, and the mail that arrived while syncing.
pub(crate) struct NewHeaders {
    pub(crate) account_id: i64,
    pub(crate) folder_id: i64,
    pub(crate) is_inbox: bool,
    /// Whether the folder's first import is done: the first sync announces and filters nothing.
    pub(crate) had_mail: bool,
    pub(crate) blocked: Vec<String>,
    pub(crate) overrides: HashMap<String, bool>,
    pub(crate) announce: Announce,
    pub(crate) to_junk: Vec<i64>,
    pub(crate) arrived: Vec<(i64, String, String)>,
    pub(crate) to_rule: Vec<(i64, Header)>,
}


impl NewHeaders {
    /// The sender's "always move to Focused / Other" choice, if the user made one.
    /// Priority senders are always Focused.
    pub(crate) fn with_focus_override(&self, mut header: Header) -> Header {
        if let Some(focused) = self.overrides.get(&header.from_address.to_lowercase()) {
            header.focused = *focused;
        }
        if self.announce.is_priority(&header.from_address) {
            header.focused = true;
        }
        header
    }

    /// Nothing noted yet. `had_mail`: whether the folder's first import is done.
    pub(crate) fn new((account_id, folder_id): (i64, i64), is_inbox: bool, had_mail: bool, filters: &InboxFilters) -> Self {
        NewHeaders {
            account_id,
            folder_id,
            is_inbox,
            had_mail,
            blocked: filters.blocked.clone(),
            overrides: filters.overrides.clone(),
            announce: filters.announce.clone(),
            to_junk: Vec::new(),
            arrived: Vec::new(),
            to_rule: Vec::new(),
        }
    }

    /// `note`, with Gatekeeper's choice kept by the transaction that stores the message: mail
    /// stored before a sync is cut short still waits in the Screener.
    pub(crate) fn note_stored(&mut self, conn: &rusqlite::Connection, id: i64, header: Header, unread: bool) -> Result<()> {
        if self.note(id, header, unread) {
            db::set_screened(conn, &[id])?;
        }
        Ok(())
    }

    /// Note a stored message: Junk for a blocked sender, otherwise rules and the notice.
    /// Returns whether this message needs marking for the Screener.
    pub(crate) fn note(&mut self, id: i64, header: Header, unread: bool) -> bool {
        let before = self.announce.screened.len();
        // Mail from a blocked sender goes to Junk: no notification, no rules.
        if self.is_inbox && self.had_mail && crate::blocked::is_blocked(&self.blocked, &header.from_address) {
            self.to_junk.push(id);
        } else if self.is_inbox && unread && self.had_mail {
            if self.announce.screens(header.focused, &header.from_address) {
                self.announce.screened.push(id);
            } else {
                // Auto-Drafts makes its own choice of this mail, whatever the notice is.
                self.announce.announced.push(id);
                if self.announce.announces(header.focused, &header.from_address) {
                    self.arrived.push((id, header.from_name.clone(), header.subject.clone()));
                }
            }
            self.to_rule.push((id, header));
        }
        self.announce.screened.len() > before
    }

    /// Keep rules and suggestion writes on a blocking worker, returning only
    /// what the borrowed notifier needs once the changes are visible.
    pub(crate) async fn finish(self, db: &Db, rules: Vec<crate::rules::Rule>, notifier: &dyn Notifier) -> Result<()> {
        let account = self.account_id;
        let arrived = crate::sync::in_turns(db, move |db| {
            apply_rules(db, &rules, &self)?;
            Ok(self.arrived)
        }).await?;
        announce(account, &arrived, notifier);
        Ok(())
    }
}

/// Junk moves, rules and suggestions for what the headers brought in.
fn apply_rules(db: &Db, rules: &[crate::rules::Rule], run: &NewHeaders) -> Result<()> {
    let account_id = run.account_id;
    for id in &run.to_junk {
        // No undo window: nobody is watching. An account without a Junk folder keeps the message.
        let _ = crate::actions::move_to_role(
            db,
            *id,
            "junk",
            chrono::Utc::now().timestamp() - crate::actions::UNDO_WINDOW,
        );
    }
    for (id, header) in &run.to_rule {
        crate::rules::apply(
            db,
            rules,
            account_id,
            *id,
            header,
            chrono::Utc::now().timestamp(),
        )?;
    }
    // Auto-Drafts: new inbox mail that is not screened waits for a suggested reply, while that is on.
    crate::ai::queue_suggestions(&db::lock(db), &run.announce.announced, chrono::Utc::now().timestamp())?;
    Ok(())
}

fn announce(account_id: i64, arrived: &[(i64, String, String)], notifier: &dyn Notifier) {
    if let Some(&(open, ..)) = arrived.first() {
        let mail: Vec<(String, String)> = arrived.iter().map(|(_, from, subject)| (from.clone(), subject.clone())).collect();
        notifier.new_mail_opening(account_id, &mail, open);
    }
}

/// Gatekeeper's allowed people and the accounts' own addresses, while it is on.
fn screen_list(conn: &rusqlite::Connection) -> Result<Option<Vec<String>>> {
    if !crate::settings::screen_new_senders_on(conn)? {
        return Ok(None);
    }
    let mut list = db::screen_allowed(conn)?;
    list.extend(db::list_accounts(conn)?.into_iter().map(|a| a.address.to_lowercase()));
    Ok(Some(list))
}

pub(crate) struct InboxFilters {
    pub(crate) blocked: Vec<String>,
    pub(crate) rules: Vec<crate::rules::Rule>,
    pub(crate) overrides: HashMap<String, bool>,
    pub(crate) announce: Announce,
}

/// What new mail is announced: the "notify_for" choice (all, focused or priority) and the
/// priority senders, who are always announced. Without a choice, notices follow the Focused
/// inbox as before: only Focused mail while it is on, all mail while it is off.
/// With Gatekeeper on, `screen` holds who may reach the inbox (allowed people and the accounts
/// themselves); a first message from anyone else is collected in `screened`, not announced.
#[derive(Clone)]
pub(crate) struct Announce {
    pub(crate) focused_inbox: bool,
    pub(crate) notify_for: Option<String>,
    pub(crate) priority: Vec<String>,
    pub(crate) screen: Option<Vec<String>>,
    pub(crate) screened: Vec<i64>,
    /// New unread inbox mail that is not screened, announced or not: for Auto-Drafts, which
    /// decides for itself which of it gets a suggestion.
    pub(crate) announced: Vec<i64>,
}

impl Announce {
    pub(crate) fn is_priority(&self, address: &str) -> bool {
        crate::blocked::is_blocked(&self.priority, address)
    }

    /// Whether Gatekeeper holds this mail back: a person (Focused mail) not allowed yet.
    pub(crate) fn screens(&self, focused: bool, address: &str) -> bool {
        let Some(allowed) = &self.screen else { return false };
        focused && !self.is_priority(address) && !allowed.contains(&address.trim().to_lowercase())
    }

    pub(crate) fn announces(&self, focused: bool, address: &str) -> bool {
        if self.is_priority(address) {
            return true;
        }
        match self.notify_for.as_deref() {
            Some("all") => true,
            Some("focused") => focused,
            Some("priority") => false,
            _ => focused || !self.focused_inbox,
        }
    }
}

/// Blocked senders and rules (inbox only), and the Focused settings, read once per folder.
pub(crate) fn inbox_filters(db: &Db, is_inbox: bool) -> Result<InboxFilters> {
    let blocked = if is_inbox {
        crate::blocked::list(&db::lock(db))?
    } else {
        Vec::new()
    };
    let conn = db::lock(db);
    let announce = Announce {
        focused_inbox: crate::settings::focused_inbox_on(&conn)?,
        notify_for: crate::settings::notify_for(&conn)?,
        priority: crate::settings::priority_senders(&conn)?,
        screen: screen_list(&conn)?,
        screened: Vec::new(),
        announced: Vec::new(),
    };
    let overrides: HashMap<String, bool> = db::get_setting(&conn, "focus_overrides")?
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default();
    let rules = if is_inbox {
        db::list_rules(&conn)?
    } else {
        Vec::new()
    };
    Ok(InboxFilters {
        blocked,
        rules,
        overrides,
        announce,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finish_new_headers(db: &Db, rules: &[crate::rules::Rule], run: &NewHeaders, notifier: &dyn Notifier) -> Result<()> {
        apply_rules(db, rules, run)?;
        announce(run.account_id, &run.arrived, notifier);
        Ok(())
    }

    fn notice(notify_for: Option<&str>, focused_inbox: bool, priority: &[&str]) -> Announce {
        Announce {
            focused_inbox,
            notify_for: notify_for.map(str::to_string),
            priority: priority.iter().map(|s| s.to_string()).collect(),
            screen: None,
            screened: Vec::new(),
            announced: Vec::new(),
        }
    }

    #[test]
    fn without_a_choice_notices_follow_the_focused_inbox_as_before() {
        let on = notice(None, true, &[]);
        assert!(on.announces(true, "ann@shop.example"));
        assert!(!on.announces(false, "news@shop.example"));
        let off = notice(None, false, &[]);
        assert!(off.announces(false, "news@shop.example"));
    }

    #[test]
    fn the_notify_for_choice_decides_what_is_announced() {
        let all = notice(Some("all"), true, &[]);
        assert!(all.announces(false, "news@shop.example"));
        let focused = notice(Some("focused"), false, &[]);
        assert!(focused.announces(true, "ann@work.example"));
        assert!(!focused.announces(false, "news@shop.example"));
        let priority = notice(Some("priority"), true, &["lena@work.example", "@studio.example"]);
        assert!(!priority.announces(true, "ann@work.example"));
        assert!(priority.announces(true, "Lena@Work.example"));
        assert!(priority.announces(false, "kai@studio.example"));
    }

    #[test]
    fn gatekeeper_holds_back_a_new_person_but_not_bulk_mail_priority_or_allowed_people() {
        let mut a = notice(None, true, &["@studio.example"]);
        assert!(!a.screens(true, "kai@new.example"), "off: nobody is screened");
        a.screen = Some(vec!["lena@work.example".into()]);
        assert!(a.screens(true, "Kai@New.example"));
        assert!(!a.screens(true, "LENA@work.example"));
        assert!(!a.screens(false, "news@shop.example"));
        assert!(!a.screens(true, "kai@studio.example"));
    }

    #[test]
    fn new_inbox_mail_waits_for_a_suggestion_whatever_the_notice_choice_but_not_screened_or_blocked_mail() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, from_address, date) VALUES (1, 1, 'omar@haddad.example', 1), (2, 1, 'kai@new.example', 2), (3, 1, 'spam@bad.example', 3);",
        )
        .unwrap();
        db::set_setting(&conn, "ai_auto_drafts", "focused").unwrap();
        let db: Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        let mut announce = notice(Some("priority"), true, &[]);
        announce.screen = Some(vec!["omar@haddad.example".into()]);
        let mut run = NewHeaders { account_id: 1, folder_id: 10, is_inbox: true, had_mail: true, blocked: vec!["spam@bad.example".into()], overrides: HashMap::new(), announce, to_junk: Vec::new(), arrived: Vec::new(), to_rule: Vec::new() };
        for (id, from) in [(1, "omar@haddad.example"), (2, "kai@new.example"), (3, "spam@bad.example")] {
            run.note(id, Header { from_address: from.into(), focused: true, ..Default::default() }, true);
        }
        assert!(run.arrived.is_empty(), "only priority senders are announced");
        finish_new_headers(&db, &[], &run, &crate::sync::Silent).unwrap();
        assert_eq!(db::next_ai_suggestion(&db::lock(&db)).unwrap(), (Some(1), 1));
    }

    #[test]
    fn a_screened_message_waits_in_the_screener_as_soon_as_it_is_stored_not_when_the_sync_ends() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, from_address, date) VALUES (1, 1, 'kai@new.example', 1), (2, 1, 'lena@work.example', 2);",
        )
        .unwrap();
        let mut announce = notice(None, true, &[]);
        announce.screen = Some(vec!["lena@work.example".into()]);
        let mut run = NewHeaders { account_id: 1, folder_id: 10, is_inbox: true, had_mail: true, blocked: Vec::new(), overrides: HashMap::new(), announce, to_junk: Vec::new(), arrived: Vec::new(), to_rule: Vec::new() };
        for (id, from) in [(1, "kai@new.example"), (2, "lena@work.example")] {
            run.note_stored(&conn, id, Header { from_address: from.into(), focused: true, ..Default::default() }, true).unwrap();
        }
        let screened: Vec<i64> = conn.prepare("SELECT id FROM messages WHERE screened = 1").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(screened, [1]);
    }

    #[test]
    fn mail_from_someone_allowed_while_the_sync_runs_is_not_screened_again_at_its_end() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');
             INSERT INTO messages (id, account_id, from_address, date) VALUES (1, 1, 'kai@new.example', 1);",
        )
        .unwrap();
        let mut announce = notice(None, true, &[]);
        announce.screen = Some(Vec::new());
        let mut run = NewHeaders { account_id: 1, folder_id: 10, is_inbox: true, had_mail: true, blocked: Vec::new(), overrides: HashMap::new(), announce, to_junk: Vec::new(), arrived: Vec::new(), to_rule: Vec::new() };
        run.note_stored(&conn, 1, Header { from_address: "kai@new.example".into(), focused: true, ..Default::default() }, true).unwrap();
        db::allow_senders(&conn, &["kai@new.example".to_string()]).unwrap();
        let db: Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        finish_new_headers(&db, &[], &run, &crate::sync::Silent).unwrap();
        let screened: i64 = db::lock(&db).query_row("SELECT screened FROM messages WHERE id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(screened, 0);
    }

    #[test]
    fn the_new_mail_notice_knows_which_message_a_click_opens() {
        struct Heard(std::sync::Mutex<Vec<(usize, i64)>>);
        impl crate::sync::Notifier for Heard {
            fn progress(&self, _: crate::model::Progress) {}
            fn changed(&self, _: i64) {}
            fn new_mail_opening(&self, _: i64, mail: &[(String, String)], open: i64) {
                self.0.lock().unwrap().push((mail.len(), open));
            }
        }
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch("INSERT INTO accounts (id, address, kind) VALUES (1, 'ann@work.example', 'imap');").unwrap();
        let mut run = NewHeaders { account_id: 1, folder_id: 10, is_inbox: true, had_mail: true, blocked: Vec::new(), overrides: HashMap::new(), announce: notice(None, true, &[]), to_junk: Vec::new(), arrived: Vec::new(), to_rule: Vec::new() };
        run.note(7, Header { from_address: "kai@new.example".into(), focused: true, ..Default::default() }, true);
        let heard = Heard(Default::default());
        let db: Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        finish_new_headers(&db, &[], &run, &heard).unwrap();
        assert_eq!(*heard.0.lock().unwrap(), [(1, 7)]);
    }

    #[test]
    fn priority_senders_are_always_announced_and_always_focused() {
        let focused = notice(Some("focused"), true, &["lena@work.example"]);
        assert!(focused.announces(false, "lena@work.example"));
        assert!(focused.is_priority("lena@work.example"));
        assert!(!focused.is_priority("ann@work.example"));
    }
}
