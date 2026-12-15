//! The calendar task: one per account with Calendar on. It refreshes at once, then every 10
//! minutes, when woken (`Runtime::wake`) and when the network changes, and waits longer after
//! each failure in a row, as the mail task does. It ends once Calendar is off or the account is
//! gone, and drops the calendar's token then.
//!
//! The reminder task, one for the app, shows the desktop reminders `reminders.rs` picks from
//! the cache. It sleeps until the next one may be due, a minute at most, and wakes when
//! calendars or their events changed. It reads only this computer's cache.

use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::sync::Notify;

use super::reminders::{self, Notice, Shown};
use super::sync::{self, Refreshed};
use super::Runtime;
use crate::events::Events;
use crate::state::AppState;
use crate::sync_loop::RETRY_DELAYS;
use crate::error::Result;
use crate::{db, network, settings};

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
            Ok(Refreshed::Gone) if ended(&app, account_id, &wake).await => return,
            Ok(Refreshed::Gone) => continue,
            Ok(Refreshed::Done { changed, failed, status }) => {
                let events = Events::new(&app);
                if changed {
                    events.calendar_changed(account_id);
                    runtime.reminders_wake.notify_one();
                }
                events.calendar_status(&status);
                failed
            }
            // The database could not be read: nothing to store the error in either.
            Err(_) => true,
        };
        let Some(wait) = next_wait(failed, network::generation() != opened, &mut failures) else {
            continue;
        };
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = wake.notified() => failures = 0,
            _ = network::next_change() => failures = 0,
        }
    }
}

/// How long to wait after a round, counting `failures` in a row; None: try again at once, as
/// when the network changed under a failed round.
fn next_wait(failed: bool, network_changed: bool, failures: &mut u32) -> Option<Duration> {
    if !failed {
        *failures = 0;
        Some(REFRESH_EVERY)
    } else if network_changed {
        *failures = 0;
        None
    } else {
        *failures += 1;
        Some(retry_delay(*failures))
    }
}

/// Whether the task ends: Calendar is still off for the account (checked under the wakers
/// lock, so a connect meanwhile either finds this task or starts a new one). Its waker and its
/// calendar token go.
async fn ended(app: &AppHandle, account_id: i64, wake: &Arc<Notify>) -> bool {
    let (handle, wake) = (app.clone(), wake.clone());
    let state = app.state::<AppState>();
    let ending = state.read(move |conn| Ok(end_if_off(&handle.state::<Runtime>(), conn, account_id, &wake)));
    ending.await.unwrap_or(false)
}

/// `ended` on a connection the caller holds.
fn end_if_off(runtime: &Runtime, conn: &rusqlite::Connection, account_id: i64, wake: &Arc<Notify>) -> bool {
    let mut wakers = runtime.wakers.lock().unwrap();
    if !matches!(db::calendar_account(conn, account_id), Ok(None)) {
        return false;
    }
    if wakers.get(&account_id).is_some_and(|w| Arc::ptr_eq(w, wake)) {
        wakers.remove(&account_id);
    }
    runtime.tokens.lock().unwrap().remove(&account_id);
    true
}

/// Start the reminder task.
pub(crate) fn spawn_reminders(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut shown = Shown::default();
        loop {
            let now = crate::now();
            let read = app.state::<AppState>().read(move |conn| reminder_rows(conn, now)).await;
            let (notices, sleep) = due_from(read, now, &mut shown, &reminders::local_midnight);
            let events = Events::new(&app);
            for notice in notices {
                events.calendar_reminder(&notice.title, &notice.body);
            }
            let runtime = app.state::<Runtime>();
            tokio::select! {
                _ = tokio::time::sleep(reminder_wait(sleep)) => {}
                _ = runtime.reminders_wake.notified() => {}
            }
        }
    });
}

/// How long the reminder task sleeps when the next reminder is `next` seconds away: a minute at
/// most, because its sleep stops while the computer sleeps, and a reminder due just after waking
/// would otherwise be dropped as late.
fn reminder_wait(next: u64) -> Duration {
    Duration::from_secs(next.clamp(1, 60))
}

/// The cached reminders at `now`, and the "notify_details" setting.
fn reminder_rows(conn: &rusqlite::Connection, now: i64) -> Result<(Vec<db::ReminderRow>, bool)> {
    Ok((db::reminder_rows(conn, now)?, settings::notify_details_on(conn)?))
}

/// The reminders due at `now` from what `reminder_rows` read, and how many seconds to sleep.
/// A database that cannot be read shows none and tries again in a minute.
fn due_from(read: Result<(Vec<db::ReminderRow>, bool)>, now: i64, shown: &mut Shown, midnight: &dyn Fn(chrono::NaiveDate) -> Option<i64>) -> (Vec<Notice>, u64) {
    let Ok((rows, details)) = read else {
        return (Vec::new(), 60);
    };
    reminders::due(&rows, now, details, shown, midnight)
}

/// The accounts with Calendar on that have no task (one asked for, or all): a task that could
/// not start, such as when the database could not be read at startup, starts on a refresh.
pub(crate) async fn without_task(state: &AppState, runtime: &Runtime, account_id: Option<i64>) -> Vec<i64> {
    let on = state.read(db::calendar_accounts).await.unwrap_or_default();
    lacking(on, runtime, account_id)
}

