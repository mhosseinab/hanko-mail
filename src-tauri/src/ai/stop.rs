//! Ending a request to the model while it runs: the interface names each one with a token.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use tokio::sync::watch;

use crate::error::{Error, Result};

/// The requests that can be stopped, by token.
#[derive(Default)]
pub struct Calls(Mutex<HashMap<String, watch::Sender<bool>>>);

/// One request's side of it. It is taken off the list when it is dropped.
pub(super) struct Stop<'a> {
    calls: &'a Calls,
    token: String,
    /// None for a request that was given no token: nothing can stop it.
    said: Option<watch::Receiver<bool>>,
}

impl Calls {
    fn open(&self) -> std::sync::MutexGuard<'_, HashMap<String, watch::Sender<bool>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn start(&self, token: Option<String>) -> Stop<'_> {
        let token = token.unwrap_or_default();
        let said = (!token.is_empty()).then(|| {
            self.open()
                .entry(token.clone())
                .or_insert_with(|| watch::channel(false).0)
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
        if let Some(call) = self.open().get(token) {
            call.send_replace(true);
        }
    }
}

impl Stop<'_> {
    /// Runs `work` until it ends or is stopped. Stopped, the work is dropped, which closes its connection.
    pub(super) async fn or<T>(&self, work: impl std::future::Future<Output = Result<T>>) -> Result<T> {
        let Some(said) = &self.said else {
            return work.await;
        };
        let mut said = said.clone();
        tokio::select! {
            biased;
            _ = said.wait_for(|stopped| *stopped) => Err(Error("Stopped.".into())),
            done = work => done,
        }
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
}
