//! What kind of mail a message is, for sorting Other into Newsletters and Notifications. Read
//! from what is stored: a List-Unsubscribe header makes a newsletter, unless the sender is an
//! automatic one ("no-reply", "notifications", "billing", …); other bulk mail and mail from
//! automatic senders are notifications; the rest is from people.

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

pub fn message_kinds(conn: &Connection, ids: &[i64]) -> Result<Vec<MessageKind>> {
    let mut stmt = conn.prepare_cached("SELECT lower(from_address), unsubscribe != '', focused FROM messages WHERE id = ?1")?;
    let mut out = Vec::with_capacity(ids.len());
    for &id in ids {
        // A message that is gone is left out; any other error is reported.
        let Some((from, unsubscribe, focused)) = stmt.query_row([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?, r.get::<_, bool>(2)?))).optional()? else { continue };
        let local = from.split('@').next().unwrap_or_default();
        let automatic = AUTOMATIC.iter().any(|a| local.starts_with(a));
        let kind = if unsubscribe && !automatic { "newsletter" } else if automatic || !focused { "notice" } else { "person" };
        out.push(MessageKind { id, kind: kind.into() });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
