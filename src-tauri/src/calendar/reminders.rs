//! Desktop reminders, picked from the cache. A timed instance reminds its reminder minutes
//! before it starts; an all-day one that long before local midnight of its first day. Each
//! instance reminds at most once per run, keyed by calendar, instance and start, so a moved
//! event reminds again. Declined and cancelled events, hidden calendars and accounts with
//! reminders off do not remind, and a reminder more than a minute late (the app was closed or
//! asleep) is dropped. Nothing here logs: titles are the user's.

use std::collections::HashSet;

use chrono::{Local, NaiveDate, TimeZone};

use crate::db::ReminderRow;

/// How late a reminder may still show, in seconds.
pub(crate) const LATE: i64 = 60;
/// The most `due` reports to sleep, in seconds. The task itself sleeps a minute at most
/// (`task::reminder_wait`).
const LONGEST_SLEEP: i64 = 15 * 60;

/// What the notice says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Notice {
    pub title: String,
    pub body: String,
}

/// The reminders shown in this run: (calendar, instance, start).
#[derive(Default)]
pub(crate) struct Shown(HashSet<(i64, String, i64)>);

/// Local midnight at the start of `day`, in Unix seconds. Where a clock change skips midnight,
/// the day starts an hour later.
pub(crate) fn local_midnight(day: NaiveDate) -> Option<i64> {
    let midnight = day.and_hms_opt(0, 0, 0)?;
    let first = |at| Local.from_local_datetime(&at).earliest().map(|t| t.timestamp());
    first(midnight).or_else(|| first(midnight + chrono::Duration::hours(1)))
}

/// `due_within` a minute late at most.
#[cfg(test)]
pub(crate) fn due(
    rows: &[ReminderRow],
    now: i64,
    details: bool,
    shown: &mut Shown,
    midnight: &dyn Fn(NaiveDate) -> Option<i64>,
) -> (Vec<Notice>, u64) {
    due_within(rows, now, LATE, details, shown, midnight)
}

/// The notices due at `now`, at most `late` seconds late, and how many seconds to sleep before
/// the next one may be (at least 1, at most 15 minutes). `details` off shows "Event" for the title.
pub(crate) fn due_within(
    rows: &[ReminderRow],
    now: i64,
    late: i64,
    details: bool,
    shown: &mut Shown,
    midnight: &dyn Fn(NaiveDate) -> Option<i64>,
) -> (Vec<Notice>, u64) {
    let mut notices = Vec::new();
    let mut next = LONGEST_SLEEP;
    for row in rows {
        let start = match (row.start_utc, row.start_date.as_deref()) {
            (Some(start), _) => Some(start),
            (None, Some(date)) => NaiveDate::parse_from_str(date, "%Y-%m-%d").ok().and_then(midnight),
            (None, None) => None,
        };
        let Some(start) = start else { continue };
        let at = start - row.minutes * 60;
        let key = (row.calendar_id, row.instance_key.clone(), start);
        if row.minutes < 0 || shown.0.contains(&key) {
            continue;
        }
        if at > now {
            next = next.min(at - now);
        } else if now - at <= late && row.shown && row.reminders && !row.cancelled && !row.declined {
            notices.push(notice(row, details));
            shown.0.insert(key);
        }
    }
    // A start longer ago than that cannot remind again.
    shown.0.retain(|(_, _, start)| *start >= now - late);
    (notices, next.max(1) as u64)
}

