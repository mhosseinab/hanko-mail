use super::{Result, Session};

pub(crate) async fn search_all(session: &mut Session, count: u32) -> Result<std::collections::HashSet<u32>> {
    use async_imap::imap_proto::{MailboxDatum, Response, Status};
    let tag = session.run_command("UID SEARCH ALL").await?;
    let mut received = false;
    let mut ids = std::collections::HashSet::new();
    while let Some(answer) = session.read_response().await? {
        match answer.parsed() {
            Response::MailboxData(MailboxDatum::Search(found)) => {
                received = true;
                ids.extend(found.iter().copied());
            }
            Response::Done { tag: done, status, .. } if *done == tag => {
                if *status == Status::Ok && received && ids.len() >= count as usize { return Ok(ids); }
                return Err("The mail server did not return a complete message list.".into());
            }
            _ => {}
        }
    }
    Err("The connection to the mail server was lost.".into())
}
