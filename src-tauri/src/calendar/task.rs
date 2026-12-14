//! The calendar task: one per account with Calendar on. It refreshes at once, then every 10
//! minutes, when woken (`Runtime::wake`) and when the network changes, and waits longer after
//! each failure in a row, as the mail task does. It ends once Calendar is off or the account is
//! gone, and drops the calendar's token then.

use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::sync::Notify;

use super::sync::{self, Refreshed};
use super::Runtime;
use crate::events::Events;
use crate::state::AppState;
use crate::sync_loop::RETRY_DELAYS;
use crate::{db, network};

const REFRESH_EVERY: Duration = Duration::from_secs(10 * 60);

/// How long to wait after that many failed refreshes in a row: the mail task's waits.
fn retry_delay(failures: u32) -> Duration {
    RETRY_DELAYS[(failures.saturating_sub(1) as usize).min(RETRY_DELAYS.len() - 1)]
}

/// Start the account's calendar task, or wake the one already running.
pub(crate) fn spawn(app: &AppHandle, account_id: i64) {
    let wake = {
        let runtime = app.state::<Runtime>();
        let mut wakers = runtime.wakers.lock().unwrap();
        if let Some(running) = wakers.get(&account_id) {
            running.notify_one();
            return;
        }
        let wake = Arc::new(Notify::new());
        wakers.insert(account_id, wake.clone());
        wake
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move { run(app, account_id, wake).await });
}

async fn run(app: AppHandle, account_id: i64, wake: Arc<Notify>) {
    let mut failures = 0u32;
    loop {
        let opened = network::generation();
        let (state, runtime) = (app.state::<AppState>(), app.state::<Runtime>());
        let failed = match sync::refresh(&state, &runtime, account_id, sync::live, crate::now()).await {
            Ok(Refreshed::Gone) if ended(&runtime, &state, account_id, &wake) => return,
            Ok(Refreshed::Gone) => continue,
            Ok(Refreshed::Done { changed, failed, status }) => {
                let events = Events::new(&app);
                if changed {
                    events.calendar_changed(account_id);
                }
                events.calendar_status(&status);
                failed
            }
            // The database could not be read: nothing to store the error in either.
            Err(_) => true,
        };
        let wait = if !failed {
            failures = 0;
            REFRESH_EVERY
        } else if network::generation() != opened {
            // The network changed under this round: try again at once.
            failures = 0;
            continue;
        } else {
            failures += 1;
            retry_delay(failures)
        };
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = wake.notified() => failures = 0,
            _ = network::next_change() => failures = 0,
        }
    }
}

/// Whether the task ends: Calendar is still off for the account (checked under the wakers
/// lock, so a connect meanwhile either finds this task or starts a new one). Its waker and its
/// calendar token go.
fn ended(runtime: &Runtime, state: &AppState, account_id: i64, wake: &Arc<Notify>) -> bool {
    let mut wakers = runtime.wakers.lock().unwrap();
    if !matches!(db::calendar_account(&state.conn(), account_id), Ok(None)) {
        return false;
    }
    if wakers.get(&account_id).is_some_and(|w| Arc::ptr_eq(w, wake)) {
        wakers.remove(&account_id);
    }
    runtime.tokens.lock().unwrap().remove(&account_id);
    true
}

