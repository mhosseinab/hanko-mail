//! What the interface says to a question while it runs: that it should end, or that the next
//! request may leave. It names each one with a token.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use tokio::sync::watch;

use crate::error::{Error, Result};

/// The requests that can be stopped, by token.
#[derive(Default)]
pub struct Calls {
    active: Mutex<HashMap<String, watch::Sender<Said>>>,
    pub(super) paused: super::resume::Shelf,
    removals: AtomicUsize,
}

#[derive(Clone, Copy, Default)]
struct Said {
    stopped: bool,
    question: bool,
    /// The requests up to this number may leave.
    allowed: i64,
    // Independent of the permission to send masked text.
    scan: Option<(i64, Option<bool>)>,
}

/// One request's side of it. It is taken off the list when it is dropped.
pub(super) struct Stop<'a> {
    calls: &'a Calls,
    pub(super) token: String,
    /// None for a request that was given no token: nothing can stop it.
    said: Option<watch::Receiver<Said>>,
}

impl Calls {
    fn open(&self) -> std::sync::MutexGuard<'_, HashMap<String, watch::Sender<Said>>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn active(&self, token: &str) -> bool {
        self.open().contains_key(token)
    }

    /// Ask can read across accounts. Stop it before the first deletion and
    /// keep new questions out until the last concurrent removal finishes.
    pub(crate) fn removing_account(&self) -> impl Drop + '_ {
        struct Removal<'a>(&'a AtomicUsize);
        impl Drop for Removal<'_> {
            fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); }
        }
        self.removals.fetch_add(1, Ordering::SeqCst);
        for call in self.open().values() {
            call.send_modify(|said| {
                if said.question { said.stopped = true }
            });
        }
        self.paused.clear();
        Removal(&self.removals)
    }

    pub(super) fn start(&self, token: Option<String>) -> Stop<'_> {
        let token = token.unwrap_or_default();
        let said = (!token.is_empty()).then(|| {
            self.open()
                .entry(token.clone())
                .or_insert_with(|| watch::channel(Said::default()).0)
                .subscribe()
        });
        Stop {
            calls: self,
            token,
            said,
        }
    }

    /// End what runs under this token. A token nothing runs under is left alone.
    pub(super) fn stop(&self, token: &str) {
        self.paused.discard(token);
        if let Some(call) = self.open().get(token) {
            call.send_modify(|said| said.stopped = true);
        }
    }

    pub(super) fn decide_scan(&self, token: &str, number: i64, approve: bool) {
        if let Some(call) = self.open().get(token) {
            call.send_modify(|said| {
                if said.scan == Some((number, None)) {
                    said.scan = Some((number, Some(approve)));
                }
            });
        }
    }

    /// Let the requests of this token leave, up to this number; without one, all of them.
    pub(super) fn allow(&self, token: &str, up_to: Option<i64>) {
        if let Some(call) = self.open().get(token) {
            call.send_modify(|said| said.allowed = said.allowed.max(up_to.unwrap_or(i64::MAX)));
        }
    }
}

impl Stop<'_> {
    pub(super) fn begin_question(&self) -> Result<()> {
        let calls = self.calls.open();
        if self.calls.removals.load(Ordering::SeqCst) != 0 {
            return Err(Error("Please wait until account removal finishes before asking a question.".into()));
        }
        if let Some(call) = calls.get(&self.token) {
            call.send_modify(|said| said.question = true);
        }
        Ok(())
    }

    /// Check again under the writer or shelf lock, even if the save was
    /// queued before Stop and only runs after the old progress was cleared.
    pub(super) fn stop_check(&self) -> impl Fn() -> bool + 'static {
        let said = self.said.clone();
        move || said.as_ref().is_some_and(|s| s.borrow().stopped)
    }

    /// Runs `work` until it ends or is stopped. Stopped, the work is dropped, which closes its connection.
    pub(super) async fn or<T>(&self, work: impl std::future::Future<Output = Result<T>>) -> Result<T> {
        let Some(said) = &self.said else {
            return work.await;
        };
        let mut said = said.clone();
        tokio::select! {
            biased;
            _ = said.wait_for(|said| said.stopped) => Err(Error("Stopped.".into())),
            done = work => done,
        }
    }

    /// Register the decision before showing it. Earlier approvals, including
    /// "Allow the rest", cannot authorize a probe, a page or a proposed entry.
    pub(super) async fn scan(&self, number: i64, show: impl FnOnce()) -> Result<bool> {
        let Some(mut said) = self.said.clone() else { return Ok(false) };
        if let Some(call) = self.calls.open().get(&self.token) {
            call.send_modify(|state| state.scan = Some((number, None)));
        }
        show();
        self.or(async {
            let result = said.wait_for(|s| matches!(s.scan, Some((n, Some(_))) if n == number)).await?;
            Ok(result.scan == Some((number, Some(true))))
        }).await
    }

    /// Whether this request may leave already.
    pub(super) fn may(&self, request: i64) -> bool {
        self.said.as_ref().is_some_and(|said| said.borrow().allowed >= request)
    }

    /// Waits until this request may leave.
    pub(super) async fn allowed(&self, request: i64) -> Result<()> {
        let Some(said) = &self.said else {
            return Err(Error("This request has to be looked at first.".into()));
        };
        let mut said = said.clone();
        let wait = async {
            said.wait_for(|said| said.allowed >= request).await?;
            Ok(())
        };
        self.or(wait).await
    }
}

