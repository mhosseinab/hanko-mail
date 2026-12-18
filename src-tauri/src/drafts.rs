//! Keeping drafts on the server too, so other devices see them.
//!
//! A draft is saved locally first (see `db::save_draft`). A few seconds after
//! the last change it is appended to the account's Drafts folder, and the copy
//! of the previous version is removed. All versions carry the same Message-ID,
//! but cleanup also requires the private marker from this local draft.

use crate::db::{self, Db};
use crate::error::Result;
use crate::imap::Session;
use crate::model::DraftContent;
use crate::smtp;

/// The draft as a complete message, with the Drafts folder it belongs in.
/// None when the draft is gone or the account has no Drafts folder.
type Prepared = (String, String, String, Vec<u8>);

#[cfg(test)]
fn build(db: &Db, draft_id: i64) -> Result<Option<Prepared>> {
    prepare(db,draft_id,None)
}

fn prepare(db: &Db, draft_id: i64, queued: Option<(i64,i64)>) -> Result<Option<Prepared>> {
    let (owner, content, message_id, path, address, name) = {
        let conn = db::lock(db);
        if let Some((op,account)) = queued {
            if !db::upload_current(&conn,op,account,draft_id)? { return Ok(None); }
        }
        let Some((account_id, content, Some(message_id))) = db::draft(&conn, draft_id)? else {
            return Ok(None);
        };
        let Some((_, path)) = db::folder_by_role(&conn, account_id, "drafts")? else {
            return Ok(None);
        };
        let (address, name, _) = db::account_identity(&conn, account_id)?;
        (db::upload_owner(&conn,draft_id)?, content, message_id, path, address, name)
    };
    let draft: DraftContent = serde_json::from_str(&content)?;
    // A replacement may retire the only remote copy of a missing attachment.
    let files: Vec<_> = draft
        .attachments
        .iter()
        // Only files the user chose in the file dialog are ever read.
        .filter(|path| path.starts_with(db::STORED_FILE) || db::was_picked(&db::lock(db), path).unwrap_or(false))
        .filter_map(|path| {
            if path.starts_with(db::STORED_FILE) { return db::draft_file(&db::lock(db),path).ok(); }
            let name = std::path::Path::new(path)
                .file_name()?
                .to_str()?
                .to_string();
            Some(smtp::FilePart {
                mime_type: smtp::mime_for(&name).to_string(),
                name,
                data: std::fs::read(path).ok()?,
            })
        })
        .collect();
    if files.len() != draft.attachments.len() {
        return Err("A draft attachment is unavailable. The previous server copy was kept.".into());
    }
    let built = smtp::build(&smtp::Outgoing {
        from_name: name,
        from_address: address,
        to: draft.to,
        cc: draft.cc,
        bcc: draft.bcc,
        subject: draft.subject,
        html: if draft.quote.is_empty() {
            draft.html
        } else {
            format!("{}<br>{}", draft.html, draft.quote)
        },
        in_reply_to: draft.in_reply_to,
        references: draft.references,
        files,
        message_id: Some(message_id.clone()),
        draft: true,
        ..Default::default()
    })?;
    let mut raw = format!("X-HankoMail-Draft: {owner}\r\n").into_bytes();
    raw.extend_from_slice(&built.raw);
    Ok(Some((path, message_id, owner, raw)))
}

/// Put the current version of a draft in the server's Drafts folder and remove older copies.
#[cfg(test)]
pub async fn upload(db: &Db, session: &mut Session, draft_id: i64) -> Result<()> {
    upload_queued(db,session,draft_id,0,0).await
}

pub(crate) async fn upload_queued(db: &Db, session: &mut Session, draft_id: i64, op: i64, account: i64) -> Result<()> {
    let Some((path, message_id, owner, raw)) = crate::sync::in_turns(db, move |db| prepare(db, draft_id, Some((op,account)))).await? else {
        return Ok(());
    };
    let before = session.select(&path).await?;
    // Selecting can take long enough for an edit, discard or account switch.
    if !crate::sync::in_turns(db, move |db| {
        db::upload_current(&db::lock(db),op,account,draft_id)
    }).await? { return Ok(()); }
    session
        .append(&path, Some("(\\Draft \\Seen)"), None, &raw)
        .await?;
    // Only retire versions known to predate this append. Without UIDNEXT the newest copy is this one.
    let Some(validity) = before.uid_validity else { return Ok(()); };
    remove_copies(session, &path, &message_id, Some((&owner,Some((validity,before.uid_next))))).await
}