/// The accounts with Calendar on that have no task.
/// The accounts with Calendar on that have no task (one asked for, or all): a task that could
/// not start, such as when the database could not be read at startup, starts on a refresh.
pub(crate) fn without_task(state: &AppState, runtime: &Runtime, account_id: Option<i64>) -> Vec<i64> {
    let on = db::calendar_accounts(&state.conn()).unwrap_or_default();
    let wakers = runtime.wakers.lock().unwrap();
    on.into_iter()
        .map(|a| a.account_id)
        .filter(|id| account_id.is_none_or(|wanted| wanted == *id) && !wakers.contains_key(id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_retry_waits_match_the_mail_loop() {
        // RETRY_DELAYS[min(N - 1, 3)] after N failures in a row; none counts as the first.
        assert_eq!(retry_delay(0), RETRY_DELAYS[0]);
        for failures in 1..=4u32 {
            assert_eq!(retry_delay(failures), RETRY_DELAYS[failures as usize - 1], "{failures}");
        }
        assert_eq!(retry_delay(5), RETRY_DELAYS[3]);
        assert_eq!(retry_delay(u32::MAX), RETRY_DELAYS[3]);
        let seconds: Vec<u64> = (1..=5).map(|n| retry_delay(n).as_secs()).collect();
        assert_eq!(seconds, [30, 120, 600, 3600, 3600]);
    }

    fn state() -> AppState {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'sam@example.test', 'gmail')", []).unwrap();
        AppState {
            db: Arc::new(std::sync::Mutex::new(conn)),
            interactive: Default::default(),
            wakers: Default::default(),
            retries: Default::default(),
            outbox_wake: Default::default(),
            tray: Default::default(),
            update: Default::default(),
            tokens: Default::default(),
            graph_tokens: Default::default(),
            sign_ins: Default::default(),
            renewals: Default::default(),
            credentials: Default::default(),
        }
    }

    #[test]
    fn a_task_ends_only_once_calendar_is_off_and_takes_its_token() {
        let (state, runtime) = (state(), Runtime::default());
        let wake = Arc::new(Notify::new());
        runtime.wakers.lock().unwrap().insert(1, wake.clone());
        runtime.tokens.lock().unwrap().insert(1, ("calendar-access".into(), i64::MAX));
        state.tokens.lock().unwrap().insert(1, ("mail-access".into(), i64::MAX));
        db::enable_calendar(&state.conn(), 1, crate::model::CalendarSource::Google, None).unwrap();
        assert!(!ended(&runtime, &state, 1, &wake), "Calendar came back on: the task goes on");
        assert!(runtime.wakers.lock().unwrap().contains_key(&1));
        assert!(runtime.tokens.lock().unwrap().contains_key(&1));

        crate::calendar::connect::disconnect(&state, &runtime, 1).unwrap();
        // Another task's waker is not this task's to remove.
        let other = Arc::new(Notify::new());
        assert!(ended(&runtime, &state, 1, &other));
        assert!(runtime.wakers.lock().unwrap().contains_key(&1));
        runtime.tokens.lock().unwrap().insert(1, ("calendar-access".into(), i64::MAX));
        assert!(ended(&runtime, &state, 1, &wake));
        assert!(runtime.wakers.lock().unwrap().is_empty());
        assert!(runtime.tokens.lock().unwrap().is_empty());
        assert_eq!(state.tokens.lock().unwrap()[&1].0, "mail-access");
    }

    #[test]
    fn refresh_finds_accounts_with_calendar_on_and_no_task() {
        let (state, runtime) = (state(), Runtime::default());
        state.conn().execute("INSERT INTO accounts (id, address, kind) VALUES (2, 'kim@example.test', 'gmail')", []).unwrap();
        state.conn().execute("INSERT INTO accounts (id, address, kind) VALUES (3, 'pat@example.test', 'gmail')", []).unwrap();
        for id in [1, 2] {
            db::enable_calendar(&state.conn(), id, crate::model::CalendarSource::Google, None).unwrap();
        }
        runtime.wakers.lock().unwrap().insert(1, Arc::new(Notify::new()));
        assert_eq!(without_task(&state, &runtime, None), [2]);
        assert_eq!(without_task(&state, &runtime, Some(2)), [2]);
        assert!(without_task(&state, &runtime, Some(1)).is_empty(), "running");
        assert!(without_task(&state, &runtime, Some(3)).is_empty(), "Calendar off");
    }

    #[tokio::test]
    async fn disconnect_and_refresh_wake_the_task() {
        let (state, runtime) = (state(), Runtime::default());
        let (one, two) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        runtime.wakers.lock().unwrap().extend([(1, one.clone()), (2, two.clone())]);
        let woken = |n: &Arc<Notify>| {
            let n = n.clone();
            async move { tokio::time::timeout(Duration::from_millis(50), n.notified()).await.is_ok() }
        };
        runtime.wake(Some(2));
        assert!(!woken(&one).await && woken(&two).await);
        runtime.wake(None);
        assert!(woken(&one).await && woken(&two).await);
        db::enable_calendar(&state.conn(), 1, crate::model::CalendarSource::Google, None).unwrap();
        crate::calendar::connect::disconnect(&state, &runtime, 1).unwrap();
        assert!(woken(&one).await && !woken(&two).await);
    }
}
