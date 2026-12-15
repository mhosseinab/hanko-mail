//! The iCalendar (RFC 5545) subset CalDAV needs: VEVENTs read into a plain struct and written back.
//! VTIMEZONE is not resolved: a `TZID` time is kept as a local time plus the zone name.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime};

use crate::error::{Error, Result};

mod writer;

pub use writer::write;
pub(crate) use writer::{escape, fold};

/// A start, end or recurrence-id time.
#[derive(Debug, Clone, PartialEq)]
pub enum Time {
    /// Unix seconds.
    Utc(i64),
    /// A wall-clock time in `zone` (an IANA name from `TZID`), or floating when `zone` is None.
    Local { date_time: NaiveDateTime, zone: Option<String> },
    /// An all-day date (`VALUE=DATE`).
    Date(NaiveDate),
}

/// An attendee, or the organizer (whose `partstat` is None).
#[derive(Debug, Clone, PartialEq)]
pub struct Attendee {
    /// The address without `mailto:`.
    pub address: String,
    pub name: Option<String>,
    pub partstat: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VEvent {
    pub uid: String,
    pub summary: Option<String>,
    pub start: Time,
    /// From DTEND, or DTSTART plus DURATION; without either, a day after a date and the start
    /// itself for a time (RFC 5545 §3.6.1).
    pub end: Time,
    pub location: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub transp: Option<String>,
    pub class: Option<String>,
    pub organizer: Option<Attendee>,
    pub attendees: Vec<Attendee>,
    pub recurrence_id: Option<Time>,
}

/// One content line: name (upper case), parameters (names upper case) and raw value.
struct Line {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Line {
    fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// The properties of one VEVENT as read, before the start is required.
#[derive(Default)]
struct Draft {
    uid: Option<String>,
    summary: Option<String>,
    start: Option<Line>,
    end: Option<Line>,
    duration: Option<String>,
    location: Option<String>,
    description: Option<String>,
    status: Option<String>,
    transp: Option<String>,
    class: Option<String>,
    organizer: Option<Attendee>,
    attendees: Vec<Attendee>,
    recurrence_id: Option<Line>,
}

/// Every VEVENT in `text`. Other components and unknown properties are skipped.
pub fn parse(text: &str) -> Result<Vec<VEvent>> {
    let mut events = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut draft = Draft::default();
    for raw in unfold(text) {
        let Some(line) = split_line(&raw) else { continue };
        match line.name.as_str() {
            "BEGIN" => {
                let component = line.value.trim().to_ascii_uppercase();
                if component == "VEVENT" {
                    draft = Draft::default();
                }
                stack.push(component);
            }
            // An END that does not close the open component (a stray END:VALARM) is skipped.
            "END" if stack.last() == Some(&line.value.trim().to_ascii_uppercase()) => {
                if stack.pop().as_deref() == Some("VEVENT") {
                    events.push(finish(std::mem::take(&mut draft))?);
                }
            }
            "END" => {}
            _ if stack.last().map(String::as_str) == Some("VEVENT") => read_property(&mut draft, line),
            _ => {}
        }
    }
    Ok(events)
}

fn read_property(draft: &mut Draft, line: Line) {
    let text = || Some(unescape(&line.value));
    match line.name.as_str() {
        "UID" => draft.uid = text(),
        "SUMMARY" => draft.summary = text(),
        "LOCATION" => draft.location = text(),
        "DESCRIPTION" => draft.description = text(),
        "STATUS" => draft.status = Some(line.value.trim().to_string()),
        "TRANSP" => draft.transp = Some(line.value.trim().to_string()),
        "CLASS" => draft.class = Some(line.value.trim().to_string()),
        "DURATION" => draft.duration = Some(line.value.trim().to_string()),
        "ORGANIZER" => draft.organizer = Some(person(&line)),
        "ATTENDEE" => draft.attendees.push(person(&line)),
        "DTSTART" => draft.start = Some(line),
        "DTEND" => draft.end = Some(line),
        "RECURRENCE-ID" => draft.recurrence_id = Some(line),
        _ => {}
    }
}

fn person(line: &Line) -> Attendee {
    let value = line.value.trim();
    let address = match value.get(..7) {
        Some(scheme) if scheme.eq_ignore_ascii_case("mailto:") => &value[7..],
        _ => value,
    };
    Attendee {
        address: address.to_string(),
        name: line.param("CN").map(str::to_string),
        partstat: line.param("PARTSTAT").map(str::to_ascii_uppercase),
    }
}

fn finish(draft: Draft) -> Result<VEvent> {
    let uid = draft.uid.ok_or_else(|| Error("An event has no UID".into()))?;
    let bad = |what: &str| Error(format!("Event {uid} has an unreadable {what}"));
    let Some(start_line) = draft.start else {
        return Err(Error(format!("Event {uid} has no start time (DTSTART)")));
    };
    let start = read_time(&start_line).ok_or_else(|| bad("start time"))?;
    let end = match (&draft.end, &draft.duration) {
        (Some(line), _) => read_time(line).ok_or_else(|| bad("end time"))?,
        (None, Some(duration)) => read_duration(duration)
            // A negative duration would end the event before it starts: it ends at its start.
            .and_then(|seconds| add_seconds(&start, seconds.max(0)))
            .ok_or_else(|| bad("duration"))?,
        (None, None) => match &start {
            Time::Date(_) => add_seconds(&start, 86_400).ok_or_else(|| bad("start time"))?,
            _ => start.clone(),
        },
    };
    let recurrence_id = draft.recurrence_id.as_ref().map(read_time);
    let recurrence_id = recurrence_id.map(|t| t.ok_or_else(|| bad("RECURRENCE-ID"))).transpose()?;
    Ok(VEvent {
        uid,
        summary: draft.summary,
        start,
        end,
        location: draft.location,
        description: draft.description,
        status: draft.status,
        transp: draft.transp,
        class: draft.class,
        organizer: draft.organizer,
        attendees: draft.attendees,
        recurrence_id,
    })
}

/// A DATE or DATE-TIME value (RFC 5545 §3.3.4, §3.3.5), in the years iCalendar can write.
fn read_time(line: &Line) -> Option<Time> {
    let value = line.value.trim();
    let is_date = line.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    let time = if is_date || value.len() == 8 {
        Time::Date(NaiveDate::parse_from_str(value, "%Y%m%d").ok()?)
    } else if let Some(utc) = value.strip_suffix('Z') {
        Time::Utc(NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").ok()?.and_utc().timestamp())
    } else {
        let date_time = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S").ok()?;
        Time::Local { date_time, zone: line.param("TZID").map(str::to_string) }
    };
    in_range(&time).then_some(time)
}

/// Whether a time falls in the years iCalendar writes with four digits: 0000 to 9999.
pub(crate) fn in_range(time: &Time) -> bool {
    let year = match time {
        Time::Utc(seconds) => DateTime::from_timestamp(*seconds, 0).map_or(-1, |t| t.year()),
        Time::Local { date_time, .. } => date_time.year(),
        Time::Date(date) => date.year(),
    };
    (0..=9999).contains(&year)
}

/// A DURATION value (RFC 5545 §3.3.6) of up to ten years in seconds, such as `P1DT2H` or `-PT5M`.
fn read_duration(value: &str) -> Option<i64> {
    let (sign, rest) = match value.as_bytes().first()? {
        b'-' => (-1, &value[1..]),
        b'+' => (1, &value[1..]),
        _ => (1, value),
    };
    let rest = rest.strip_prefix('P')?;
    let (mut total, mut number, mut in_time, mut seen) = (0i64, None::<i64>, false, false);
    for c in rest.chars() {
        if let Some(digit) = c.to_digit(10) {
            number = Some(number.unwrap_or(0).checked_mul(10)?.checked_add(digit as i64)?);
            continue;
        }
        let unit = match (c, in_time) {
            ('T', false) if number.is_none() => {
                in_time = true;
                continue;
            }
            ('W', false) => 604_800,
            ('D', false) => 86_400,
            ('H', true) => 3_600,
            ('M', true) => 60,
            ('S', true) => 1,
            _ => return None,
        };
        total = total.checked_add(number.take()?.checked_mul(unit)?)?;
        seen = true;
    }
    (seen && number.is_none() && total <= 3_653 * 86_400).then_some(sign * total)
}

fn add_seconds(time: &Time, seconds: i64) -> Option<Time> {
    let moved = match time {
        Time::Utc(at) => Time::Utc(at.checked_add(seconds)?),
        Time::Local { date_time, zone } => Time::Local {
            date_time: date_time.checked_add_signed(Duration::try_seconds(seconds)?)?,
            zone: zone.clone(),
        },
        Time::Date(d) => Time::Date(d.checked_add_signed(Duration::try_days(seconds / 86_400)?)?),
    };
    in_range(&moved).then_some(moved)
}

/// Content lines with folding undone (RFC 5545 §3.1). Accepts CRLF and bare LF.
pub(crate) fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        match (raw.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ if raw.is_empty() => {}
            _ => lines.push(raw.to_string()),
        }
    }
    lines
}

/// Splits `NAME;PARAM=value;PARAM="quoted":value`. None for a line with no value. A quote left
/// open does not hide the value: the line is then split as if it had no quotes.
fn split_line(raw: &str) -> Option<Line> {
    split(raw, true).or_else(|| split(raw, false))
}

fn split(raw: &str, quotes: bool) -> Option<Line> {
    let mut parts: Vec<String> = vec![String::new()];
    let mut quoted = false;
    let mut value_at = None;
    for (i, c) in raw.char_indices() {
        match c {
            '"' => quoted = quotes && !quoted,
            ';' if !quoted => parts.push(String::new()),
            ':' if !quoted => {
                value_at = Some(i + 1);
                break;
            }
            _ => parts.last_mut()?.push(c),
        }
    }
    let value = raw[value_at?..].to_string();
    let name = parts.remove(0).trim().to_ascii_uppercase();
    let params = parts
        .into_iter()
        .filter_map(|p| {
            let (k, v) = p.split_once('=')?;
            Some((k.trim().to_ascii_uppercase(), caret(v)))
        })
        .collect();
    Some(Line { name, params, value })
}

/// A parameter value's escapes (RFC 6868): `^n` a new line, `^'` a double quote, `^^` a caret.
fn caret(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        let decoded = match (c, chars.peek()) {
            ('^', Some('n' | 'N')) => '\n',
            ('^', Some('\'')) => '"',
            ('^', Some('^')) => '^',
            _ => {
                out.push(c);
                continue;
            }
        };
        chars.next();
        out.push(decoded);
    }
    out
}

/// TEXT unescaping (RFC 5545 §3.3.11).
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: &str = include_str!("../tests/fixtures/ical/simple.ics");
    const ALL_DAY: &str = include_str!("../tests/fixtures/ical/all_day.ics");
    const FOLDED: &str = include_str!("../tests/fixtures/ical/folded.ics");
    const ATTENDEES: &str = include_str!("../tests/fixtures/ical/attendees.ics");
    const RECURRENCE: &str = include_str!("../tests/fixtures/ical/recurrence.ics");
    const TIMEZONE_TODO: &str = include_str!("../tests/fixtures/ical/timezone_todo.ics");