/// Remove the copies of a draft from the server; protect new arrivals when replacing a draft.
pub async fn remove_copies(
    session: &mut Session,
    path: &str,
    message_id: &str,
    verified: Option<(&str, Option<(u32, Option<u32>)>)>,
) -> Result<()> {
    let Some((owner, appended)) = verified else { return Ok(()); };
    let selected = session.select(path).await?;
    if appended.is_some_and(|(validity, _)| Some(validity) != selected.uid_validity) { return Ok(()); }
    let id = message_id.replace(['"', '\\', '\r', '\n'], "");
    if id.is_empty() || id != message_id { return Err("Invalid draft identifier.".into()); }
    let mut uids: Vec<u32> = session
        .uid_search(format!("HEADER Message-ID \"{id}\""))
        .await?
        .into_iter()
        .collect();
    if uids.is_empty() { return Ok(()); }
    let headers = crate::imap::fetch(session, &crate::imap::uid_set(&uids), "(UID BODY.PEEK[HEADER])").await?;
    if uids.iter().any(|uid| !headers.iter().any(|f| f.uid == Some(*uid) && f.header().is_some())) {
        return Err("Could not verify the draft copies.".into());
    }
    uids.retain(|uid| headers.iter().any(|f| f.uid == Some(*uid) &&
        f.header().filter(|h| marker(h).as_deref() == Some(owner)).and_then(|h| crate::parse::parse_header(h).message_id).as_deref() == Some(message_id)));
    if let Some((_, first_new)) = appended {
        let Some(first_new) = first_new.or_else(|| uids.iter().max().copied()) else { return Ok(()); };
        if !uids.iter().any(|uid| *uid >= first_new) { return Ok(()); }
        uids.retain(|uid| *uid < first_new);
    }
    for uid in uids {
        crate::sync::remove_selected(session, uid).await?;
    }
    Ok(())
}

/// Remove the server copy of a draft saved before copies were marked, if exactly one unmarked copy matches.
pub(crate) async fn remove_legacy_copy(session: &mut Session, path: &str, message_id: &str) -> Result<()> {
    session.select(path).await?;
    let id = message_id.replace(['"', '\\', '\r', '\n'], "");
    if id.is_empty() || id != message_id { return Err("Invalid draft identifier.".into()); }
    let uids: Vec<u32> = session.uid_search(format!("HEADER Message-ID \"{id}\"")).await?.into_iter().collect();
    if uids.is_empty() { return Ok(()); }
    let headers = crate::imap::fetch(session, &crate::imap::uid_set(&uids), "(UID BODY.PEEK[HEADER])").await?;
    if uids.iter().any(|uid| !headers.iter().any(|f| f.uid == Some(*uid) && f.header().is_some())) {
        return Err("Could not verify the draft copies.".into());
    }
    let unmarked: Vec<u32> = uids.into_iter().filter(|uid| headers.iter().any(|f| f.uid == Some(*uid) &&
        f.header().filter(|h| marker(h).is_none()).and_then(|h| crate::parse::parse_header(h).message_id).as_deref() == Some(message_id))).collect();
    match unmarked[..] {
        [uid] => crate::sync::remove_selected(session, uid).await,
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn responsiveness_draft_preparation_yields_before_reading_the_database() {
        let state = crate::server_search::tests::mailbox(1).await;
        let mut session = crate::server_search::tests::silent_server().await;
        // A discarded draft needs a lookup but no network request.
        let verify = crate::state::AppState::check_background_sql(&state.db);
        super::upload(&state.db, &mut session, 42).await.unwrap();
        verify();
    }
}

#[cfg(test)]
#[test]
fn reliability_missing_files_preserve_previous_draft() {
    let c = crate::store::open_in_memory().unwrap();
    c.execute_batch("INSERT INTO accounts(id,address,kind) VALUES(1,'a@example.test','imap');
      INSERT INTO folders(id,account_id,path,name,role) VALUES(1,1,'Drafts','Drafts','drafts');").unwrap();
    let content = r#"{"to":"b@example.test","html":"hello","attachments":["missing.txt"]}"#;
    let id = db::save_draft(&c, None, 1, content, "one@example.test", 1).unwrap();
    assert!(build(&std::sync::Arc::new(std::sync::Mutex::new(c)), id).is_err());
}

pub(crate) fn marker(raw: &[u8]) -> Option<String> {
    let msg = mail_parser::MessageParser::default().parse_headers(raw)?;
    let value = msg.header("X-HankoMail-Draft")?.as_text()?.trim();
    (value.len() == 32 && value.bytes().all(|b| b.is_ascii_hexdigit())).then(|| value.to_owned())
}

#[cfg(test)]
#[test]
fn safeguard_legacy_pending_draft_can_upload_without_claiming_old_copies() {
    let c = crate::store::open_in_memory().unwrap();
    c.execute_batch("INSERT INTO accounts(id,address,kind) VALUES(1,'a@example.test','imap');
        INSERT INTO folders(id,account_id,path,name,role) VALUES(1,1,'Drafts','Drafts','drafts');
        INSERT INTO drafts(id,account_id,content,message_id,updated_at) VALUES(1,1,'{}','old@example.test',1);").unwrap();
    db::queue_draft_upload(&c,1,1,0).unwrap();
    let db = std::sync::Arc::new(std::sync::Mutex::new(c));
    let (_,_,owner,raw) = build(&db,1).unwrap().unwrap();
    assert_eq!(marker(&raw),Some(owner.clone()));
    assert_eq!(db::draft_owner(&db::lock(&db),1).unwrap(),Some(owner));
}
