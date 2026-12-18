//! Older mail is downloaded again for its attached files, when the user asked for that: one message
//! at a time, newest first, between the rounds of an account's sync and over its connection.

use std::sync::Arc;
use std::time::{Duration, Instant};

use rusqlite::Connection;

use super::reader::{Reader, TOGETHER};
use crate::db::{self, Db, FileRange, Remote, Turns};
use crate::error::Result;
use crate::imap::{self, Fetched, Session};
use crate::model::FilesProgress;
use crate::settings;
use crate::sync::{in_turns, Notifier};

/// What an account may download again in one day.
pub const DAILY_BYTES: i64 = 500 * 1024 * 1024;
/// How long new mail may wait for the files of older mail.
const ROUND: Duration = Duration::from_secs(60);
const TELL_EVERY: Duration = Duration::from_secs(1);

/// What the user set: for how many days message text is kept, and the dates to read files of.
type Wanted = (i64, Option<FileRange>);

fn wanted(conn: &Connection) -> Result<Wanted> {
    Ok((settings::body_days(conn)?, settings::files_older(conn)?))
}

/// The dates to look at, no further back than message text is kept. None: nothing.
fn range((days, dates): Wanted) -> Option<FileRange> {
    let kept = if days > 0 { crate::now() - days * 86_400 } else { i64::MIN };
    let dates = dates.map(|(from, until)| (from.max(kept), until));
    dates.filter(|(from, until)| from < until)
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn progress<'a>(db: impl Into<Turns<'a>>, reader: &Reader) -> Result<FilesProgress> {
    let db = db.into();
    let (read, total) = match range(db.turn(wanted)?) {
        Some(range) => db::files_progress(db, range)?,
        None => (0, 0),
    };
    let (state, reason) = if read >= total {
        ("idle", None)
    } else if !reader.fetching.lock().unwrap().is_empty() {
        ("reading", None)
    } else if reader.failed() {
        ("paused", Some("Attached files cannot be read on this computer at the moment."))
    } else {
        let reason = match db.turn(|conn| db::stopped_on(conn, &today()))? {
            Some(db::LIMIT_REACHED) => "The limit for today is reached. Reading goes on tomorrow.",
            Some(_) => "The mail server asked to wait. Reading goes on tomorrow.",
            None => "Waiting for the mail server.",
        };
        ("paused", Some(reason))
    };
    Ok(FilesProgress { state, read, total, reason: reason.map(str::to_string) })
}

async fn tell(db: &Db, reader: &Arc<Reader>, notifier: &dyn Notifier) {
    let reader = reader.clone();
    if let Ok(progress) = in_turns(db, move |db| progress(db, &reader)).await {
        notifier.files(progress);
    }
}

/// Marks that an account's older mail is being downloaded, or no longer is.
pub async fn fetching(db: &Db, reader: &Arc<Reader>, notifier: &dyn Notifier, account_id: i64, on: bool) {
    {
        let mut accounts = reader.fetching.lock().unwrap();
        if accounts.contains(&account_id) == on {
            return;
        }
        accounts.retain(|id| *id != account_id);
        if on {
            accounts.push(account_id);
        }
    }
    tell(db, reader, notifier).await;
}

/// Downloads messages for up to a minute. True when there is more to do once the account has
/// looked for new mail. An error means that the connection was lost.
pub async fn fetch_older(db: &Db, session: &mut Session, account_id: i64, reader: &Arc<Reader>, notifier: &dyn Notifier) -> Result<bool> {
    let more = rounds(db, session, account_id, reader, notifier).await;
    if !matches!(more, Ok(true)) {
        fetching(db, reader, notifier, account_id, false).await;
    }
    more
}