    fn event(uid: &str, start: Time, end: Time) -> VEvent {
        VEvent {
            uid: uid.into(),
            summary: None,
            start,
            end,
            location: None,
            description: None,
            status: None,
            transp: None,
            class: None,
            organizer: None,
            attendees: vec![],
            recurrence_id: None,
        }
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn local(y: i32, m: u32, d: u32, h: u32, min: u32, zone: &str) -> Time {
        let date_time = date(y, m, d).and_hms_opt(h, min, 0).unwrap();
        Time::Local { date_time, zone: Some(zone.into()) }
    }

    fn person(address: &str, name: Option<&str>, partstat: Option<&str>) -> Attendee {
        Attendee {
            address: address.into(),
            name: name.map(Into::into),
            partstat: partstat.map(Into::into),
        }
    }

    fn only(text: &str) -> VEvent {
        let mut events = parse(text).unwrap();
        assert_eq!(events.len(), 1);
        events.remove(0)
    }

    fn round_trips(event: &VEvent) {
        let written = write(event, None);
        assert_eq!(parse(&written).unwrap(), vec![event.clone()]);
    }

    #[test]
    fn a_simple_event_is_read_with_text_unescaped() {
        let mut want = event("simple-1@example.org", Time::Utc(1797327000), Time::Utc(1797330600));
        want.summary = Some("Planning, part 1".into());
        want.location = Some("Room 4; second floor".into());
        want.description = Some("Agenda:\n1. Budget\n2. Path C:\\docs".into());
        want.status = Some("CONFIRMED".into());
        want.transp = Some("OPAQUE".into());
        want.class = Some("PUBLIC".into());
        assert_eq!(only(SIMPLE), want);
    }

    #[test]
    fn an_all_day_event_with_lf_lines_takes_its_end_from_the_duration() {
        let mut want = event(
            "holiday-7@example.org",
            Time::Date(date(2026, 12, 24)),
            Time::Date(date(2026, 12, 26)),
        );
        want.summary = Some("Office closed".into());
        want.transp = Some("TRANSPARENT".into());
        assert_eq!(only(ALL_DAY), want);
    }

    #[test]
    fn folded_multibyte_lines_are_joined_and_tzid_times_keep_their_zone() {
        let got = only(FOLDED);
        assert_eq!(got.start, local(2026, 12, 16, 14, 0, "Europe/Berlin"));
        assert_eq!(got.end, local(2026, 12, 16, 15, 30, "Europe/Berlin"));
        assert_eq!(
            got.summary.as_deref(),
            Some("Lange Besprechung über die Überarbeitung des Jahresplans mit allen Beteiligten")
        );
        let part = "Notizen für das Treffen: Grüße an alle, 会議の議題は予算と計画です。 \
                    Bitte pünktlich sein — danke!";
        assert_eq!(got.description, Some(format!("{part} {part}")));
    }

    #[test]
    fn attendees_keep_name_and_reply_and_alarms_are_skipped() {
        let got = only(ATTENDEES);
        assert_eq!(got.organizer, Some(person("alex@example.org", Some("Alex Example"), None)));
        assert_eq!(
            got.attendees,
            [
                person("sam@example.com", Some("Sam Sample, Design"), Some("ACCEPTED")),
                person("kim@example.org", None, Some("NEEDS-ACTION")),
                person("lee@example.com", Some("Lee Test"), Some("DECLINED")),
            ]
        );
        assert_eq!(got.description, None, "the VALARM's description is not the event's");
        assert_eq!((got.start, got.end), (Time::Utc(1797519600), Time::Utc(1797523200)));
    }

    #[test]
    fn expanded_instances_keep_their_recurrence_id() {
        let got = parse(RECURRENCE).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].uid, got[1].uid);
        assert_eq!(got[0].recurrence_id, Some(Time::Utc(1797584400)));
        assert_eq!((&got[0].start, &got[0].end), (&Time::Utc(1797588000), &Time::Utc(1797589800)));
        assert_eq!(got[1].recurrence_id, Some(Time::Utc(1798189200)));
        assert_eq!(got[1].status.as_deref(), Some("CANCELLED"));
        assert_eq!(got[1].end, Time::Utc(1798191000));
    }

    #[test]
    fn vtimezone_and_vtodo_are_skipped() {
        let got = only(TIMEZONE_TODO);
        assert_eq!(got.uid, "ny-5@example.org");
        assert_eq!(got.summary.as_deref(), Some("Breakfast"));
        assert_eq!(got.start, local(2026, 12, 19, 8, 30, "America/New_York"));
        assert_eq!(got.end, local(2026, 12, 19, 9, 0, "America/New_York"));
    }

    #[test]
    fn every_fixture_round_trips_through_write() {
        for text in [SIMPLE, ALL_DAY, FOLDED, ATTENDEES, RECURRENCE, TIMEZONE_TODO] {
            for event in parse(text).unwrap() {
                round_trips(&event);
            }
        }
    }

    #[test]
    fn a_ten_kilobyte_description_round_trips_in_folded_crlf_lines() {
        let mut long = event("long@example.org", Time::Utc(1797327000), Time::Utc(1797330600));
        let piece = "Überprüfung; Zeile, Teil \\ 予算\nnext ";
        long.description = Some(piece.repeat(10_240 / piece.len() + 1));
        assert!(long.description.as_ref().unwrap().len() >= 10_240);
        let written = write(&long, None);
        assert!(written.ends_with("\r\n"));
        for line in written.split_terminator("\r\n") {
            assert!(line.len() <= 75, "{} octets", line.len());
            assert!(!line.contains('\n') && !line.contains('\r'));
        }
        assert_eq!(parse(&written).unwrap(), vec![long]);
    }

    #[test]
    fn an_event_without_a_start_is_an_error_naming_its_uid() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:nostart@example.org\r\nSUMMARY:x\r\n\
                    END:VEVENT\r\nEND:VCALENDAR\r\n";
        let error = parse(text).unwrap_err();
        assert!(error.0.contains("nostart@example.org"), "{}", error.0);
    }

    #[test]
    fn missing_end_follows_rfc_defaults_and_floating_times_have_no_zone() {
        let text = "BEGIN:VEVENT\nUID:a\nDTSTART;VALUE=DATE:20261231\nEND:VEVENT\n\
                    BEGIN:VEVENT\nUID:b\nDTSTART:20261231T120000\nEND:VEVENT\n";
        let got = parse(text).unwrap();
        assert_eq!(got[0].end, Time::Date(date(2027, 1, 1)));
        let noon = date(2026, 12, 31).and_hms_opt(12, 0, 0).unwrap();
        assert_eq!(got[1].start, Time::Local { date_time: noon, zone: None });
        assert_eq!(got[1].end, got[1].start);
        round_trips(&got[1]);
    }

    #[test]
    fn write_adds_the_rule_and_values_cannot_start_new_lines() {
        let mut e = event("w@example.org", Time::Utc(0), Time::Utc(60));
        e.status = Some("CONFIRMED\r\nATTENDEE:mailto:x@example.com".into());
        e.organizer = Some(person("o@example.org", Some("O \"Q\": Org"), None));
        let written = write(&e, Some("FREQ=WEEKLY;BYDAY=MO\r\nX:y"));
        assert!(written.contains("\r\nRRULE:FREQ=WEEKLY;BYDAY=MOX:y\r\n"));
        assert!(written.contains("\r\nORGANIZER;CN=\"O Q: Org\":mailto:o@example.org\r\n"));
        assert!(written.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"));
        let got = only(&written);
        assert!(got.attendees.is_empty());
        assert_eq!(got.status.as_deref(), Some("CONFIRMEDATTENDEE:mailto:x@example.com"));
    }

    #[test]
    fn durations_are_read_in_seconds() {
        assert_eq!(read_duration("PT1H30M"), Some(5_400));
        assert_eq!(read_duration("P1DT2H"), Some(93_600));
        assert_eq!(read_duration("P2W"), Some(1_209_600));
        assert_eq!(read_duration("-PT15M"), Some(-900));
        for bad in ["P", "PT", "P1H", "PT1D", "1D", "P1", "PT1H2"] {
            assert_eq!(read_duration(bad), None, "{bad}");
        }
    }

    #[test]
    fn impossible_durations_are_an_error_instead_of_a_crash() {
        let cases = [
            ("20261231T120000Z", "PT9223372036854775807S"),
            ("20261231T120000", "P1000000000D"),
            ("20261231T120000", "PT99999999999999999S"),
            (";VALUE=DATE:20261231", "P1000000000D"),
            (";VALUE=DATE:20261231", "P99999999999999D"),
            ("20261231T120000", "P99999999999D"),
            ("20261231T120000Z", "-P3654D"),
        ];
        for (start, duration) in cases {
            let start = if start.starts_with(';') { start.into() } else { format!(":{start}") };
            let text = format!(
                "BEGIN:VEVENT\nUID:d@example.org\nDTSTART{start}\nDURATION:{duration}\nEND:VEVENT\n"
            );
            let error = parse(&text).unwrap_err().0;
            assert!(error.contains("d@example.org has an unreadable duration"), "{duration}");
        }
    }

    #[test]
    fn tabs_in_text_survive_a_round_trip() {
        let mut e = event("t@example.org", Time::Utc(0), Time::Utc(60));
        e.description = Some("a\tb\r\n\u{7}c\u{7f}".into());
        let got = only(&write(&e, None));
        assert_eq!(got.description.as_deref(), Some("a\tb\nc"));
    }

    #[test]
    fn folding_never_splits_a_character() {
        let line = format!("SUMMARY:{}", "é会".repeat(40));
        let folded = fold(&line);
        assert!(folded.split("\r\n").all(|l| l.len() <= 75));
        assert_eq!(unfold(&folded), vec![line]);
    }

    #[test]
    fn a_stray_end_of_another_component_does_not_end_the_event() {
        let text = "BEGIN:VEVENT\nUID:stray@example.org\nDTSTART:20261231T120000Z\nEND:VALARM\nSUMMARY:Kept\nEND:VEVENT\n";
        assert_eq!(only(text).summary.as_deref(), Some("Kept"));
    }

    #[test]
    fn caret_escapes_in_parameter_values_are_decoded() {
        let text = "BEGIN:VEVENT\nUID:caret@example.org\nDTSTART:20261231T120000Z\n\
                    ORGANIZER;CN=\"Sam ^'The Boss^' ^^ Co^nLtd\":mailto:sam@example.org\n\
                    ATTENDEE;CN=Kim^'s:mailto:kim@example.org\nEND:VEVENT\n";
        let got = only(text);
        assert_eq!(got.organizer.unwrap().name.as_deref(), Some("Sam \"The Boss\" ^ Co\nLtd"));
        assert_eq!(got.attendees[0].name.as_deref(), Some("Kim\"s"));
    }

    #[test]
    fn an_unterminated_quote_does_not_swallow_the_line() {
        let text = "BEGIN:VEVENT\nUID:quote@example.org\nDTSTART;TZID=\"Europe/Berlin:20261216T140000\n\
                    SUMMARY;X-MADEUP=\"a:Lunch\nEND:VEVENT\n";
        let got = only(text);
        assert_eq!(got.start, local(2026, 12, 16, 14, 0, "Europe/Berlin"));
        assert_eq!(got.summary.as_deref(), Some("Lunch"));
    }

    #[test]
    fn a_time_past_the_year_9999_is_unreadable() {
        for (start, end) in [
            ("DTSTART:100000101T000000Z", ""),
            ("DTSTART;VALUE=DATE:100000101", ""),
            ("DTSTART:99991231T230000Z", "DURATION:PT2H"),
            ("DTSTART:99991231T230000", "DTEND:100000101T000000"),
        ] {
            let text = format!("BEGIN:VEVENT\nUID:far@example.org\n{start}\n{end}\nEND:VEVENT\n");
            let error = parse(&text).unwrap_err().0;
            assert!(error.contains("far@example.org has an unreadable"), "{start} {end}: {error}");
        }
    }

    #[test]
    fn a_negative_duration_ends_the_event_at_its_start() {
        let text = "BEGIN:VEVENT\nUID:neg@example.org\nDTSTART:20261231T120000Z\nDURATION:-PT1H\nEND:VEVENT\n";
        let got = only(text);
        assert_eq!(got.end, got.start);
    }
}
