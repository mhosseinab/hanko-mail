//! Calendar objects from a calendar-query reply, read into the rows the cache stores.

use std::collections::HashSet;

use crate::calendar::model::{Attendee, EventResponse};
use crate::db::EventRow;
use crate::ical::{self, Time, VEvent};

/// A time as CalDAV writes it in UTC: `20261214T100000Z`.
pub(super) fn utc(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0).unwrap_or_default().format("%Y%m%dT%H%M%SZ").to_string()
}

/// The rows read so far from a calendar-query reply.
#[derive(Default)]
pub(super) struct Read {
    pub(super) rows: Vec<EventRow>,
    keys: HashSet<String>,
    pub(super) skipped: usize,
    pub(super) not_expanded: bool,
}

impl Read {
    /// One calendar object. Unreadable, it is skipped and counted; still repeating, it is left
    /// out and noted.
    pub(super) fn object(&mut self, text: &str, href: &str, etag: &str, me: &[String]) {
        if repeats(text) {
            self.not_expanded = true;
            return;
        }
        let Ok(events) = ical::parse(text) else {
            self.skipped += 1;
            return;
        };
        for event in events {
            if event.status.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("CANCELLED")) {
                continue;
            }
            match row(&event, href, etag, me) {
                Some(row) if self.keys.insert(row.instance_key.clone()) => self.rows.push(row),
                Some(_) => {}
                None => self.skipped += 1,
            }
        }
    }
}

/// Whether a VEVENT in the object still has RRULE or RDATE (a VTIMEZONE's rules do not count).
fn repeats(text: &str) -> bool {
    let mut in_event = false;
    for line in text.lines() {
        let name = line.split([':', ';']).next().unwrap_or_default().to_ascii_uppercase();
        let value = line.split_once(':').map(|(_, v)| v.trim().to_ascii_uppercase());
        match name.as_str() {
            "BEGIN" if value.as_deref() == Some("VEVENT") => in_event = true,
            "END" if value.as_deref() == Some("VEVENT") => in_event = false,
            "RRULE" | "RDATE" if in_event => return true,
            _ => {}
        }
    }
    false
}

/// A start or end as stored: UTC seconds or a date. A local or floating time has none.
fn when(time: &Time) -> Option<(Option<i64>, Option<String>)> {
    match time {
        Time::Utc(seconds) => Some((Some(*seconds), None)),
        Time::Date(date) => Some((None, Some(date.format("%Y-%m-%d").to_string()))),
        Time::Local { .. } => None,
    }
}

fn row(event: &VEvent, href: &str, etag: &str, me: &[String]) -> Option<EventRow> {
    let (start_utc, start_date) = when(&event.start)?;
    let (end_utc, end_date) = when(&event.end)?;
    if start_utc.is_some() != end_utc.is_some() {
        return None;
    }
    let recurrence = match &event.recurrence_id {
        Some(Time::Utc(seconds)) => Some(utc(*seconds)),
        Some(Time::Date(date)) => Some(date.format("%Y%m%d").to_string()),
        Some(Time::Local { .. }) => return None,
        None => None,
    };
    let organizer = event.organizer.as_ref().map(|o| o.address.clone()).unwrap_or_default();
    let attendees: Vec<Attendee> = event.attendees.iter().map(|a| attendee(a, &organizer)).collect();
    let mine = event.attendees.iter().find(|a| me.contains(&a.address.trim().to_lowercase()));
    let is = |value: &Option<String>, of: &[&str]| value.as_deref().is_some_and(|v| of.iter().any(|o| v.eq_ignore_ascii_case(o)));
    Some(EventRow {
        remote_id: href.to_string(),
        instance_key: match &recurrence {
            Some(id) => format!("{href}#{id}"),
            None => href.to_string(),
        },
        series_id: recurrence.as_ref().map(|_| event.uid.clone()),
        title: event.summary.clone().unwrap_or_default(),
        location: event.location.clone().unwrap_or_default(),
        description: event.description.clone().unwrap_or_default(),
        description_is_html: false,
        start_utc,
        end_utc,
        start_date,
        end_date,
        zone: None,
        status: if is(&event.status, &["TENTATIVE"]) { "tentative" } else { "confirmed" }.to_string(),
        busy: !is(&event.transp, &["TRANSPARENT"]),
        private: is(&event.class, &["PRIVATE", "CONFIDENTIAL"]),
        organizer,
        my_response: mine.map(|a| response(a.partstat.as_deref())),
        // Not read on CalDAV in v1: ical::VEvent has no field for them.
        video_url: None,
        reminder_minutes: None,
        etag: etag.to_string(),
        attendees,
    })
}

fn attendee(person: &ical::Attendee, organizer: &str) -> Attendee {
    Attendee {
        address: person.address.clone(),
        name: person.name.clone().unwrap_or_default(),
        response: response(person.partstat.as_deref()),
        organizer: !organizer.is_empty() && person.address.eq_ignore_ascii_case(organizer),
    }
}

fn response(partstat: Option<&str>) -> EventResponse {
    match partstat {
        Some("ACCEPTED") => EventResponse::Accepted,
        Some("TENTATIVE") => EventResponse::Tentative,
        Some("DECLINED") => EventResponse::Declined,
        _ => EventResponse::NeedsAction,
    }
}
