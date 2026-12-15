//! Long work on the database, taken in turns: the one connection is given back after each of
//! them, so that opening a message or storing new mail never waits for the whole of it.

use std::sync::MutexGuard;
use std::time::Duration;

use rusqlite::Connection;

use super::{lock, Db};
use crate::error::Result;

/// How many row ids one turn of a query covers.
const ROWS: i64 = if cfg!(test) { 40 } else { 10_000 };

/// How many messages one turn changes or deletes.
pub(super) const PART: usize = if cfg!(all(test, debug_assertions)) { 10 } else { 250 };

/// How long the connection is left to others after a turn. Without it, a thread that asks again
/// at once would nearly always get the lock before one that has been waiting.
const PAUSE: Duration = Duration::from_millis(1);

/// The database for work that may take long.
#[derive(Clone, Copy)]
pub enum Turns<'a> {
    /// Already locked by the caller, who keeps it: everything runs at a stretch.
    Held(&'a Connection),
    Shared(&'a Db),
}

impl Turns<'_> {
    /// One turn. What an earlier one found may have changed or gone since.
    pub fn turn<T>(&self, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        match self {
            Turns::Held(conn) => work(conn),
            Turns::Shared(db) => {
                let done = work(&lock(db));
                std::thread::sleep(PAUSE);
                done
            }
        }
    }

    /// Runs `work` for one range of message ids after the other, each in a turn of its own,
    /// until all are covered.
    pub fn ranges(&self, mut work: impl FnMut(&Connection, (i64, i64)) -> Result<()>) -> Result<()> {
        let last: i64 = self.turn(|conn| Ok(conn.query_row("SELECT coalesce(max(id), 0) FROM messages", [], |r| r.get(0))?))?;
        let mut first = 1;
        while first <= last {
            self.turn(|conn| work(conn, (first, first + ROWS - 1)))?;
            first += ROWS;
        }
        Ok(())
    }
}

impl<'a> From<&'a Connection> for Turns<'a> {
    fn from(conn: &'a Connection) -> Self {
        Turns::Held(conn)
    }
}

impl<'a> From<&'a mut Connection> for Turns<'a> {
    fn from(conn: &'a mut Connection) -> Self {
        Turns::Held(conn)
    }
}

impl<'a> From<&'a MutexGuard<'_, Connection>> for Turns<'a> {
    fn from(conn: &'a MutexGuard<'_, Connection>) -> Self {
        Turns::Held(conn)
    }
}

impl<'a> From<&'a mut MutexGuard<'_, Connection>> for Turns<'a> {
    fn from(conn: &'a mut MutexGuard<'_, Connection>) -> Self {
        Turns::Held(conn)
    }
}

impl<'a> From<&'a Db> for Turns<'a> {
    fn from(db: &'a Db) -> Self {
        Turns::Shared(db)
    }
}

/// Runs `long` and says how often another thread got the database meanwhile.
#[cfg(test)]
pub(crate) fn turns_of_another<T>(db: &Db, long: impl FnOnce() -> T) -> (T, usize) {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
    let (done, got) = (AtomicBool::new(false), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(SeqCst) {
                drop(lock(db));
                got.fetch_add(1, SeqCst);
                std::thread::sleep(Duration::from_micros(100));
            }
        });
        while got.load(SeqCst) == 0 {
            std::thread::yield_now();
        }
        // The count starts while the lock is held, so that only turns given away by `long` count.
        let before = {
            let _held = lock(db);
            got.load(SeqCst)
        };
        let result = long();
        let after = got.load(SeqCst);
        done.store(true, SeqCst);
        (result, after - before)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn every_message_is_in_one_range_and_others_get_the_database_between_them() {
        let conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch("INSERT INTO accounts (id, address, kind) VALUES (1, 'a@example.com', 'imap');
            WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000) INSERT INTO messages (id, account_id, date) SELECT i, 1, i FROM n;").unwrap();
        let db: Db = Arc::new(Mutex::new(conn));
        let count = |db: Turns| {
            let mut total = 0;
            db.ranges(|conn, (first, last)| {
                total += conn.query_row("SELECT count(*) FROM messages WHERE id BETWEEN ?1 AND ?2", [first, last], |r| r.get::<_, i64>(0))?;
                Ok(())
            })
            .unwrap();
            total
        };
        assert_eq!(count((&lock(&db)).into()), 1000);
        let (total, others) = turns_of_another(&db, || count((&db).into()));
        assert_eq!(total, 1000);
        assert!(others >= 5, "{others}");
    }
}