fn notice(row: &ReminderRow, details: bool) -> Notice {
    let title = if details && !row.title.trim().is_empty() { row.title.clone() } else { "Event".to_string() };
    let when = match row.minutes {
        0 => "Starts now".to_string(),
        1 => "Starts in 1 minute".to_string(),
        n => format!("Starts in {n} minutes"),
    };
    let body = if row.video { format!("{when} · video call") } else { when };
    Notice { title, body }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2027-02-01 00:00 UTC.
    const FEB: i64 = 1_801_440_000;

    fn row(key: &str, start: i64, minutes: i64) -> ReminderRow {
        ReminderRow {
            calendar_id: 1,
            instance_key: key.into(),
            title: "Made-up standup".into(),
            start_utc: Some(start),
            start_date: None,
            minutes,
            video: false,
            cancelled: false,
            declined: false,
            shown: true,
            reminders: true,
        }
    }

    /// Midnight one hour ahead of UTC, as in Berlin in winter.
    fn plus_one(day: NaiveDate) -> Option<i64> {
        Some(day.and_hms_opt(0, 0, 0)?.and_utc().timestamp() - 3600)
    }

    fn at(rows: &[ReminderRow], now: i64, shown: &mut Shown) -> Vec<Notice> {
        due(rows, now, true, shown, &plus_one).0
    }

    #[test]
    fn a_reminder_fires_once_per_instance() {
        let rows = [row("a", FEB + 3600, 10)];
        let mut shown = Shown::default();
        let (none, sleep) = due(&rows, FEB + 3000 - 120, true, &mut shown, &plus_one);
        assert!(none.is_empty(), "two minutes early");
        assert_eq!(sleep, 120, "sleeps until it is due");
        let notices = at(&rows, FEB + 3000, &mut shown);
        assert_eq!(notices, [Notice { title: "Made-up standup".into(), body: "Starts in 10 minutes".into() }]);
        assert!(at(&rows, FEB + 3000, &mut shown).is_empty(), "not twice");
        assert!(at(&rows, FEB + 3030, &mut shown).is_empty(), "not twice");
        // Another instance of the same series reminds on its own.
        let mut next = row("b", FEB + 3600, 10);
        next.video = true;
        let notices = at(&[rows[0].clone(), next], FEB + 3010, &mut shown);
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].body, "Starts in 10 minutes · video call");
        // Nothing near: the task sleeps 15 minutes at most.
        assert_eq!(due(&[], FEB, true, &mut shown, &plus_one).1, 900);
        assert_eq!(due(&[row("c", FEB + 86_400, 10)], FEB, true, &mut shown, &plus_one).1, 900);
    }

    #[test]
    fn a_moved_event_reminds_again_at_its_new_time() {
        let mut shown = Shown::default();
        assert_eq!(at(&[row("a", FEB + 3600, 10)], FEB + 3000, &mut shown).len(), 1);
        let moved = [row("a", FEB + 3900, 10)];
        assert!(at(&moved, FEB + 3000, &mut shown).is_empty(), "not yet");
        assert_eq!(at(&moved, FEB + 3300, &mut shown).len(), 1);
        assert!(at(&moved, FEB + 3310, &mut shown).is_empty());
    }

    #[test]
    fn none_for_declined_or_cancelled_events() {
        let mut shown = Shown::default();
        let mut declined = row("a", FEB + 3600, 10);
        declined.declined = true;
        let mut cancelled = row("b", FEB + 3600, 10);
        cancelled.cancelled = true;
        assert!(at(&[declined, cancelled], FEB + 3000, &mut shown).is_empty());
        assert_eq!(at(&[row("c", FEB + 3600, 10)], FEB + 3000, &mut shown).len(), 1);
    }

    #[test]
    fn none_when_switched_off_for_the_account() {
        let mut shown = Shown::default();
        let mut off = row("a", FEB + 3600, 10);
        off.reminders = false;
        assert!(at(&[off.clone()], FEB + 3000, &mut shown).is_empty());
        // Switched back on in time: it shows.
        off.reminders = true;
        assert_eq!(at(&[off], FEB + 3020, &mut shown).len(), 1);
    }

    #[test]
    fn none_for_hidden_calendars() {
        let mut shown = Shown::default();
        let mut hidden = row("a", FEB + 3600, 10);
        hidden.shown = false;
        assert!(at(&[hidden], FEB + 3000, &mut shown).is_empty());
    }

    #[test]
    fn all_day_reminders_count_from_local_midnight() {
        let mut day = row("a", 0, 30);
        (day.start_utc, day.start_date) = (None, Some("2027-02-02".into()));
        // Local midnight is 2027-02-01 23:00 UTC; 30 minutes before is 22:30.
        let due_at = FEB + 22 * 3600 + 1800;
        let mut shown = Shown::default();
        let (none, sleep) = due(std::slice::from_ref(&day), due_at - 300, true, &mut shown, &plus_one);
        assert!(none.is_empty());
        assert_eq!(sleep, 300);
        assert_eq!(at(std::slice::from_ref(&day), due_at, &mut shown)[0].body, "Starts in 30 minutes");
        // A reminder at the start says so.
        (day.instance_key, day.minutes) = ("b".into(), 0);
        assert_eq!(at(&[day], due_at + 1800, &mut shown)[0].body, "Starts now");
        // The real local midnight is that day's 00:00 on this computer.
        let day = NaiveDate::from_ymd_opt(2027, 2, 2).unwrap();
        let midnight = Local.timestamp_opt(local_midnight(day).unwrap(), 0).unwrap();
        assert_eq!((midnight.date_naive(), midnight.format("%H:%M").to_string()), (day, "00:00".into()));
    }

    #[test]
    fn missed_reminders_are_dropped() {
        let rows = [row("a", FEB + 3600, 10)];
        let mut shown = Shown::default();
        assert!(at(&rows, FEB + 3000 + 61, &mut shown).is_empty(), "more than a minute late");
        let mut shown = Shown::default();
        assert_eq!(at(&rows, FEB + 3000 + 60, &mut shown).len(), 1, "a minute late still shows");
    }

    #[test]
    fn a_reminder_may_be_later_when_asked() {
        let rows = [row("a", FEB + 3600, 10)];
        let mut shown = Shown::default();
        assert!(due_within(&rows, FEB + 3000 + 80, LATE, true, &mut shown, &plus_one).0.is_empty());
        assert_eq!(due_within(&rows, FEB + 3000 + 80, LATE + 60, true, &mut shown, &plus_one).0.len(), 1);
        assert!(due_within(&rows, FEB + 3000 + 80, LATE + 60, true, &mut shown, &plus_one).0.is_empty(), "once");
        assert!(due_within(&[row("b", FEB + 3600, 10)], FEB + 3000 + 121, LATE + 60, true, &mut shown, &plus_one).0.is_empty());
    }

    #[test]
    fn details_off_hides_the_title() {
        let mut shown = Shown::default();
        let mut call = row("a", FEB + 3600, 1);
        call.video = true;
        let (notices, _) = due(&[call], FEB + 3540, false, &mut shown, &plus_one);
        assert_eq!(notices, [Notice { title: "Event".into(), body: "Starts in 1 minute · video call".into() }]);
        let mut untitled = row("b", FEB + 3600, 1);
        untitled.title = "  ".into();
        assert_eq!(at(&[untitled], FEB + 3540, &mut shown)[0].title, "Event");
    }
}
