//! The per-account background task: sync, wait for news, retry after failures, wake-ups.

use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::sync::{watch, Notify};

use crate::error::Result;
use crate::events::Events;
use crate::extract::backfill;
use crate::imap::Session;
use crate::model::*;
use crate::sessions::{account_guard, account_secret, connect_account};
use crate::state::AppState;
use crate::{db, network, settings, sync};

/// Bodies downloaded between two header syncs, so new mail is never far behind.
const BODIES_PER_ROUND: u32 = 400;
/// Waits between attempts after syncs failed in a row; the last is repeated. A wrong password
/// must not be tried thousands of times a day: mail servers count failed sign-ins. It never
/// stops trying, so a computer that was offline gets its mail back without being asked.
pub(crate) const RETRY_DELAYS: [Duration; 4] = [
    Duration::from_secs(30),
    Duration::from_secs(2 * 60),
    Duration::from_secs(10 * 60),
    Duration::from_secs(60 * 60),
];
const IDLE_FOR: Duration = Duration::from_secs(20 * 60);
const POLL_EVERY: Duration = Duration::from_secs(120);
/// How long after a network change failing to connect is expected, and not shown.
const NETWORK_SETTLING: Duration = Duration::from_secs(30);

/// Wait for the server to announce a change in the inbox, a wake-up, or a timeout.
async fn wait_for_news(mut session: Session, wake: &Notify) -> Result<Session> {
    if !session.capabilities().await?.has_str("IDLE") {
        tokio::select! { _ = tokio::time::sleep(POLL_EVERY) => {}, _ = wake.notified() => {} }
        return Ok(session);
    }
    session.select("INBOX").await?;
    let mut handle = session.idle();
    handle.init().await?;
    {
        let (wait, stop) = handle.wait_with_timeout(IDLE_FOR);
        // Silence is normal in IDLE; a network change still ends the wait (network.rs).
        tokio::select! { result = network::idling(wait) => { result?; }, _ = wake.notified() => {} }
        drop(stop);
    }
    Ok(handle.done().await?)
}

/// One connection's worth of syncing. Returns only on error. A pass that reaches the end
/// clears the count of failures, so the next one starts the waits again.
async fn sync_loop(
    app: &AppHandle,
    account_id: i64,
    wake: &Notify,
    failures: &mut u32,
) -> Result<()> {
    let state = app.state::<AppState>();
    let notifier = Events::new(app);
    let mut session = connect_account(&state, account_id).await?;
    loop {
        let more_ops = sync::run_before_headers(&state.db, &mut session, account_id).await?;
        sync::sync_headers(&state.db, &mut session, account_id, &notifier).await?;
        // Which server's sender checks to believe is learned from the mailbox as a whole.
        if state.write_in_turns(move |db| db::learn_auth_server(db, account_id)).await? {
            sync::Notifier::changed(&notifier, account_id);
        }
        // "Keep message text for": 0 means everything, otherwise a number of days.
        let days = state.read(settings::body_days).await?;
        let not_older_than = if days > 0 {
            crate::now() - days * 86_400
        } else {
            0
        };
        let left = sync::sync_bodies(
            &state.db,
            &mut session,
            account_id,
            BODIES_PER_ROUND,
            not_older_than,
            &notifier,
        )
        .await?;
        *failures = 0;
        if more_ops || left > 0 {
            continue;
        }
        // Once per pass that reaches the end, not on every round of message text.
        sync_categories(&state, account_id, &notifier).await;
        idle(&notifier, account_id);
        // Older mail is downloaded again for its files, if the user asked for that.
        if backfill::fetch_older(&state.db, &mut session, account_id, &state.files, &notifier).await? {
            continue;
        }
        session = wait_for_news(session, wake).await?;
    }
}

/// A POP3 account: a round now, then one every few minutes or when woken. Returns only on error.
async fn pop3_loop(
    app: &AppHandle,
    account_id: i64,
    wake: &Notify,
    failures: &mut u32,
) -> Result<()> {
    let state = app.state::<AppState>();
    let notifier = Events::new(app);
    loop {
        let (_, settings, secret) = account_secret(&state, account_id).await?;
        let (Some(server), Secret::Password(password)) = (&settings.pop3, &secret) else {
            return Err("This account has no POP3 server.".into());
        };
        let pop = crate::pop3_sync::connect(server, password).await?;
        crate::pop3_sync::sync_round(&state.db, pop, account_id, settings.delete_from_server, &notifier).await?;
        if state.write_in_turns(move |db| db::learn_auth_server(db, account_id)).await? {
            sync::Notifier::changed(&notifier, account_id);
        }
        *failures = 0;
        idle(&notifier, account_id);
        let files = async {
            if let Err(e) = state.files.read_kept(&state.db, account_id).await {
                eprintln!("The attached files of kept mail were not read: {}", e.0);
            }
            std::future::pending::<()>().await
        };
        tokio::select! { _ = tokio::time::sleep(POLL_EVERY) => {}, _ = wake.notified() => {}, _ = files => {} }
    }
}