async fn rounds(db: &Db, session: &mut Session, account_id: i64, reader: &Arc<Reader>, notifier: &dyn Notifier) -> Result<bool> {
    let started = Instant::now();
    let (mut told, mut pause) = (started, TELL_EVERY);
    let mut selected = String::new();
    let mut ahead = Ahead::default();
    if !ahead.look(db, account_id).await? || (reader.failed() && !reader.starts().await) {
        return Ok(false);
    }
    loop {
        let left = ROUND.saturating_sub(started.elapsed());
        if left.is_zero() || tokio::time::timeout(left, reader.quiet()).await.is_err() {
            return Ok(true);
        }
        if reader.failed() {
            return Ok(false);
        }
        // The settings are looked at again for each message.
        if !ahead.look(db, account_id).await? {
            return Ok(false);
        }
        let Some(message) = ahead.messages.pop() else {
            return Ok(false);
        };
        let id = message.message_id;
        match prepare(db, account_id, id, message.size).await? {
            Attempt::Skip => continue,
            Attempt::Stop => return Ok(false),
            Attempt::Download => {}
        }
        fetching(db, reader, notifier, account_id, true).await;
        match fetch(session, &message, &mut selected).await? {
            Fetched::Message(raw) => reader.offer_download(db, message.message_id, raw, None).await?,
            // Moved or deleted meanwhile: the next look at the folders tells.
            Fetched::Gone => return Ok(true),
            Fetched::Refused(answer) => {
                in_turns(db, move |db| refused(&db::lock(db), account_id, id, &answer)).await?;
                return Ok(false);
            }
        }
        if told.elapsed() >= pause {
            let counting = Instant::now();
            tell(db, reader, notifier).await;
            told = Instant::now();
            // Counting takes longer in a large mailbox, and is done less often there.
            pause = TELL_EVERY.max(counting.elapsed() * 20);
        }
        // Something the user did goes to the server first.
        if in_turns(db, move |db| Ok(!db::due_ops(&db::lock(db), account_id, crate::now())?.is_empty())).await? {
            return Ok(true);
        }
    }
}

enum Attempt { Skip, Stop, Download }

async fn prepare(db: &Db, account: i64, id: i64, size: i64) -> Result<Attempt> {
    in_turns(db, move |db| {
        let conn = db::lock(db);
        // Gone, or read since it was looked up.
        if db::waiting_files(&conn, id)?.is_empty() {
            return Ok(Attempt::Skip);
        }
        if !db::spend(&conn, account, &today(), size, DAILY_BYTES)? {
            return Ok(Attempt::Stop);
        }
        Ok(if db::count_try(&conn, id)? { Attempt::Download } else { Attempt::Skip })
    }).await
}

/// Nothing more is asked of a server that refused, until tomorrow.
fn refused(conn: &Connection, account_id: i64, message_id: i64, answer: &str) -> Result<()> {
    if asks_to_wait(answer) {
        db::forget_try(conn, message_id)?;
    } else {
        // It may refuse this message for ever, and the others must still get their turn.
        db::give_up_files(conn, message_id)?;
    }
    db::stop_for_day(conn, account_id, &today(), db::SERVER_REFUSED)
}

/// The next messages to download, the last one first. They are looked up together, as that goes
/// through many messages.
#[derive(Default)]
struct Ahead {
    wanted: Option<Wanted>,
    messages: Vec<Remote>,
}

impl Ahead {
    /// True when there is a message the user still wants.
    async fn look(&mut self, db: &Db, account_id: i64) -> Result<bool> {
        let wanted = in_turns(db, |db| wanted(&db::lock(db))).await?;
        if self.messages.is_empty() || self.wanted != Some(wanted) {
            let Some(range) = range(wanted) else {
                return Ok(false);
            };
            self.messages = in_turns(db, move |db| db::files_to_fetch(db, account_id, range, &[], TOGETHER)).await?;
            self.messages.reverse();
            self.wanted = Some(wanted);
        }
        Ok(!self.messages.is_empty())
    }
}

async fn fetch(session: &mut Session, message: &Remote, selected: &mut String) -> Result<Fetched> {
    if *selected != message.folder_path {
        match session.select(&message.folder_path).await {
            Ok(_) => selected.clone_from(&message.folder_path),
            // Nothing is wrong with the message when its folder cannot be opened now.
            Err(async_imap::error::Error::No(_) | async_imap::error::Error::Bad(_)) => return Ok(Fetched::Refused("later".into())),
            Err(e) => return Err(e.into()),
        }
    }
    imap::fetch_message(session, message.uid).await
}

/// Whether an answer is about how much was asked for, and not about one message.
fn asks_to_wait(answer: &str) -> bool {
    let answer = answer.to_lowercase();
    ["quota", "throttl", "limit", "exceed", "bandwidth", "too many", "later", "try again", "unavailable"]
        .iter()
        .any(|word| answer.contains(word))
}

