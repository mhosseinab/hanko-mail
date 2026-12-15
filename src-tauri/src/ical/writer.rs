//! Writing a VEVENT: escaped TEXT, quoted parameters, CRLF lines folded at 75 octets.

use chrono::DateTime;

use super::{Attendee, Time, VEvent};

pub(crate) fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.replace("\r\n", "\n").chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push('\t'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// A value that is not TEXT: control characters are dropped so it cannot start a new line.
fn plain(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

/// A parameter value, quoted when it holds `:`, `;` or `,` (RFC 5545 §3.2). `"` cannot appear.
fn param(value: &str) -> String {
    let value: String = plain(value).chars().filter(|c| *c != '"').collect();
    if value.contains([':', ';', ',']) {
        format!("\"{value}\"")
    } else {
        value
    }
}

/// A VCALENDAR holding `event`, plus `rrule` (the value after `RRULE:`) when given. CRLF line
/// ends, lines folded at 75 octets.
pub fn write(event: &VEvent, rrule: Option<&str>) -> String {
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".into(),
        "PRODID:-//HankoMail//Calendar//EN".into(),
        "BEGIN:VEVENT".into(),
        format!("UID:{}", escape(&event.uid)),
        format!("DTSTAMP:{}", utc_text(crate::now())),
        time_line("DTSTART", &event.start),
        time_line("DTEND", &event.end),
    ];
    if let Some(id) = &event.recurrence_id {
        lines.push(time_line("RECURRENCE-ID", id));
    }
    if let Some(rule) = rrule {
        lines.push(format!("RRULE:{}", plain(rule)));
    }
    let texts = [&event.summary, &event.location, &event.description];
    let tokens = [("STATUS", &event.status), ("TRANSP", &event.transp), ("CLASS", &event.class)];
    for (name, value) in ["SUMMARY", "LOCATION", "DESCRIPTION"].into_iter().zip(texts) {
        lines.extend(value.as_deref().map(|v| format!("{name}:{}", escape(v))));
    }
    for (name, value) in tokens {
        lines.extend(value.as_deref().map(|v| format!("{name}:{}", plain(v))));
    }
    lines.extend(event.organizer.iter().map(|o| person_line("ORGANIZER", o)));
    lines.extend(event.attendees.iter().map(|a| person_line("ATTENDEE", a)));
    lines.extend(["END:VEVENT".to_string(), "END:VCALENDAR".into()]);
    lines.iter().map(|line| fold(line) + "\r\n").collect()
}

fn utc_text(seconds: i64) -> String {
    let at = DateTime::from_timestamp(seconds, 0).unwrap_or_default();
    at.format("%Y%m%dT%H%M%SZ").to_string()
}

fn time_line(name: &str, time: &Time) -> String {
    match time {
        Time::Utc(seconds) => format!("{name}:{}", utc_text(*seconds)),
        Time::Date(date) => format!("{name};VALUE=DATE:{}", date.format("%Y%m%d")),
        Time::Local { date_time, zone } => {
            let tzid = zone.as_deref().map(|z| format!(";TZID={}", param(z)));
            let value = date_time.format("%Y%m%dT%H%M%S");
            format!("{name}{}:{value}", tzid.unwrap_or_default())
        }
    }
}

fn person_line(name: &str, person: &Attendee) -> String {
    let mut line = name.to_string();
    if let Some(cn) = &person.name {
        line += &format!(";CN={}", param(cn));
    }
    if let Some(partstat) = &person.partstat {
        line += &format!(";PARTSTAT={}", param(partstat));
    }
    let address = plain(&person.address);
    let scheme = if address.contains(':') { "" } else { "mailto:" };
    format!("{line}:{scheme}{address}")
}

/// Folds a content line at 75 octets, splitting only between UTF-8 characters (RFC 5545 §3.1).
pub(crate) fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + line.len() / 37);
    let mut octets = 0;
    for c in line.chars() {
        if octets + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            octets = 1;
        }
        out.push(c);
        octets += c.len_utf8();
    }
    out
}