fn idle(notifier: &Events, account_id: i64) {
    sync::Notifier::progress(
        notifier,
        Progress {
            account_id,
            phase: "idle".into(),
            sign_in_generation: None,
            done: 0,
            total: 0,
            message: String::new(),
        },
    );
}

/// Outlook keeps categories where IMAP cannot see them: exchange them over Graph. Mail goes
/// on syncing when that fails, as it does for an account added before HankoMail asked for
/// Graph, until its user signs in again.
async fn sync_categories(state: &AppState, account_id: i64, notifier: &Events) {
    let outlook = state
        .read(move |conn| db::account_settings(conn, account_id))
        .await
        .is_ok_and(|(_, s)| s.provider() == Some(Provider::Microsoft));
    if !outlook {
        return;
    }
    match crate::graph::sync_account(state, account_id).await {
        Ok(true) => sync::Notifier::changed(notifier, account_id),
        Ok(false) => {}
        Err(e) => eprintln!("Outlook categories were not synced: {}", e.0),
    }
}

/// How long to wait after that many failed syncs in a row.
fn retry_delay(failures: u32) -> Duration {
    RETRY_DELAYS[(failures.saturating_sub(1) as usize).min(RETRY_DELAYS.len() - 1)]
}

/// Have an account try again now, even while it waits after a failed sync.
pub(crate) fn retry_now(state: &AppState, account_id: i64) {
    // Asked of an account that is working, this is kept and shortens the wait after its
    // next failure: one early attempt, which does no harm.
    if let Some(retry) = state.retries.lock().unwrap().get(&account_id) {
        retry.notify_one();
    }
    wake_account(state, account_id);
}

tokio::task_local! {
    // A blocking database job can outlive the async worker that started it.
    // Its copy of the receiver keeps removal waiting until the job finishes.
    pub(crate) static ACTIVE_SYNC: watch::Receiver<()>;
}

fn account_worker<F: std::future::Future<Output = ()>>(
    state: &AppState, account_id: i64, run: impl FnOnce(Arc<Notify>, Arc<Notify>) -> F,
) -> impl std::future::Future<Output = ()> {
    let wake = Arc::new(Notify::new());
    let retry = Arc::new(Notify::new());
    state.wakers.lock().unwrap().insert(account_id, wake.clone());
    state.retries.lock().unwrap().insert(account_id, retry.clone());
    let (stop, mut stopped) = watch::channel(());
    state.sync_stops.lock().unwrap().insert(account_id, stop);
    ACTIVE_SYNC.scope(stopped.clone(), async move {
        tokio::select! {
            biased;
            _ = stopped.changed() => {}
            _ = run(wake, retry) => {}
        }
    })
}

/// Dropping the active connection also ends IDLE, polling and retry waits.
/// Do not interrupt a keyring save or let a pending write reach a replacement account.
pub(crate) async fn stop_account(state: &AppState, id: i64) {
    let _saving = state.credentials.lock().await;
    state.wakers.lock().unwrap().remove(&id);
    state.retries.lock().unwrap().remove(&id);
    let stop = state.sync_stops.lock().unwrap().remove(&id);
    if let Some(stop) = stop {
        let _ = stop.send(());
        stop.closed().await;
    }
}

