//! Message-ID isn't unique. Only COPYUID tells us which destination row
//! belongs to a move. Otherwise let the next sync import the actual headers.
use async_imap::imap_proto::{Response, ResponseCode, Status, UidSetMember};
use super::{db, in_turns, remove_selected, Db, Result, Session};

fn single(set: &[UidSetMember]) -> Option<u32> {
    match set {
        [UidSetMember::Uid(n)] => Some(*n),
        [UidSetMember::UidRange(r)] if r.start() == r.end() => Some(*r.start()),
        _ => None,
    }
}

/// The server's mapping, and whether the source still has to be removed (COPY).
async fn transfer(session: &mut Session, uid: u32, dst: &str) -> Result<(Option<(u32,u32)>,bool)> {
    if dst.is_empty() || dst.contains(['\r','\n','\0']) {
        return Err("Invalid destination folder.".into());
    }
    let quoted = dst.replace('\\', "\\\\").replace('"', "\\\"");
    for verb in ["MOVE", "COPY"] {
        let tag = session.run_command(format!("UID {verb} {uid} \"{quoted}\"")).await?;
        let mut mapping = None;
        loop {
            let Some(answer) = session.read_response().await? else {
                return Err("Lost connection while moving mail.".into());
            };
            let (code, done) = match answer.parsed() {
                Response::Data { status: Status::Ok, code, .. } => (code, false),
                Response::Done { tag: end, status, code, .. } if *end == tag => {
                    if *status != Status::Ok {
                        if verb == "MOVE" && mapping.is_none() && matches!(status, Status::No | Status::Bad) {
                            break;
                        }
                        return Err("The mail server refused the move.".into());
                    }
                    (code, true)
                }
                _ => continue,
            };
            if let Some(ResponseCode::CopyUid(generation, from, to)) = code {
                if single(from) == Some(uid) {
                    mapping = single(to).map(|new| (*generation, new));
                }
            }
            if done { return Ok((mapping, verb == "COPY")); }
        }
    }
    Err("Could not move mail.".into())
}

pub(super) async fn replay(db: &Db, session: &mut Session, op: &db::Op, uid: u32) -> Result<()> {
    let dst = op.payload["dstPath"].as_str().unwrap_or_default().to_owned();
    let id = op.payload["messageId"].as_i64().unwrap_or_default();
    // A COPY already made is never sent again: a retry only removes the source.
    let (mapping, copied) = match op.payload["copied"].as_i64() {
        Some(1) => (copied_to(&op.payload), true),
        _ => transfer(session, uid, &dst).await?,
    };
    if copied {
        let op_id = op.id;
        in_turns(db, move |db| db::mark_copied(&db::lock(db), op_id, mapping)).await?;
    }
    if let Some((generation, new)) = mapping {
        in_turns(db, move |db| db::bind_moved(&db::lock(db), id, &dst, generation, new)).await?;
    }
    if copied { remove_selected(session, uid).await?; }
    Ok(())
}

fn copied_to(payload: &serde_json::Value) -> Option<(u32,u32)> {
    let field = |key: &str| u32::try_from(payload[key].as_u64()?).ok();
    Some((field("copyGeneration")?, field("copyUid")?))
}
