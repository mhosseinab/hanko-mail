//! Times as a CalDAV write puts them: a date, a UTC time, or a wall time in a zone the object
//! names (R-35), and the VTIMEZONE for a zone the app adds to an object.

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};

use crate::calendar::remote::{local_time, DAY};
use crate::ical::{escape, Time};

/// How long a VTIMEZONE the app writes lists the zone's changes of offset.
const YEARS: i64 = 20;

/// When a start or end happens: an instant (Unix seconds) or an all-day date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum When {
    At(i64),
    Day(NaiveDate),
}

/// Whether the time-zone database knows `zone` (an IANA name).
pub(super) fn known(zone: &str) -> bool {
    jiff::tz::TimeZone::get(zone).is_ok()
}

/// The instant of a wall time in `zone`: at a change of offset, the earlier of two, or the time
/// after a gap.
pub(super) fn instant(wall: NaiveDateTime, zone: &str) -> Option<i64> {
    let zone = jiff::tz::TimeZone::get(zone).ok()?;
    let (date, time) = (wall.date(), wall.time());
    let civil = jiff::civil::DateTime::new(
        i16::try_from(date.year()).ok()?,
        date.month() as i8,
        date.day() as i8,
        time.hour() as i8,
        time.minute() as i8,
        time.second() as i8,
        0,
    )
    .ok()?;
    Some(zone.to_timestamp(civil).ok()?.as_second())
}

/// When a time read from the object happens. A floating time, or one in a zone the database
/// does not know, is taken as UTC.
pub(super) fn when(time: &Time) -> When {
    match time {
        Time::Utc(seconds) => When::At(*seconds),
        Time::Date(date) => When::Day(*date),
        Time::Local { date_time, zone } => {
            When::At(zone.as_deref().and_then(|z| instant(*date_time, z)).unwrap_or_else(|| date_time.and_utc().timestamp()))
        }
    }
}

/// The zone a time is written in, when the database knows it.
pub(super) fn zone_of(time: &Time) -> Option<&str> {
    match time {
        Time::Local { zone: Some(zone), .. } if known(zone) => Some(zone),
        _ => None,
    }
}

/// A content line for `when`: a date, the wall time in `zone`, or else UTC.
pub(super) fn line(name: &str, when: When, zone: Option<&str>) -> String {
    let wall = |at: i64| zone.and_then(|z| Some((z, local_time(at, z)?)));
    match when {
        When::Day(date) => format!("{name};VALUE=DATE:{}", date.format("%Y%m%d")),
        When::At(at) => match wall(at) {
            Some((zone, wall)) => format!("{name};TZID={}:{}", param(zone), wall.format("%Y%m%dT%H%M%S")),
            None => format!("{name}:{}", utc(at)),
        },
    }
}

/// Whether `time` is already written as `line(_, when, zone)` would write it.
pub(super) fn written_as(time: &Time, when: When, zone: Option<&str>) -> bool {
    let form = match time {
        Time::Utc(_) => zone.is_none(),
        Time::Date(_) => true,
        Time::Local { zone: own, .. } => zone.is_some() && own.as_deref() == zone,
    };
    form && self::when(time) == when
}

/// `base` moved by as much as `to` is from `from`: by days for dates, by wall time in `zone`
/// (so a series keeps its local hour across a change of offset), else by seconds. None when
/// one is a date and another a time.
pub(super) fn shifted(base: When, from: When, to: When, zone: Option<&str>) -> Option<When> {
    match (base, from, to) {
        (When::Day(base), When::Day(from), When::Day(to)) => Some(When::Day(base + (to - from))),
        (When::At(base), When::At(from), When::At(to)) => match zone {
            Some(zone) => {
                let wall = |at| local_time(at, zone);
                Some(When::At(instant(wall(base)? + (wall(to)? - wall(from)?), zone)?))
            }
            None => Some(When::At(base + to - from)),
        },
        _ => None,
    }
}

/// A time as CalDAV writes it in UTC: `20261214T100000Z`.
pub(super) fn utc(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0).unwrap_or_default().format("%Y%m%dT%H%M%SZ").to_string()
}

