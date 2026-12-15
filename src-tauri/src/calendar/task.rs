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
        // When the last sleep began, by the wall clock, and how long it was.
        let mut slept: Option<(i64, Duration)> = None;
        loop {
            let now = crate::now();
            let late = reminders::LATE + slept.map_or(0, |(from, wait)| look_back(from, now, wait));
            let read = app.state::<AppState>().read(move |conn| reminder_rows(conn, now, late)).await;
            let (notices, sleep) = due_from(read, now, late, &mut shown, &reminders::local_midnight);
            let events = Events::new(&app);
            for notice in notices {
                events.calendar_reminder(&notice.title, &notice.body);
            }
            let runtime = app.state::<Runtime>();
            let wait = reminder_wait(sleep);
            slept = Some((crate::now(), wait));
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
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

/// How many seconds later than a minute a reminder may still show after a sleep of `wait` that
/// began at `from` (wall clock). When the wall clock ran on well past the sleep, the computer
/// slept meanwhile, and the task's own sleep went on for up to `wait` after it woke: a reminder
/// due in the minute before it woke is shown, one due longer before is not.
fn look_back(from: i64, now: i64, wait: Duration) -> i64 {
    let wait = wait.as_secs() as i64;
    if now - from > wait + 2 { wait } else { 0 }
}

/// The cached reminders at `now` that are at most `late` seconds late, and the "notify_details"
/// setting.
fn reminder_rows(conn: &rusqlite::Connection, now: i64, late: i64) -> Result<(Vec<db::ReminderRow>, bool)> {
    // The rows start a minute before the time asked at most: ask that much earlier.
    let rows = db::reminder_rows(conn, now - (late - reminders::LATE))?;
    Ok((rows, settings::notify_details_on(conn)?))
}

/// The reminders due at `now` from what `reminder_rows` read, and how many seconds to sleep.
/// A database that cannot be read shows none and tries again in a minute.
fn due_from(read: Result<(Vec<db::ReminderRow>, bool)>, now: i64, late: i64, shown: &mut Shown, midnight: &dyn Fn(chrono::NaiveDate) -> Option<i64>) -> (Vec<Notice>, u64) {
    let Ok((rows, details)) = read else {
        return (Vec::new(), 60);
    };
    reminders::due_within(&rows, now, late, details, shown, midnight)
}

/// Start a task for each account with Calendar on. A database that cannot be read at startup is
/// read again after a wait, the longer the more often it failed.
pub(crate) fn spawn_all(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut failures = 0;
        loop {
            match starting(app.state::<AppState>().read(db::calendar_accounts).await, &mut failures) {
                Ok(ids) => return ids.into_iter().for_each(|id| spawn(&app, id)),
                Err(wait) => tokio::time::sleep(wait).await,
            }
        }
    });
}

/// The accounts to start a task for from the startup read, or how long to wait before reading
/// again. The failure is said on the console, without the data.
fn starting(read: Result<Vec<crate::model::CalendarAccount>>, failures: &mut u32) -> std::result::Result<Vec<i64>, Duration> {
    match read {
        Ok(on) => Ok(on.into_iter().map(|a| a.account_id).collect()),
        Err(e) => {
            *failures += 1;
            eprintln!("The calendars could not be started: {}", e.0);
            Err(retry_delay(*failures))
        }
    }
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
        reminders_due_within(state, now, reminders::LATE, shown, midnight)
    }

    fn reminders_due_within(state: &AppState, now: i64, late: i64, shown: &mut Shown, midnight: &dyn Fn(chrono::NaiveDate) -> Option<i64>) -> (Vec<Notice>, u64) {
        let read = reminder_rows(&state.conn(), now, late);
        due_from(read, now, late, shown, midnight)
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

    #[test]
    fn a_reminder_due_just_before_the_computer_woke_still_shows() {
        const START: i64 = 1_801_443_600;
        let state = state();
        db::enable_calendar(&state.conn(), 1, crate::model::CalendarSource::Google, None).unwrap();
        state
            .conn()
            .execute_batch(
                "INSERT INTO calendars (id, account_id, remote_id, name) VALUES (7, 1, 'c', 'Home');
                 INSERT INTO events (calendar_id, remote_id, instance_key, title, start_utc, end_utc, reminder_minutes)
                   VALUES (7, 'r', 'k1', 'Made-up call', 1801443600, 1801447200, 0);",
            )
            .unwrap();
        let utc = |d: chrono::NaiveDate| Some(d.and_hms_opt(0, 0, 0)?.and_utc().timestamp());
        // The task went to sleep for a minute, an hour before the call; the computer slept at
        // once and woke 30 seconds after the call began; the task's minute ran out 59 seconds later.
        let (from, wait) = (START - 3600, Duration::from_secs(60));
        let now = START + 30 + 59;
        assert!(reminders_due(&state, now, &mut Shown::default(), &utc).0.is_empty(), "a minute late at most");
        let late = reminders::LATE + look_back(from, now, wait);
        let (notices, _) = reminders_due_within(&state, now, late, &mut Shown::default(), &utc);
        assert_eq!(notices, [Notice { title: "Made-up call".into(), body: "Starts now".into() }]);
        // A reminder due long before the computer woke is still dropped.
        assert!(reminders_due_within(&state, START + 3600, late, &mut Shown::default(), &utc).0.is_empty());
    }

    #[test]
    fn the_look_back_grows_only_when_the_wall_clock_ran_past_the_sleep() {
        let wait = Duration::from_secs(60);
        assert_eq!(look_back(1_000, 1_060, wait), 0, "slept as asked");
        assert_eq!(look_back(1_000, 1_062, wait), 0, "a second or two late is no jump");
        assert_eq!(look_back(1_000, 1_020, wait), 0, "woken early");
        assert_eq!(look_back(1_000, 1_000 + 3600, wait), 60);
        assert_eq!(look_back(1_000, 1_000 + 3600, Duration::from_secs(5)), 5, "the sleep's length, not the gap's");
    }

    #[test]
    fn the_startup_read_is_tried_again_after_a_wait() {
        let mut failures = 0;
        let broken = || Err(crate::error::Error("The database could not be read.".into()));
        assert_eq!(starting(broken(), &mut failures), Err(RETRY_DELAYS[0]));
        assert_eq!(starting(broken(), &mut failures), Err(RETRY_DELAYS[1]));
        let on = crate::model::CalendarAccount {
            account_id: 4,
            source: crate::model::CalendarSource::Google,
            server: None,
            last_synced: None,
            error: None,
            reconnect: false,
            reminders: true,
        };
        assert_eq!(starting(Ok(vec![on]), &mut failures), Ok(vec![4]));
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
