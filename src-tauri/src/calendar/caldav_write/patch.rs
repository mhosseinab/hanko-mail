//! A draft written over one VEVENT of an object: each property changes only when the draft's
//! value differs from the event's, and a value is escaped before it is written, so no user text
//! can start a line of its own.

use std::collections::HashSet;

use super::object::{Component, Line};
use super::zone::{self, line, shifted, written_as, When};
use crate::calendar::model::{EventDraft, EventResponse, Guest, Reminder, Repeat, Visibility};
use crate::calendar::remote::{local_time, place_video_link, rrule};
use crate::ical::{self, escape, VEvent};

/// The event as read (unfolded, unescaped). Exactly one VEVENT.
pub(super) fn read(event: &Component) -> Option<VEvent> {
    ical::parse(&event.text()).ok()?.into_iter().next()
}

/// The draft's title, place, description, busy time, visibility, reminder and guests, written
/// over the event's where they differ. What the draft leaves open (None) stays as it is.
/// `organizer` is the account's address, named as organizer when guests are added.
pub(super) fn apply(event: &mut Component, current: &VEvent, draft: &EventDraft, organizer: &str) {
    text(event, "SUMMARY", current.summary.as_deref(), &draft.title);
    let own = current.description.as_deref().unwrap_or_default();
    let (location, description) = place_video_link(&draft.video_url, &draft.location, Some(draft.description.as_deref().unwrap_or(own)));
    text(event, "LOCATION", current.location.as_deref(), &location);
    text(event, "DESCRIPTION", current.description.as_deref(), description.as_deref().unwrap_or(own));
    let is = |value: &Option<String>, of: &[&str]| value.as_deref().is_some_and(|v| of.iter().any(|o| v.trim().eq_ignore_ascii_case(o)));
    if draft.busy == is(&current.transp, &["TRANSPARENT"]) {
        event.set("TRANSP", vec![format!("TRANSP:{}", if draft.busy { "OPAQUE" } else { "TRANSPARENT" })]);
    }
    if let Some(visibility) = draft.visibility {
        let private = visibility == Visibility::Private;
        if private != is(&current.class, &["PRIVATE", "CONFIDENTIAL"]) {
            event.set("CLASS", if private { vec!["CLASS:PRIVATE".into()] } else { vec![] });
        }
    }
    if let Some(reminder) = draft.reminder_minutes {
        set_reminder(event, reminder);
    }
    guests(event, &draft.guests, organizer);
}

/// A TEXT property set to `new` when it differs; an empty value removes it.
fn text(event: &mut Component, name: &str, current: Option<&str>, new: &str) {
    if current.unwrap_or_default() == new.replace("\r\n", "\n") {
        return;
    }
    event.set(name, if new.is_empty() { vec![] } else { vec![format!("{name}:{}", escape(new))] });
}

/// The trigger of the reminder the app sets: minutes before the start (checked in range).
fn trigger(minutes: i64) -> String {
    format!("-PT{minutes}M")
}

/// An alarm the app manages: one shown on screen, at a time before or at the start. Mail and
/// sound alarms, alarms at a fixed time and those counted from the end are someone else's.
fn managed(alarm: &Component) -> bool {
    let action = alarm.get("ACTION").is_some_and(|a| a.value().trim().eq_ignore_ascii_case("DISPLAY"));
    let Some(trigger) = alarm.get("TRIGGER") else { return false };
    let from_start = trigger.param("RELATED").is_none_or(|r| r.eq_ignore_ascii_case("START"));
    let duration = trigger.param("VALUE").is_none_or(|v| v.eq_ignore_ascii_case("DURATION"));
    let before = trigger.value().trim().starts_with(['-', 'P']);
    action && from_start && duration && before
}

/// `Reminder::None` removes the alarms the app manages; minutes leave one such alarm.
fn set_reminder(event: &mut Component, reminder: Reminder) {
    let wanted = match reminder {
        Reminder::None => None,
        Reminder::Minutes(minutes) => Some(trigger(minutes)),
    };
    let mine: Vec<Component> = event.children("VALARM").into_iter().filter(managed).collect();
    if let (Some(wanted), [one]) = (&wanted, mine.as_slice()) {
        if one.get("TRIGGER").is_some_and(|t| t.value().trim() == wanted) {
            return;
        }
    }
    event.retain_children("VALARM", |alarm| !managed(alarm));
    if let Some(trigger) = wanted {
        let lines = ["BEGIN:VALARM", "ACTION:DISPLAY", "DESCRIPTION:Reminder", &format!("TRIGGER:{trigger}"), "END:VALARM"];
        event.add_child(lines.iter().map(|l| l.to_string()).collect());
    }
}

