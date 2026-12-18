//! Gmail labels as HankoMail categories, over Gmail's IMAP extension (X-GM-LABELS).
//! Only user labels are touched: system labels such as \Inbox or \Important start with a
//! backslash and are never added or removed, so a change can never move a message.

use std::borrow::Cow;

use futures::TryStreamExt;

use crate::db::{self, Db};
use crate::error::Result;
use crate::imap::{self, Session};

/// A label as an IMAP quoted string, in the modified UTF-7 Gmail expects (RFC 3501 5.1.3).
pub fn encode(name: &str) -> String {
    use base64::Engine;
    let mut out = String::from("\"");
    let mut wide: Vec<u16> = Vec::new();
    let flush = |wide: &mut Vec<u16>, out: &mut String| {
        if wide.is_empty() {
            return;
        }
        let bytes: Vec<u8> = wide.iter().flat_map(|u| u.to_be_bytes()).collect();
        let code = base64::engine::general_purpose::STANDARD_NO_PAD.encode(bytes);
        out.push('&');
        out.push_str(&code.replace('/', ","));
        out.push('-');
        wide.clear();
    };
    for c in name.chars() {
        if (' '..='~').contains(&c) {
            flush(&mut wide, &mut out);
            match c {
                '&' => out.push_str("&-"),
                '"' | '\\' => {
                    out.push('\\');
                    out.push(c);
                }
                _ => out.push(c),
            }
        } else {
            let mut units = [0u16; 2];
            wide.extend_from_slice(c.encode_utf16(&mut units));
        }
    }
    flush(&mut wide, &mut out);
    out.push('"');
    out
}

/// The user labels among those Gmail reports for a message, readable.
pub fn user_labels(raw: &[Cow<'_, str>]) -> Vec<String> {
    raw.iter()
        .filter(|label| !label.starts_with('\\'))
        .map(|label| imap::decode_folder_name(label.trim_matches('"')))
        .collect()
}

/// What to add and remove so the server's user labels become the wanted ones.
/// Names compare without case, as Gmail's do.
pub fn changes(server: &[String], wanted: &[String]) -> (Vec<String>, Vec<String>) {
    let missing = |from: &[String], in_: &[String]| -> Vec<String> {
        from.iter()
            .filter(|a| !in_.iter().any(|b| b.eq_ignore_ascii_case(a)))
            .cloned()
            .collect()
    };
    (missing(wanted, server), missing(server, wanted))
}

/// Give the message at a UID the labels it carries here.
pub async fn push(db: &Db, session: &mut Session, folder: &str, uid: u32, id: i64, expected: Option<u64>) -> Result<()> {
    let selected = session.select(folder).await?;
    if expected.is_none() || selected.uid_validity.map(u64::from) != expected { return Ok(()); }
    let path = folder.to_owned();
    let wanted = crate::sync::in_turns(db, move |db| {
        let conn = db::lock(db);
        let Some(loc) = db::location(&conn,id)? else { return Ok(None); };
        if loc.folder_path != path || loc.uid != uid || loc.validity.map(u64::from) != expected { return Ok(None); }
        db::categories_of(&conn,id).map(Some)
    }).await?;
    let Some(wanted) = wanted else { return Ok(()); };
    let fetched = imap::fetch(session, &uid.to_string(), "(UID X-GM-LABELS)").await?;
    let Some(fetch) = fetched.iter().find(|f| f.uid == Some(uid)) else {
        return Ok(()); // gone from the server: nothing to label
    };
    let server = user_labels(fetch.gmail_labels().map(Vec::as_slice).unwrap_or_default());
    let (add, remove) = changes(&server, &wanted);
    for (sign, names) in [('+', add), ('-', remove)] {
        if names.is_empty() {
            continue;
        }
        let list: Vec<String> = names.iter().map(|n| encode(n)).collect();
        let query = format!("{sign}X-GM-LABELS ({})", list.join(" "));
        let _: Vec<_> = session
            .uid_store(uid.to_string(), query)
            .await?
            .try_collect()
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_quoted_in_modified_utf7() {
        assert_eq!(encode("Work"), "\"Work\"");
        assert_eq!(encode("Q&A"), "\"Q&-A\"");
        assert_eq!(encode("say \"hi\"\\"), "\"say \\\"hi\\\"\\\\\"");
        assert_eq!(encode("envoyés"), "\"envoy&AOk-s\"");
        assert_eq!(encode("日本"), "\"&ZeVnLA-\"");
        for name in ["envoyés", "日本", "Q&A", "a/b 😀"] {
            let inner = encode(name);
            assert_eq!(imap::decode_folder_name(inner.trim_matches('"')), name);
        }
    }

    #[test]
    fn only_user_labels_become_categories() {
        let raw: Vec<Cow<str>> = vec![
            "\\Inbox".into(),
            "\\Important".into(),
            "Work".into(),
            "\"envoy&AOk-s\"".into(),
        ];
        assert_eq!(user_labels(&raw), ["Work", "envoyés"]);
    }

    #[test]
    fn changes_add_and_remove_only_the_difference_ignoring_case() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            changes(&s(&["Work", "Old"]), &s(&["work", "New"])),
            (s(&["New"]), s(&["Old"]))
        );
        assert_eq!(changes(&s(&[]), &s(&[])), (vec![], vec![]));
    }
}
