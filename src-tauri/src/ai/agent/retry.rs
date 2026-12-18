//! Only a temporary refusal or a connection that never opened can be retried.
//! The caller previews and records each attempt as a separate model request.

use std::time::Duration;

use super::Line;
use crate::error::Result;

#[derive(Default)]
pub(super) struct Backoff {
    attempts: usize,
    next: Option<Duration>,
}

impl Backoff {
    pub(super) fn schedule(&mut self, status: Option<u16>, after: Option<&str>, body: &str) {
        self.next = delay(self.attempts, status, after, body);
    }

    pub(super) async fn wait(&mut self, line: &Line<'_>) -> Result<bool> {
        let Some(delay) = self.next.take() else { return Ok(false) };
        self.attempts += 1;
        line.status(&format!("Model temporarily unavailable. Retrying in {}s…", delay.as_secs()));
        line.stop.or(async {
            tokio::time::sleep(delay).await;
            Ok(())
        }).await?;
        line.status("Retrying the last request…");
        Ok(true)
    }
}

/// None for a failed connection. Respect numeric Retry-After. If the server
/// requires a long wait or returns an unfamiliar delay, let the user resume.
fn delay(attempts: usize, status: Option<u16>, after: Option<&str>, body: &str) -> Option<Duration> {
    if attempts >= 2 || !matches!(status, None | Some(429 | 502 | 503 | 504)) {
        return None;
    }
    if status == Some(429) && (body.contains("insufficient_quota") || body.contains("billing_hard_limit")) {
        return None;
    }
    let minimum = match after {
        Some(value) => value.trim().parse::<u64>().ok()?,
        None => 0,
    };
    (minimum <= 30).then(|| Duration::from_secs(minimum.max(1 << attempts)))
}

pub(super) fn transient_connection(error: &(dyn std::error::Error + 'static)) -> bool {
    use std::io::ErrorKind::*;
    std::iter::successors(Some(error), |e| e.source()).filter_map(|e| e.downcast_ref::<std::io::Error>())
        .any(|e| matches!(e.kind(), ConnectionRefused | ConnectionAborted | ConnectionReset | TimedOut | NetworkUnreachable | HostUnreachable))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_respects_provider_delay_and_does_not_loop_or_retry_bad_requests() {
        let seconds = |n| Some(Duration::from_secs(n));
        assert_eq!(delay(0, None, None, ""), seconds(1));
        assert_eq!(delay(1, Some(502), None, ""), seconds(2));
        assert_eq!(delay(2, Some(504), None, ""), None);
        assert_eq!(delay(0, Some(429), Some("12"), ""), seconds(12));
        assert_eq!(delay(0, Some(503), Some("180"), ""), None);
        assert_eq!(delay(0, Some(429), Some("unknown"), ""), None);
        assert_eq!(delay(0, Some(429), None, "insufficient_quota"), None);
        for code in [400, 401, 403, 404, 500] {
            assert_eq!(delay(0, Some(code), None, "busy"), None);
        }
    }

    #[tokio::test]
    async fn cancellation_interrupts_the_wait() {
        let state = crate::state::AppState::new(crate::ai::evaluation::empty());
        let line = crate::ai::fake_model::line(&state, "http://localhost", "q");
        let mut retry = Backoff::default();
        retry.schedule(Some(503), Some("30"), "");
        let stop = async {
            tokio::task::yield_now().await;
            state.ai_calls.stop("q");
        };
        let (attempt, _) = tokio::join!(retry.wait(&line), stop);
        assert_eq!(attempt.unwrap_err().0, "Stopped.");
    }
}