pub(crate) fn spawn_account(app: AppHandle, account_id: i64) {
    let handle = app.clone();
    let state = handle.state::<AppState>();
    let task = account_worker(&state, account_id, move |wake, retry| async move {
        let state = app.state::<AppState>();
        let check_account = account_guard(&state, account_id);
        let mut failures = 0u32;
        loop {
            if check_account().is_err() || !state.read(move |conn| db::account_exists(conn, account_id)).await.unwrap_or(false) {
                return; // the account was removed
            }
            let opened = network::generation();
            let sign_in = state.sign_in_generation(account_id);
            let pop3 = state
                .read(move |conn| db::account_settings(conn, account_id))
                .await
                .is_ok_and(|(_, s)| s.pop3.is_some());
            let ended = if pop3 {
                pop3_loop(&app, account_id, &wake, &mut failures).await
            } else {
                sync_loop(&app, account_id, &wake, &mut failures).await
            };
            if let Err(e) = ended {
                if check_account().is_err() { return; }
                backfill::fetching(&state.db, &state.files, &Events::new(&app), account_id, false).await;
                // Discard failures from a superseded connection or browser sign-in.
                if network::generation() != opened || state.sign_in_generation(account_id) != sign_in {
                    failures = 0;
                    continue;
                }
                failures += 1;
                // Right after a change the network may not be back yet. That is no news to show.
                if !network::changed_within(NETWORK_SETTLING) {
                    Events::new(&app).sync_progress(Progress {
                        account_id,
                        phase: "error".into(),
                        sign_in_generation: Some(sign_in),
                        done: 0,
                        total: 0,
                        message: e.0,
                    });
                }
                // Queued work wakes `wake`, not `retry`, so a saved draft does not shorten the wait.
                // A network change does: the failures before it say nothing about the new one.
                tokio::select! {
                    _ = tokio::time::sleep(retry_delay(failures)) => {}
                    _ = retry.notified() => failures = 0,
                    _ = network::next_change() => failures = 0,
                }
            }
        }
    });
    tauri::async_runtime::spawn(task);
}

pub(crate) fn wake_account(state: &AppState, account_id: i64) {
    if let Some(wake) = state.wakers.lock().unwrap().get(&account_id) {
        wake.notify_one();
    }
}

/// Wake an account's background task once the undo window has passed, so queued moves go out.
pub(crate) fn wake_later(app: &AppHandle, account_ids: Vec<i64>, after: Duration) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(after).await;
        let state = app.state::<AppState>();
        for id in account_ids {
            if let Some(wake) = state.wakers.lock().unwrap().get(&id) {
                wake.notify_one();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::retry_delay;
    use std::time::Duration;

    #[tokio::test]
    async fn removal_stops_an_idle_worker_before_it_can_run_another_round() {
        let state = super::AppState::new(crate::store::open_in_memory().unwrap());
        let (ready, idle) = tokio::sync::oneshot::channel();
        let task = super::account_worker(&state, 1, |wake, _| async move {
            ready.send(()).unwrap();
            wake.notified().await;
            panic!("a removed account started another sync round");
        });
        let worker = tokio::spawn(task);
        idle.await.unwrap();
        super::stop_account(&state, 1).await;
        worker.await.unwrap();
    }

    #[tokio::test]
    async fn removal_waits_for_an_in_flight_sync_write_before_reusing_the_id() {
        let state = super::AppState::new(crate::store::open_in_memory().unwrap());
        let db = state.db.clone();
        let (started, writing) = tokio::sync::oneshot::channel();
        let (release, wait) = std::sync::mpsc::channel();
        let mut worker = tokio::spawn(super::account_worker(&state, 1, |_, _| async move {
            crate::sync::in_turns(&db, move |_| {
                started.send(()).unwrap();
                wait.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok(())
            }).await.unwrap();
            panic!("an old worker resumed after account removal");
        }));
        writing.await.unwrap();
        let stop = super::stop_account(&state, 1);
        tokio::pin!(stop);
        tokio::select! {
            biased;
            _ = &mut stop => panic!("account ID was released before the write finished"),
            done = &mut worker => done.unwrap(),
        }
        release.send(()).unwrap();
        stop.await;
    }

    #[test]
    fn failed_syncs_wait_longer_each_time() {
        assert_eq!(retry_delay(1), Duration::from_secs(30));
        assert_eq!(retry_delay(2), Duration::from_secs(2 * 60));
        assert_eq!(retry_delay(3), Duration::from_secs(10 * 60));
        assert_eq!(retry_delay(4), Duration::from_secs(60 * 60));
        assert_eq!(
            retry_delay(9),
            Duration::from_secs(60 * 60),
            "the longest wait is repeated"
        );
    }
    #[test]
    fn the_first_failure_waits_the_shortest_time_and_zero_counts_as_the_first() {
        // Every step, pinned: changing any one value fails here.
        let expected = [30, 2 * 60, 10 * 60, 60 * 60];
        assert_eq!(crate::RETRY_DELAYS.len(), expected.len());
        assert_eq!(retry_delay(0), Duration::from_secs(expected[0]));
        for (i, secs) in expected.iter().enumerate() {
            assert_eq!(
                retry_delay(i as u32 + 1),
                Duration::from_secs(*secs),
                "failure {}",
                i + 1
            );
        }
        assert_eq!(
            retry_delay(expected.len() as u32 + 1),
            Duration::from_secs(60 * 60)
        );
        assert_eq!(retry_delay(u32::MAX), Duration::from_secs(60 * 60));
    }
}