/// A parameter value: no control character or `"`, quoted when it holds `:`, `;` or `,`.
pub(super) fn param(value: &str) -> String {
    let value: String = value.chars().filter(|c| !c.is_control() && *c != '"').collect();
    if value.contains([':', ';', ',']) {
        format!("\"{value}\"")
    } else {
        value
    }
}

/// One change of offset: when (Unix seconds), the offsets before and after, daylight time or
/// not, and the abbreviation after it.
type Change = (i64, i32, i32, bool, String);

/// A VTIMEZONE for `zone` from the last change of offset before `from` to twenty years after
/// it. Each change is listed (RDATE), grouped by observance, so it holds whatever the zone's
/// rules; past the list the last offset stays. None for a zone the database does not know.
pub(super) fn vtimezone(zone: &str, from: i64) -> Option<Vec<String>> {
    let tz = jiff::tz::TimeZone::get(zone).ok()?;
    let start = jiff::Timestamp::from_second(from).ok()?;
    let until = from + YEARS * 366 * DAY;
    let offset = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| tz.to_offset(t).seconds());
    let mut changes: Vec<Change> = Vec::new();
    let following = tz.following(start).take_while(|t| t.timestamp().as_second() <= until);
    for change in tz.preceding(start).take(1).chain(following) {
        let at = change.timestamp().as_second();
        changes.push((at, offset(at - 1)?, change.offset().seconds(), change.dst().is_dst(), change.abbreviation().to_string()));
    }
    if changes.is_empty() {
        let info = tz.to_offset_info(start);
        let now = info.offset().seconds();
        changes.push((0, now, now, info.dst().is_dst(), info.abbreviation().to_string()));
    }
    let mut lines = vec!["BEGIN:VTIMEZONE".to_string(), format!("TZID:{}", escape(zone))];
    lines.extend(observances(&changes));
    lines.push("END:VTIMEZONE".into());
    Some(lines)
}

/// The changes grouped by offsets, kind and abbreviation: one STANDARD or DAYLIGHT each, with
/// its first onset as DTSTART and the others as RDATE, in local time before the change.
fn observances(changes: &[Change]) -> Vec<String> {
    let mut groups: Vec<(&Change, Vec<String>)> = Vec::new();
    for change in changes {
        let (at, before, ..) = change;
        let onset = chrono::DateTime::from_timestamp(at + i64::from(*before), 0).unwrap_or_default().format("%Y%m%dT%H%M%S").to_string();
        let same = |(c, _): &&mut (&Change, Vec<String>)| (c.1, c.2, c.3, &c.4) == (change.1, change.2, change.3, &change.4);
        match groups.iter_mut().find(same) {
            Some((_, onsets)) => onsets.push(onset),
            None => groups.push((change, vec![onset])),
        }
    }
    let mut lines = Vec::new();
    for ((_, before, after, dst, name), onsets) in groups {
        let kind = if *dst { "DAYLIGHT" } else { "STANDARD" };
        lines.push(format!("BEGIN:{kind}"));
        lines.push(format!("DTSTART:{}", onsets[0]));
        if onsets.len() > 1 {
            lines.push(format!("RDATE:{}", onsets[1..].join(",")));
        }
        lines.push(format!("TZOFFSETFROM:{}", offset_text(*before)));
        lines.push(format!("TZOFFSETTO:{}", offset_text(*after)));
        if !name.is_empty() {
            lines.push(format!("TZNAME:{}", escape(name)));
        }
        lines.push(format!("END:{kind}"));
    }
    lines
}

/// An offset as iCalendar writes it: `+0100`, `-0800`, or with seconds when it has them.
fn offset_text(seconds: i32) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let s = seconds.unsigned_abs();
    let (hours, minutes, rest) = (s / 3600, s / 60 % 60, s % 60);
    match rest {
        0 => format!("{sign}{hours:02}{minutes:02}"),
        _ => format!("{sign}{hours:02}{minutes:02}{rest:02}"),
    }
}