/// An attendee's or organizer's address, lower case, without `mailto:`.
fn address(line: &Line) -> String {
    let value = line.value().trim();
    let bare = value.get(..7).filter(|s| s.eq_ignore_ascii_case("mailto:")).map_or(value, |_| &value[7..]);
    bare.to_lowercase()
}

/// A value that is no TEXT: control characters dropped, so it cannot start a line.
fn plain(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

/// A new guest's ATTENDEE line.
pub(super) fn attendee(guest: &Guest) -> String {
    let name = guest.name.trim();
    let cn = if name.is_empty() { String::new() } else { format!(";CN={}", zone::param(name)) };
    format!("ATTENDEE{cn};PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:{}", plain(guest.address.trim()))
}

/// The guests, each address once in any case, the first kept.
pub(super) fn distinct(guests: &[Guest]) -> Vec<&Guest> {
    let mut seen = HashSet::new();
    guests.iter().filter(|g| seen.insert(g.address.trim().to_lowercase())).collect()
}

/// The event's attendees become the guests: one who stays keeps their line (and answer), one
/// gone is removed, a new one is added. With guests, an event without an organizer gets one.
fn guests(event: &mut Component, guests: &[Guest], organizer: &str) {
    let wanted = distinct(guests);
    let addresses: HashSet<String> = wanted.iter().map(|g| g.address.trim().to_lowercase()).collect();
    let current: Vec<Line> = event.all("ATTENDEE").into_iter().cloned().collect();
    let had: HashSet<String> = current.iter().map(address).collect();
    let added: Vec<String> = wanted.iter().filter(|g| !had.contains(&g.address.trim().to_lowercase())).map(|g| attendee(g)).collect();
    if added.is_empty() && had.iter().all(|a| addresses.contains(a)) {
        return;
    }
    let kept = current.iter().filter(|l| addresses.contains(&address(l))).map(|l| l.text.clone());
    event.set("ATTENDEE", kept.chain(added).collect());
    if !wanted.is_empty() && event.get("ORGANIZER").is_none() && !organizer.is_empty() {
        event.add(format!("ORGANIZER:mailto:{}", plain(organizer)));
    }
}

/// Sets the start and end in `zone` (or UTC, or as dates), where they differ from the event's.
/// A DURATION is kept while the length is the same. Says whether anything changed.
pub(super) fn set_times(event: &mut Component, current: &VEvent, (start, end): (When, When), zone: Option<&str>) -> bool {
    let mut changed = false;
    if !written_as(&current.start, start, zone) {
        event.set("DTSTART", vec![line("DTSTART", start, zone)]);
        changed = true;
    }
    let length = |a: When, b: When| match (a, b) {
        (When::At(a), When::At(b)) => Some(b - a),
        (When::Day(a), When::Day(b)) => Some((b - a).num_days() * 86_400),
        _ => None,
    };
    let duration = event.get("DTEND").is_none() && event.get("DURATION").is_some();
    let same_length = length(start, end).is_some() && length(start, end) == length(zone::when(&current.start), zone::when(&current.end));
    if duration && same_length {
        return changed;
    }
    if duration || !written_as(&current.end, end, zone) {
        event.set("DURATION", vec![]);
        event.set("DTEND", vec![line("DTEND", end, zone)]);
        changed = true;
    }
    changed
}

/// Sets the event's repeat rule to the preset's (written bare, so it repeats from the start
/// in the start's own zone); `Repeat::None` removes it. Says whether it changed.
pub(super) fn set_rule(event: &mut Component, preset: Repeat) -> bool {
    let rule: Vec<String> = rrule(preset, None).into_iter().collect();
    let current: Vec<String> = event.all("RRULE").iter().map(|l| l.text.clone()).collect();
    if current == rule {
        return false;
    }
    event.set("RRULE", rule);
    true
}

/// One more SEQUENCE: the times or the rule changed (RFC 5546 §2.1.4).
pub(super) fn bump_sequence(event: &mut Component) {
    let sequence = event.get("SEQUENCE").and_then(|l| l.value().trim().parse::<u32>().ok()).unwrap_or(0);
    event.set("SEQUENCE", vec![format!("SEQUENCE:{}", sequence.saturating_add(1))]);
}

/// The draft's start and end.
pub(super) fn draft_times(draft: &EventDraft) -> Option<(When, When)> {
    times((draft.start_utc, draft.end_utc), (draft.start_date.as_deref(), draft.end_date.as_deref()))
}

/// A start and end: UTC seconds, or else dates (YYYY-MM-DD).
pub(super) fn times((start_utc, end_utc): (Option<i64>, Option<i64>), (start, end): (Option<&str>, Option<&str>)) -> Option<(When, When)> {
    let day = |d: Option<&str>| chrono::NaiveDate::parse_from_str(d?, "%Y-%m-%d").ok();
    match (start_utc, end_utc) {
        (Some(start), Some(end)) => Some((When::At(start), When::At(end))),
        _ => Some((When::Day(day(start)?), When::Day(day(end)?))),
    }
}

/// Whether HankoMail can tell when a time happens: UTC, a date, or a wall time in a zone the
/// database knows. A floating time, or one in a zone only the object's VTIMEZONE names, not.
pub(super) fn readable(event: &VEvent) -> bool {
    [&event.start, &event.end].into_iter().all(placed)
}

/// Whether one time can be placed (see `readable`).
pub(super) fn placed(time: &ical::Time) -> bool {
    !matches!(time, ical::Time::Local { .. }) || zone::zone_of(time).is_some()
}

/// Whether the event repeats: a rule or extra dates.
pub(super) fn repeats(event: &Component) -> bool {
    event.get("RRULE").is_some() || event.get("RDATE").is_some()
}

/// Sets the user's own answer on each of their ATTENDEE lines, without the request to reply;
/// every other parameter stays. Says whether the user is a guest.
pub(super) fn answer(event: &mut Component, me: &[String], response: EventResponse) -> bool {
    let partstat = match response {
        EventResponse::Accepted => "ACCEPTED",
        EventResponse::Tentative => "TENTATIVE",
        EventResponse::Declined => "DECLINED",
        EventResponse::NeedsAction => "NEEDS-ACTION",
    };
    let lines: Vec<Line> = event.all("ATTENDEE").into_iter().cloned().collect();
    if !lines.iter().any(|l| me.contains(&address(l))) {
        return false;
    }
    let rewritten = lines.iter().map(|line| match me.contains(&address(line)) {
        false => line.text.clone(),
        true => {
            let (parts, value) = line.head();
            let dropped = |p: &&str| {
                let key = p.split_once('=').map(|(k, v)| (k.trim().to_ascii_uppercase(), v.trim().to_ascii_uppercase()));
                matches!(key.as_ref().map(|(k, v)| (k.as_str(), v.as_str())), Some(("PARTSTAT", _)) | Some(("RSVP", "TRUE")))
            };
            let kept: Vec<&str> = parts.iter().filter(|p| !dropped(p)).copied().collect();
            format!("{};PARTSTAT={partstat}:{value}", kept.join(";"))
        }
    });
    event.set("ATTENDEE", rewritten.collect());
    true
}

/// The original time of an instance, from the RECURRENCE-ID in its cache key: UTC or a date.
pub(super) fn recurrence(id: &str) -> Option<When> {
    if let Some(utc) = id.strip_suffix('Z') {
        let at = chrono::NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").ok()?;
        return Some(When::At(at.and_utc().timestamp()));
    }
    chrono::NaiveDate::parse_from_str(id, "%Y%m%d").ok().map(When::Day)
}


/// A date or time property (EXDATE, RECURRENCE-ID) with each value moved as the series' start
/// moved from `from` to `to`, by wall time in the master's `zone` (R-37). Each value keeps its
/// form (a date, UTC, or a wall time in its own TZID) and the line its parameters; a value of
/// another kind than the start stays as it is.
pub(super) fn shifted_line(property: &Line, from: When, to: When, zone: Option<&str>) -> String {
    let (parts, value) = property.head();
    let date = property.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    let tzid = property.param("TZID").filter(|z| zone::known(z));
    let moved: Vec<String> = value
        .split(',')
        .map(|v| shifted_value(v.trim(), date, tzid.as_deref(), (from, to), zone).unwrap_or_else(|| v.to_string()))
        .collect();
    format!("{}:{}", parts.join(";"), moved.join(","))
}

fn shifted_value(value: &str, date: bool, tzid: Option<&str>, (from, to): (When, When), zone: Option<&str>) -> Option<String> {
    if date || value.len() == 8 {
        let day = chrono::NaiveDate::parse_from_str(value, "%Y%m%d").ok()?;
        let When::Day(day) = shifted(When::Day(day), from, to, zone)? else { return None };
        return Some(day.format("%Y%m%d").to_string());
    }
    let (wall, utc) = match value.strip_suffix('Z') {
        Some(utc) => (utc, true),
        None => (value, false),
    };
    let wall = chrono::NaiveDateTime::parse_from_str(wall, "%Y%m%dT%H%M%S").ok()?;
    let at = match tzid.filter(|_| !utc) {
        Some(own) => zone::instant(wall, own)?,
        None => wall.and_utc().timestamp(),
    };
    let When::At(at) = shifted(When::At(at), from, to, zone)? else { return None };
    Some(match (utc, tzid) {
        (true, _) => zone::utc(at),
        (false, Some(own)) => local_time(at, own)?.format("%Y%m%dT%H%M%S").to_string(),
        (false, None) => chrono::DateTime::from_timestamp(at, 0)?.naive_utc().format("%Y%m%dT%H%M%S").to_string(),
    })
}
