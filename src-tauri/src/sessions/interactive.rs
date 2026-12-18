//! A connection on loan can outlive the account that opened it.
use std::ops::{Deref, DerefMut};
use std::time::Duration;

use super::{account_guard, connect_account, same_renewal, AppState, Error, Renewal, Renewals, Result, Session};

/// A database worker can check this identity while it holds the write connection.
#[derive(Clone)]
pub(crate) struct AccountOwner {
    pub(crate) id: i64,
    pub(super) renewal: Renewal,
    renewals: Renewals,
}

impl AccountOwner {
    pub(crate) fn new(renewals: &Renewals, id: i64) -> Self {
        let renewal = renewals.lock().unwrap().entry(id).or_default().clone();
        Self { id, renewal, renewals: renewals.clone() }
    }

    pub(crate) fn check(&self) -> Result<()> {
        if same_renewal(&self.renewals, self.id, &self.renewal) {
            Ok(())
        } else {
            Err(Error("This account was removed.".into()))
        }
    }

    // During a batched deletion another mailbox can reuse a message ID even
    // before the account itself has been retired.
    pub(crate) fn check_account(&self, id: i64) -> Result<()> {
        self.check()?;
        if id != self.id {
            return Err(Error("This message is no longer in this account.".into()));
        }
        Ok(())
    }

    pub(crate) fn check_message(&self, conn: &rusqlite::Connection, id: i64) -> Result<()> {
        let location = crate::db::location(conn, id)?
            .ok_or(Error("This message is no longer on the server.".into()))?;
        self.check_account(location.account_id)
    }
}

/// Carry the original account's renewal lock through the entire checkout.
pub(crate) struct BorrowedSession {
    session: Session,
    owner: AccountOwner,
}

impl Deref for BorrowedSession {
    type Target = Session;
    fn deref(&self) -> &Session { &self.session }
}

impl DerefMut for BorrowedSession {
    fn deref_mut(&mut self) -> &mut Session { &mut self.session }
}

pub(crate) async fn take_kept(state: &AppState, id: i64) -> Result<Option<BorrowedSession>> {
    let owner = AccountOwner::new(&state.renewals, id);
    let mut sessions = state.interactive.lock().await;
    owner.check()?;
    Ok(sessions.remove(&id).map(|session| BorrowedSession { session, owner }))
}

pub(crate) async fn open_session(state: &AppState, id: i64) -> Result<BorrowedSession> {
    let owner = AccountOwner::new(&state.renewals, id);
    let session = connect_account(state, id).await?;
    owner.check()?;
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
    if borrowed.owner.id == id && borrowed.owner.check().is_ok() {
        sessions.insert(id, borrowed.session);
    }
}
