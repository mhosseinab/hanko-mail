use super::{db, imap, moves, in_turns, Db, Session, Result};

// No SELECT between the generation check and the last UID operation.
async fn replay_uid(db: &Db, session: &mut Session, op: &db::Op, uid: u32) -> Result<()> {
    let path = op.payload["srcPath"].as_str().unwrap_or_default();
    let expected = op.payload["uidValidity"].as_u64();
    let selected = session.select(path).await?;
    // Old, unbound operations cannot safely be replayed: keep them failed, never report them done.
    if expected.is_none() { return Err("This change was queued before an update and could not be checked.".into()); }
    // The mailbox was rebuilt: folder sync reconciles it.
    if selected.uid_validity.map(u64::from) != expected { return Ok(()); }
    match op.kind.as_str() {
        "move" => moves::replay(db, session, op, uid).await,
        "expunge" => remove_selected(session, uid).await,
        _ => {
            let uid = match op.payload["uids"].as_array() {
                Some(batch) => {
                    let ids = batch.iter().filter_map(|v| u32::try_from(v.as_u64()?).ok()).collect::<Vec<_>>();
                    if ids.is_empty() || ids.len() != batch.len() { return Err("Invalid read targets.".into()); }
                    imap::uid_set(&ids)
                }
                None => uid.to_string(),
            };
            let flag = op.payload["flag"].as_str().unwrap_or_default();
            let sign = if op.payload["on"].as_bool() == Some(true) { "+" } else { "-" };
            session.run_command_and_check_ok(format!("UID STORE {uid} {sign}FLAGS.SILENT ({flag})")).await?;
            Ok(())
        }
    }
}

pub(crate) async fn remove_selected(session: &mut Session, uid: u32) -> Result<()> {
    session.run_command_and_check_ok(format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)")).await?;
    // Servers without UIDPLUS refuse UID EXPUNGE.
    if session.run_command_and_check_ok(format!("UID EXPUNGE {uid}")).await.is_err() {
        session.run_command_and_check_ok("EXPUNGE").await?;
    }
    Ok(())
}

pub async fn remove_on_server(session: &mut Session, folder: &str, uid: u32) -> Result<()> {
    session.select(folder).await?;
    remove_selected(session, uid).await
}

pub async fn run_ops(db: &Db, session: &mut Session, account_id: i64) -> Result<u32> {
    Ok(replay(db,session,account_id,usize::MAX).await?.0)
}

pub(crate) async fn run_before_headers(db: &Db, session: &mut Session, account_id: i64) -> Result<bool> {
    Ok(replay(db,session,account_id,4).await?.1)
}

async fn claim_move(db: &Db, id: i64) -> Result<bool> {
    in_turns(db,move |db| {
        Ok(db::lock(db).execute("UPDATE pending_ops SET payload=json_set(payload,'$.claimed',1)
            WHERE id=?1 AND kind='move'",[id])? == 1)
    }).await
}

async fn replay(db: &Db, session: &mut Session, account_id: i64, limit: usize) -> Result<(u32,bool)> {
    let ops = in_turns(db, move |db| db::due_ops(&db::lock(db), account_id, crate::now())).await?;
    let mut ran = 0;
    let mut batches = 0;
    for op in ops {
        if op.kind == "flag" {
            if batches == limit { return Ok((ran,true)); }
            batches += 1;
        }
        if op.kind == "move" && !claim_move(db,op.id).await? { continue; }
        let text = |key: &str| op.payload[key].as_str().unwrap_or_default().to_string();
        let uid = op.payload["uid"].as_u64().unwrap_or(0) as u32;
        let result = match op.kind.as_str() {
            "move" | "expunge" | "flag" => replay_uid(db, session, &op, uid).await,
            db::GMAIL_LABELS => {
                let id = op.payload["id"].as_i64().unwrap_or(0);
                crate::labels::push(db, session, &text("srcPath"), uid, id, op.payload["uidValidity"].as_u64()).await
            }
            // Sent over Microsoft Graph, not this connection (graph.rs).
            kind if crate::graph::over_graph(kind) => continue,
            // Older folder-wide requests have no safe snapshot of the intended UIDs.
            "mark-read" => Ok(()),
            "draft-upload" => {
                crate::drafts::upload_queued(db, session, op.payload["draftId"].as_i64().unwrap_or(0), op.id, account_id)
                    .await
            }
            "draft-delete" if op.payload["legacy"].as_i64() == Some(1) => {
                crate::drafts::remove_legacy_copy(session, &text("dstPath"), &text("messageIdHeader")).await
            }
            "draft-delete" => {
                crate::drafts::remove_copies(
                    session,
                    &text("dstPath"),
                    &text("messageIdHeader"),
                    op.payload["draftOwner"].as_str().map(|owner| (owner,None)),
                )
                .await
            }
            _ => Ok(()),
        };
        ran += in_turns(db, move |db| {
            let conn = db::lock(db);
            match result {
                Ok(()) => {
                    db::remove_op(&conn, op.id)?;
                    if op.kind == "move" {
                        db::forget_in_all_mail(&conn, op.payload["messageId"].as_i64().unwrap_or(0))?;
                    }
                    return Ok(1);
                }
                // A repeatedly failing operation must not hold up the rest.
                Err(_) if op.attempts >= 5 => { db::remove_op(&conn, op.id)?; }
                Err(e) => db::fail_op(&conn, op.id, &e.0)?,
            }
            Ok(0)
        }).await?;
    }
    Ok((ran,false))
}