impl Drop for Stop<'_> {
    fn drop(&mut self) {
        if self.said.take().is_some() {
            let mut calls = self.calls.open();
            if calls.get(&self.token).is_some_and(|call| call.receiver_count() == 0) {
                calls.remove(&self.token);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_stop_ends_only_the_call_of_its_token() {
        let calls = Calls::default();
        let one = calls.start(Some("one".into()));
        let two = calls.start(Some("two".into()));
        let unnamed = calls.start(None);
        calls.stop("one");
        calls.stop("nobody");
        calls.stop("");
        let never = std::future::pending::<Result<()>>();
        assert_eq!(one.or(never).await.unwrap_err().0, "Stopped.");
        // Also one that would be ready at once: what was stopped does not start.
        assert_eq!(one.or(async { Ok(1) }).await.unwrap_err().0, "Stopped.");
        assert_eq!(two.or(async { Ok(2) }).await.unwrap(), 2);
        assert_eq!(unnamed.or(async { Ok(3) }).await.unwrap(), 3);
    }

    #[tokio::test]
    async fn a_token_can_be_used_again_after_its_call_ended() {
        let calls = Calls::default();
        drop(calls.start(Some("one".into())));
        calls.stop("one");
        assert!(calls.start(Some("one".into())).or(async { Ok(()) }).await.is_ok());
        assert!(calls.open().is_empty());
    }

    #[tokio::test]
    async fn a_request_waits_until_it_is_allowed() {
        let calls = Calls::default();
        let one = calls.start(Some("one".into()));
        let waits = |number| tokio::time::timeout(std::time::Duration::from_millis(20), one.allowed(number));
        assert!(waits(1).await.is_err());
        calls.allow("two", None);
        assert!(waits(1).await.is_err());
        // Said twice, it still allows only that one.
        calls.allow("one", Some(1));
        calls.allow("one", Some(1));
        assert!(waits(1).await.unwrap().is_ok());
        assert!(waits(2).await.is_err());
        calls.allow("one", None);
        calls.allow("one", Some(2));
        assert!(waits(700).await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn a_request_that_waits_can_be_stopped() {
        let calls = Calls::default();
        let one = calls.start(Some("one".into()));
        let (waited, ()) = tokio::join!(one.allowed(1), async { calls.stop("one") });
        assert_eq!(waited.unwrap_err().0, "Stopped.");
        // Nobody could allow or stop this one, so it does not wait for ever.
        assert!(calls.start(None).allowed(1).await.is_err());
    }
}

#[cfg(test)]
mod scan_tests {
    use super::*;

    #[tokio::test]
    async fn only_a_fresh_image_decision_can_release_the_current_page() {
        let calls = Calls::default();
        let stop = calls.start(Some("scan".into()));
        calls.allow("scan", None);
        calls.decide_scan("scan", 2, true);
        let decide = async {
            tokio::task::yield_now().await;
            calls.decide_scan("scan", 1, true);
            calls.decide_scan("scan", 2, false);
        };
        let (choice, _) = tokio::join!(stop.scan(2, || {}), decide);
        assert!(!choice.unwrap());
        assert!(stop.scan(3, || calls.decide_scan("scan", 3, true)).await.unwrap());
        assert!(stop.scan(4, || calls.stop("scan")).await.is_err());
    }
}