fn requested(conn: &Connection, id: i64) -> Result<Option<(i64, Remote)>> {
    if !settings::ai_files_on(conn)? { return Ok(None) }
    let Some(range) = range(wanted(conn)?) else { return Ok(None) };
    let Some((account, message)) = db::pending_pdf(conn, id, range)? else { return Ok(None) };
    if !db::spend(conn, account, &today(), message.size, DAILY_BYTES)? || !db::count_try(conn, id)? {
        return Ok(None);
    }
    Ok(Some((account, message)))
}

/// Give a requested document priority over the rest of the background queue.
/// Use the same limits, server refusal handling and isolated reader as sync.
pub async fn for_report(state: &crate::state::AppState, id: i64) -> Result<bool> {
    if state.files.held().contains(&id) {
        state.files.wait_for_message(id).await;
        return Ok(true);
    }
    let renewals = state.renewals.clone();
    let Some((owner, message)) = state.write(move |conn| {
        Ok(requested(conn, id)?.map(|(account, message)| (crate::sessions::AccountOwner::new(&renewals, account), message)))
    }).await? else { return Ok(false) };
    let account = owner.id;
    let mut session = crate::sessions::take_session(state, account).await?;
    owner.check()?;
    let result = fetch(&mut session, &message, &mut String::new()).await?;
    crate::sessions::return_session(state, account, session).await;
    match result {
        Fetched::Message(raw) => {
            state.files.offer_download(&state.db, id, raw, Some(owner)).await?;
            state.files.wait_for_message(id).await;
            Ok(true)
        }
        Fetched::Refused(answer) => {
            state.write(move |conn| {
                owner.check_message(conn, id)?;
                refused(conn, account, id, &answer)
            }).await?;
            Ok(false)
        }
        Fetched::Gone => Ok(false),
    }
}

#[cfg(test)]
mod requested_tests {
    use super::*;

    #[test]
    fn report_downloads_require_both_permissions_an_in_range_pdf_and_available_budget() {
        let c = crate::store::open_in_memory().unwrap();
        c.execute_batch("INSERT INTO accounts (id,address,display_name,kind) VALUES (1,'a@example.org','A','imap');
            INSERT INTO folders (id,account_id,path,name,role) VALUES (10,1,'INBOX','Inbox','inbox');
            INSERT INTO messages (id,account_id,date,size) VALUES (1,1,1785542400,5000);
            INSERT INTO message_folders (message_id,folder_id,uid) VALUES (1,10,101);
            INSERT INTO attachments (message_id,name,text_status) VALUES (1,'invoice.pdf','waiting');").unwrap();
        assert!(requested(&c, 1).unwrap().is_none());
        db::set_setting(&c, "ai_files", "on").unwrap();
        assert!(requested(&c, 1).unwrap().is_none());
        db::set_setting(&c, "files_older", "on").unwrap();
        db::set_setting(&c, "files_older_from", "2026-10-01").unwrap();
        assert!(requested(&c, 1).unwrap().is_none());
        db::set_setting(&c, "files_older_from", "2026-07-01").unwrap();
        db::set_setting(&c, "ai_files", "off").unwrap();
        assert!(requested(&c, 1).unwrap().is_none());
        db::set_setting(&c, "ai_files", "on").unwrap();
        assert_eq!(requested(&c, 1).unwrap().unwrap().1.uid, 101);
        assert_eq!(db::file_budget(&c, 1, &today()).unwrap().0, 5000);
        db::stop_for_day(&c, 1, &today(), db::LIMIT_REACHED).unwrap();
        assert!(requested(&c, 1).unwrap().is_none());
    }
}

#[cfg(test)]
mod responsiveness {
    use super::*;

    #[tokio::test]
    async fn backfill_yields_before_checking_the_date_range() {
        let state = crate::state::AppState::new(crate::store::open_in_memory().unwrap());
        let mut ahead = Ahead::default();
        let verify = crate::state::AppState::check_background_sql(&state.db);
        assert!(!ahead.look(&state.db, 1).await.unwrap());
        verify();
    }
}
