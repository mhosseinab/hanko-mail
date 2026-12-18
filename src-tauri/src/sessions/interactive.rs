//! A connection on loan can outlive the account that opened it.
use std::ops::{Deref, DerefMut};
use std::time::Duration;

use super::{account_guard, connect_account, renewal_of, same_renewal, AppState, Error, Renewal, Result, Session};

/// Carry the original account's renewal lock through the entire checkout.
pub(crate) struct BorrowedSession {
    session: Session,
    owner: Renewal,
}

impl Deref for BorrowedSession {
    type Target = Session;
    fn deref(&self) -> &Session { &self.session }
}

impl DerefMut for BorrowedSession {
    fn deref_mut(&mut self) -> &mut Session { &mut self.session }
}

pub(crate) async fn take_kept(state: &AppState, id: i64) -> Result<Option<BorrowedSession>> {
    let owner = renewal_of(state, id);
    let mut sessions = state.interactive.lock().await;
    if !same_renewal(state, id, &owner) {
        return Err(Error("This account was removed.".into()));
    }
    Ok(sessions.remove(&id).map(|session| BorrowedSession { session, owner }))
}

pub(crate) async fn open_session(state: &AppState, id: i64) -> Result<BorrowedSession> {
    let owner = renewal_of(state, id);
    let session = connect_account(state, id).await?;
    if !same_renewal(state, id, &owner) {
        return Err(Error("This account was removed.".into()));
    }
    Ok(BorrowedSession { session, owner })
}

/// Replace a connection that died silently instead of waiting minutes for it.
pub(crate) async fn take_session(state: &AppState, id: i64) -> Result<BorrowedSession> {
    let check_account = account_guard(state, id);
    if let Some(mut session) = take_kept(state, id).await? {
        let alive = tokio::time::timeout(Duration::from_secs(3), session.noop()).await;
        check_account()?;
        if matches!(alive, Ok(Ok(_))) { return Ok(session); }
    }
    check_account()?;
    open_session(state, id).await
}

pub(crate) async fn return_session(state: &AppState, id: i64, borrowed: BorrowedSession) {
    // Removal clears the cache under this same lock after retiring the account.
    let mut sessions = state.interactive.lock().await;
    if same_renewal(state, id, &borrowed.owner) {
        sessions.insert(id, borrowed.session);
    }
}