/// Those of `on` that have no task.
fn lacking(on: Vec<crate::model::CalendarAccount>, runtime: &Runtime, account_id: Option<i64>) -> Vec<i64> {
    let wakers = runtime.wakers.lock().unwrap();
    on.into_iter()
        .map(|a| a.account_id)
        .filter(|id| account_id.is_none_or(|wanted| wanted == *id) && !wakers.contains_key(id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ended`, `reminders_due` and `without_task` on the test's own connection.
    fn ended(runtime: &Runtime, state: &AppState, account_id: i64, wake: &Arc<Notify>) -> bool {
        end_if_off(runtime, &state.conn(), account_id, wake)
    }

    fn reminders_due(state: &AppState, now: i64, shown: &mut Shown, midnight: &dyn Fn(chrono::NaiveDate) -> Option<i64>) -> (Vec<Notice>, u64) {
        let read = reminder_rows(&state.conn(), now);
        due_from(read, now, shown, midnight)
    }

    fn without_task(state: &AppState, runtime: &Runtime, account_id: Option<i64>) -> Vec<i64> {
        lacking(db::calendar_accounts(&state.conn()).unwrap_or_default(), runtime, account_id)
    }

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

    #[test]
    fn a_failed_round_waits_longer_each_time_and_a_good_one_or_a_network_change_starts_over() {
        let mut failures = 0;
        let waits: Vec<_> = (0..5).map(|_| next_wait(true, false, &mut failures).unwrap().as_secs()).collect();
        assert_eq!(waits, [30, 120, 600, 3600, 3600]);
        assert_eq!(next_wait(true, true, &mut failures), None, "the network changed: at once");
        assert_eq!(failures, 0);
        assert_eq!(next_wait(true, false, &mut failures), Some(RETRY_DELAYS[0]));
        assert_eq!(next_wait(false, true, &mut failures), Some(REFRESH_EVERY));
        assert_eq!(failures, 0);
        assert_eq!(next_wait(false, false, &mut failures), Some(Duration::from_secs(600)));
    }

    fn state() -> AppState {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'sam@example.test', 'gmail')", []).unwrap();
        AppState::new(conn)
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

    #[test]
    fn reminders_come_from_the_cache_under_the_details_setting() {
        const FEB: i64 = 1_801_440_000;
        let state = state();
        db::enable_calendar(&state.conn(), 1, crate::model::CalendarSource::Google, None).unwrap();
        state
            .conn()
            .execute_batch(
                "INSERT INTO calendars (id, account_id, remote_id, name) VALUES (7, 1, 'c', 'Home');
                 INSERT INTO events (calendar_id, remote_id, instance_key, title, start_utc, end_utc, reminder_minutes)
                   VALUES (7, 'r', 'k1', 'Made-up review', 1801443600, 1801447200, 10),
                          (7, 'r', 'k2', 'Made-up review', 1801447200, 1801450800, 10);",
            )
            .unwrap();
        let utc = |d: chrono::NaiveDate| Some(d.and_hms_opt(0, 0, 0)?.and_utc().timestamp());
        let mut shown = Shown::default();
        let (notices, sleep) = reminders_due(&state, FEB + 3000, &mut shown, &utc);
        assert_eq!(notices, [Notice { title: "Made-up review".into(), body: "Starts in 10 minutes".into() }]);
        assert_eq!(sleep, 900, "the next is an hour away");
        assert!(reminders_due(&state, FEB + 3000, &mut shown, &utc).0.is_empty(), "once");
        db::set_setting(&state.conn(), "notify_details", "off").unwrap();
        let (notices, _) = reminders_due(&state, FEB + 6600, &mut shown, &utc);
        assert_eq!(notices[0].title, "Event");
        assert!(!settings::notify_details_on(&state.conn()).unwrap());
        db::set_setting(&state.conn(), "notify_details", "on").unwrap();
        assert!(settings::notify_details_on(&state.conn()).unwrap());
    }

    #[test]
    fn the_reminder_task_never_sleeps_more_than_a_minute() {
        // Its sleep stops while the computer sleeps: a minute at most keeps a reminder due just
        // after waking from being dropped as late.
        for next in [1, 59, 60, 61, 900, 4 * 3600, u64::MAX] {
            let wait = reminder_wait(next);
            assert!(wait <= Duration::from_secs(60) && wait >= Duration::from_secs(1), "{next}");
        }
        assert_eq!(reminder_wait(30), Duration::from_secs(30), "a nearer reminder is waited for");
        assert_eq!(reminder_wait(0), Duration::from_secs(1));
        // The next reminder hours away: still a minute.
        let state = state();
        db::enable_calendar(&state.conn(), 1, crate::model::CalendarSource::Google, None).unwrap();
        state
            .conn()
            .execute_batch(
                "INSERT INTO calendars (id, account_id, remote_id, name) VALUES (7, 1, 'c', 'Home');
                 INSERT INTO events (calendar_id, remote_id, instance_key, title, start_utc, end_utc, reminder_minutes)
                   VALUES (7, 'r', 'k1', 'Made-up review', 1801443600, 1801447200, 10);",
            )
            .unwrap();
        let utc = |d: chrono::NaiveDate| Some(d.and_hms_opt(0, 0, 0)?.and_utc().timestamp());
        let (_, next) = reminders_due(&state, 1_801_443_600 - 5 * 3600, &mut Shown::default(), &utc);
        assert_eq!(reminder_wait(next), Duration::from_secs(60));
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
