//! CalDAV writes (RFC 4791): create, change and delete an event, and answer an invitation.
//!
//! The cached instances are expansions, not what the server stores, so a change GETs the
//! object and patches it: only the lines the draft changes are replaced, and every other line
//! (time zones, alarms, rules, excluded days, X- properties, other instances) stays as the
//! server wrote it. Each write is conditional (`If-None-Match: *` or `If-Match`), goes only to
//! the account's calendar home on its server, and never follows a redirect. A scheduling server sends the
//! invitations and replies itself.
//!
//! An event is named by its cache key (`instance_key`): the object's path, and for an instance
//! of a series `#` and its RECURRENCE-ID (UTC, or a date).

use reqwest::header::{CONTENT_TYPE, ETAG, IF_MATCH, IF_NONE_MATCH};
use reqwest::{Method, StatusCode, Url};

use super::caldav::Dav;
use super::model::{EventDraft, EventResponse, Reminder, Visibility, WriteScope};
use super::remote::{local_time, place_video_link, read_capped, rrule, MAX_PAGE_BYTES};
use crate::db::EventRow;
use crate::error::{Error, Result};
use crate::ical::{self, Attendee, Time, VEvent};

mod object;
mod patch;
mod scope;
mod zone;

use object::{spans, Component, Line};
use scope::{add_timezone, master, override_of, series, single, this_instance, Times};
use zone::{zone_of, When};

/// What a write answers when the object changed on the server since it was read.
pub const CHANGED: &str = "This event changed on the server. It was refreshed; try again.";
/// What a write with guests answers on a calendar whose server sends no invitations.
pub const NO_INVITATIONS: &str = "This calendar server does not send invitations, so guests cannot be added here.";
/// What a time change answers on an event whose times HankoMail cannot place.
const UNREADABLE_ZONE: &str =
    "This event uses a time zone HankoMail cannot read, so its time cannot be changed here. Change it in the app that created it.";
/// What a write to one instance answers when an override's RECURRENCE-ID cannot be placed:
/// HankoMail cannot tell whether one of them is this instance.
const UNREADABLE_INSTANCE: &str =
    "This event uses a time zone HankoMail cannot read, so one of its days cannot be changed or deleted here. Change it in the app that created it.";
/// The longest reminder the app sets: four weeks before the start, in minutes.
const MAX_REMINDER: i64 = 4 * 7 * 24 * 60;
const ICS: &str = "text/calendar; charset=utf-8";

fn host(url: &Url) -> &str {
    url.host_str().unwrap_or_default()
}

/// A write's outcome from its status. A redirect is not followed: it fails as a refusal.
fn outcome(url: &Url, status: StatusCode) -> Result<()> {
    match status {
        status if status.is_success() => Ok(()),
        StatusCode::PRECONDITION_FAILED => Err(Error(CHANGED.into())),
        StatusCode::UNAUTHORIZED => Err(Error(format!("{} did not accept this account's password.", host(url)))),
        status => Err(Error(format!("{} refused the request ({status}).", host(url)))),
    }
}

fn unreadable(url: &Url) -> Error {
    Error(format!("{} sent an event this app cannot read, so it was not changed.", host(url)))
}

/// `href` on the server, refused unless it is inside the account's calendar home: a write
/// goes nowhere else on the server.
fn in_home(dav: &Dav, href: &str) -> Result<Url> {
    let url = dav.on_server(href)?;
    let home = dav.on_server(dav.home())?;
    let base = format!("{}/", decoded(home.path()).trim_end_matches('/'));
    let path = decoded(url.path());
    let inside = path.strip_prefix(&base).is_some_and(|rest| !rest.is_empty() && !rest.split('/').any(|s| s == ".." || s == "."));
    if !inside {
        return Err(Error(format!("{} named an address outside this account's calendars, so it was not changed.", host(&url))));
    }
    Ok(url)
}

/// A path with its `%XX` escapes decoded, so two spellings of one path compare the same.
fn decoded(path: &str) -> String {
    let bytes = path.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(bytes.len()), 0);
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).filter(|h| h.iter().all(u8::is_ascii_hexdigit));
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The object at `href` as the server holds it, and its ETag.
async fn fetch(dav: &Dav, href: &str) -> Result<(Url, Vec<Line>, String)> {
    let url = in_home(dav, href)?;
    let response = dav.request(Method::GET, &url, &[], String::new(), false).await?;
    outcome(&url, response.status())?;
    let etag = response.headers().get(ETAG).and_then(|e| e.to_str().ok()).map(str::to_string);
    let body = read_capped(response, MAX_PAGE_BYTES).await?;
    let text = String::from_utf8(body).map_err(|_| unreadable(&url))?;
    let etag = etag.ok_or_else(|| Error(format!("{} did not say which version of the event it holds, so it was not changed.", host(&url))))?;
    Ok((url, object::read(&text), etag))
}

/// Writes the object back, only if it is still the version read.
async fn put(dav: &Dav, url: &Url, lines: &[Line], etag: &str) -> Result<()> {
    let headers = [(IF_MATCH.as_str(), etag), (CONTENT_TYPE.as_str(), ICS)];
    let response = dav.request(Method::PUT, url, &headers, object::text(lines), false).await?;
    outcome(url, response.status())
}

/// A draft with guests is refused where the server sends no invitations, and a reminder must
/// be from 0 minutes to 4 weeks before the start.
fn checked(draft: &EventDraft, can_invite: bool) -> Result<()> {
    if !can_invite && !draft.guests.is_empty() {
        return Err(Error(NO_INVITATIONS.into()));
    }
    if let Some(Reminder::Minutes(minutes)) = draft.reminder_minutes {
        if !(0..=MAX_REMINDER).contains(&minutes) {
            return Err(Error("A reminder can be from 0 minutes to 4 weeks before the event.".into()));
        }
    }
    let far = |when: When| !ical::in_range(&match when {
        When::At(at) => Time::Utc(at),
        When::Day(day) => Time::Date(day),
    });
    if patch::draft_times(draft).is_some_and(|(start, end)| far(start) || far(end)) {
        return Err(Error("The event's time is not valid.".into()));
    }
    Ok(())
}

/// The object's path and, for an instance of a series, its original time.
fn instance(key: &str) -> Result<(&str, Option<When>)> {
    match key.split_once('#') {
        None => Ok((key, None)),
        Some((href, id)) => Ok((href, Some(patch::recurrence(id).ok_or_else(|| Error("This event's instance is not known.".into()))?))),
    }
}

/// The account's address, named as organizer: never a username that is no address.
fn organizer(dav: &Dav) -> &str {
    dav.me().iter().find(|a| a.contains('@')).map(String::as_str).unwrap_or_default()
}

/// A new random UID (UUID version 4).
fn new_uid() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| Error(format!("No random numbers available: {e}")))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]))
}

/// Creates the event in the calendar at `calendar` (its path). Answers the new object's path.
pub async fn create(dav: &Dav, calendar: &str, can_invite: bool, draft: &EventDraft) -> Result<String> {
    checked(draft, can_invite)?;
    let uid = new_uid()?;
    let folder = in_home(dav, &format!("{}/", calendar.trim_end_matches('/')))?;
    let url = folder.join(&format!("{uid}.ics")).map_err(|_| Error("The calendar's address is not valid.".into()))?;
    let body = new_object(draft, &uid, organizer(dav))?;
    let headers = [(IF_NONE_MATCH.as_str(), "*"), (CONTENT_TYPE.as_str(), ICS)];
    let response = dav.request(Method::PUT, &url, &headers, body, false).await?;
    outcome(&url, response.status())?;
    Ok(url.path().to_string())
}

/// A new object for the draft, through `ical::write`. A single timed event is written in UTC;
/// a repeating one in its own zone, with that zone's VTIMEZONE, so it repeats on the local
/// weekday and keeps its local hour (R-35). A zone the database does not know: UTC.
fn new_object(draft: &EventDraft, uid: &str, organizer: &str) -> Result<String> {
    let (start, end) = patch::draft_times(draft).ok_or_else(|| Error("The event needs a start and an end.".into()))?;
    let rule = draft.repeat.and_then(|preset| rrule(preset, None));
    let zone = Some(draft.zone.as_str()).filter(|z| rule.is_some() && matches!(start, When::At(_)) && zone::known(z));
    let time = |when: When| match (when, zone) {
        (When::Day(day), _) => Some(Time::Date(day)),
        (When::At(at), Some(zone)) => Some(Time::Local { date_time: local_time(at, zone)?, zone: Some(zone.to_string()) }),
        (When::At(at), None) => Some(Time::Utc(at)),
    };
    let bad = || Error("The event's time is not valid.".to_string());
    let (location, description) = place_video_link(&draft.video_url, &draft.location, Some(draft.description.as_deref().unwrap_or_default()));
    let some = |text: &str| Some(text.to_string()).filter(|t| !t.is_empty());
    let guests = patch::distinct(&draft.guests);
    let person = |address: &str, name: &str, partstat: Option<&str>| Attendee { address: address.trim().to_string(), name: some(name.trim()), partstat: partstat.map(String::from) };
    let event = VEvent {
        uid: uid.to_string(),
        summary: some(&draft.title),
        start: time(start).ok_or_else(bad)?,
        end: time(end).ok_or_else(bad)?,
        location: some(&location),
        description: description.as_deref().and_then(some),
        status: None,
        transp: (!draft.busy).then(|| "TRANSPARENT".to_string()),
        class: draft.visibility.filter(|v| *v == Visibility::Private).map(|_| "PRIVATE".to_string()),
        organizer: (!guests.is_empty() && !organizer.is_empty()).then(|| person(organizer, "", None)),
        attendees: guests.iter().map(|g| person(&g.address, &g.name, Some("NEEDS-ACTION"))).collect(),
        recurrence_id: None,
    };
    let mut text = ical::write(&event, rule.as_deref().map(|r| r.trim_start_matches("RRULE:")));
    if let Some(Reminder::Minutes(minutes)) = draft.reminder_minutes {
        let alarm = ["BEGIN:VALARM", "ACTION:DISPLAY", "DESCRIPTION:Reminder", &format!("TRIGGER:-PT{minutes}M"), "END:VALARM"];
        text = text.replacen("END:VEVENT\r\n", &format!("{}END:VEVENT\r\n", crlf(&alarm.map(String::from))), 1);
    }
    if let (Some(zone), When::At(at)) = (zone, start) {
        let timezone = zone::vtimezone(zone, at).ok_or_else(bad)?;
        text = text.replacen("BEGIN:VEVENT\r\n", &format!("{}BEGIN:VEVENT\r\n", crlf(&timezone)), 1);
    }
    Ok(text)
}

fn crlf(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{}\r\n", ical::fold(l))).collect()
}

/// The object's VEVENTs, each read; none of them may be unreadable.
fn events(url: &Url, lines: &[Line]) -> Result<Vec<((usize, usize), Component, VEvent)>> {
    let mut found = Vec::new();
    for (b, e) in spans(lines, "VEVENT") {
        let component = Component { lines: lines[b..=e].to_vec() };
        let event = patch::read(&component).ok_or_else(|| unreadable(url))?;
        found.push(((b, e), component, event));
    }
    Ok(found)
}

/// The cached instance a change starts from: its key and version, and its times as the app
/// showed them (UTC seconds, or dates for an all-day one), as the server expanded them.
pub struct Cached<'a> {
    pub key: &'a str,
    pub etag: Option<&'a str>,
    pub start_utc: Option<i64>,
    pub end_utc: Option<i64>,
    pub start_date: Option<&'a str>,
    pub end_date: Option<&'a str>,
}

impl<'a> Cached<'a> {
    pub fn of(row: &'a EventRow) -> Cached<'a> {
        Cached {
            key: &row.instance_key,
            etag: Some(&row.etag).filter(|e| !e.is_empty()).map(String::as_str),
            start_utc: row.start_utc,
            end_utc: row.end_utc,
            start_date: row.start_date.as_deref(),
            end_date: row.end_date.as_deref(),
        }
    }
}

/// Changes the event to the draft: one instance of a series (`This`, an override), the whole
/// series (its master; a time change moves it by as much as the instance moved), or a single
/// event. Nothing is written when the object changed since the event was cached.
pub async fn update(dav: &Dav, cached: &Cached<'_>, draft: &EventDraft, scope: WriteScope, can_invite: bool) -> Result<()> {
    checked(draft, can_invite)?;
    let (key, etag) = (cached.key, cached.etag);
    let (href, id) = instance(key)?;
    let unknown = || Error("This event's time is not known.".to_string());
    let seen = patch::times((cached.start_utc, cached.end_utc), (cached.start_date, cached.end_date)).ok_or_else(unknown)?;
    let times = Times::new(seen, patch::draft_times(draft).ok_or_else(unknown)?, &draft.zone);
    let (url, mut lines, current) = fetch(dav, href).await?;
    if etag.is_some_and(|cached| cached != current) {
        return Err(Error(CHANGED.into()));
    }
    let organizer = organizer(dav);
    let found = events(&url, &lines)?;
    let new_zone = match (id, scope) {
        (Some(id), WriteScope::This) => this_instance(&mut lines, &found, (id, times), draft, organizer, &url)?,
        (Some(id), WriteScope::Series) => series(&mut lines, &found, (id, times), draft, organizer, &url)?,
        (None, _) => single(&mut lines, &found, times, draft, organizer, &url)?,
    };
    if let Some((zone, from)) = new_zone {
        add_timezone(&mut lines, &zone, from);
    }
    put(dav, &url, &lines, &current).await
}

/// Deletes one instance (an excluded day on the master, and its override if any) or the
/// whole object, only if it is still the version cached (`etag`). One already gone is done.
pub async fn delete(dav: &Dav, key: &str, etag: Option<&str>, scope: WriteScope) -> Result<()> {
    let (href, id) = instance(key)?;
    if let (Some(id), WriteScope::This) = (id, scope) {
        let (url, mut lines, current) = fetch(dav, href).await?;
        if etag.is_some_and(|cached| cached != current) {
            return Err(Error(CHANGED.into()));
        }
        exclude(&mut lines, id, &url)?;
        return put(dav, &url, &lines, &current).await;
    }
    let url = in_home(dav, href)?;
    let etag = match etag {
        Some(etag) => etag.to_string(),
        None => fetch(dav, href).await?.2,
    };
    let response = dav.request(Method::DELETE, &url, &[(IF_MATCH.as_str(), &etag)], String::new(), false).await?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(());
    }
    outcome(&url, response.status())
}

/// The instance at `id` leaves the series: an EXDATE on the master, in the form of its start,
/// and its override removed.
fn exclude(lines: &mut Vec<Line>, id: When, url: &Url) -> Result<()> {
    let found = events(url, lines)?;
    let (master_span, component, master) = master(&found, url)?;
    let mut component = component.clone();
    component.add(zone::line("EXDATE", id, zone_of(&master.start)));
    let gone = override_of(&found, id)?.map(|(span, ..)| *span);
    let mut edits: Vec<((usize, usize), Option<Component>)> = vec![(*master_span, Some(component))];
    edits.extend(gone.map(|span| (span, None)));
    edits.sort_by_key(|(span, _)| std::cmp::Reverse(*span));
    for ((b, e), with) in edits {
        lines.splice(b..=e, with.map(|c| c.lines).unwrap_or_default());
    }
    Ok(())
}

/// Answers an invitation: the user's own PARTSTAT changes on each VEVENT of the object, and
/// nothing else. A day the user answered apart from the series (any answer but needs action,
/// delegated as well) keeps that answer, unless it is the day answered from; a day not answered
/// takes it.
/// A scheduling server sends the reply to the organizer.
pub async fn respond(dav: &Dav, key: &str, response: EventResponse) -> Result<()> {
    let (href, id) = instance(key)?;
    let (url, mut lines, current) = fetch(dav, href).await?;
    let found = events(&url, &lines)?;
    let series = found.iter().find(|(_, _, e)| e.recurrence_id.is_none()).and_then(|(_, _, e)| patch::my_answer(e, dav.me()));
    let mut answered = false;
    for ((b, e), component, event) in found.into_iter().rev() {
        let other_day = event.recurrence_id.as_ref().is_some_and(|r| Some(zone::when(r)) != id);
        let own = patch::my_answer(&event, dav.me()).filter(|a| patch::answered(a));
        if other_day && series.is_some() && own.is_some() && own != series {
            continue;
        }
        let mut component = component;
        if patch::answer(&mut component, dav.me(), response) {
            answered = true;
            lines.splice(b..=e, component.lines);
        }
    }
    if !answered {
        return Err(Error("You are not a guest of this event.".into()));
    }
    put(dav, &url, &lines, &current).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::zone::when;
    use crate::calendar::caldav::Login;
    use crate::calendar::model::{Guest, Repeat};
    use crate::calendar::remote::stand_in::{serve, status, Reply};

    const WORK: &str = "/dav/calendars/sam/work/";
    const PLANNING: &str = "/dav/calendars/sam/work/planning.ics";
    /// Tue 2026-12-22 09:00 in Berlin, an instance of the standup.
    const DEC_22: &str = "/dav/calendars/sam/work/standup.ics#20261222T080000Z";
    /// Tue 2026-12-15 09:00 in Berlin: the instance the object already moves.
    const DEC_15: &str = "/dav/calendars/sam/work/standup.ics#20261215T080000Z";
    const AT_22: i64 = 1_797_926_400; // 2026-12-22 08:00:00 UTC
    const AT_15: i64 = 1_797_321_600; // 2026-12-15 08:00:00 UTC

    fn ics(lines: &[&str]) -> String {
        lines.iter().map(|l| format!("{l}\r\n")).collect()
    }

    fn standup() -> String {
        ics(&[
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "PRODID:-//Example//Made-up//EN",
            "X-WR-CALNAME:Work",
            "BEGIN:VTIMEZONE",
            "TZID:Europe/Berlin",
            "BEGIN:STANDARD",
            "DTSTART:19701025T030000",
            "RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU",
            "TZOFFSETFROM:+0200",
            "TZOFFSETTO:+0100",
            "TZNAME:CET",
            "END:STANDARD",
            "BEGIN:DAYLIGHT",
            "DTSTART:19700329T020000",
            "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU",
            "TZOFFSETFROM:+0100",
            "TZOFFSETTO:+0200",
            "TZNAME:CEST",
            "END:DAYLIGHT",
            "END:VTIMEZONE",
            "BEGIN:VEVENT",
            "UID:standup-1",
            "DTSTAMP:20261101T120000Z",
            "DTSTART;TZID=Europe/Berlin:20261201T090000",
            "DTEND;TZID=Europe/Berlin:20261201T091500",
            "RRULE:FREQ=WEEKLY;UNTIL=20271231T235959Z",
            "EXDATE;TZID=Europe/Berlin:20261208T090000",
            "SUMMARY:Standup",
            "LOCATION:Room 4",
            "DESCRIPTION:A long made-up description, longer than seventy-five octets, s",
            " o the server folded it.",
            "CATEGORIES:WORK,DAILY",
            "X-MADEUP-COLOUR:teal",
            "ORGANIZER;CN=Lee:mailto:lee@example.test",
            "ATTENDEE;CN=Lee;PARTSTAT=ACCEPTED;ROLE=CHAIR;CUTYPE=INDIVIDUAL;X-MADEUP=1:m",
            " ailto:lee@example.test",
            "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE;ROLE=REQ-PARTICIPANT:mailto:Sam@Example.test",
            "SEQUENCE:2",
            "BEGIN:VALARM",
            "ACTION:DISPLAY",
            "DESCRIPTION:Reminder",
            "TRIGGER:-PT10M",
            "END:VALARM",
            "BEGIN:VALARM",
            "ACTION:EMAIL",
            "SUMMARY:Made-up mail alarm",
            "DESCRIPTION:Made-up",
            "ATTENDEE:mailto:sam@example.test",
            "TRIGGER:-PT1H",
            "END:VALARM",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:standup-1",
            "DTSTAMP:20261101T120000Z",
            "RECURRENCE-ID;TZID=Europe/Berlin:20261215T090000",
            "DTSTART;TZID=Europe/Berlin:20261215T100000",
            "DTEND;TZID=Europe/Berlin:20261215T101500",
            "SUMMARY:Standup (moved)",
            "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.test",
            "END:VEVENT",
            "END:VCALENDAR",
        ])
    }

    fn planning() -> String {
        ics(&[
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "PRODID:-//Example//Made-up//EN",
            "BEGIN:VEVENT",
            "UID:planning-1",
            "DTSTAMP:20261101T120000Z",
            "DTSTART:20261215T090000Z",
            "DTEND:20261215T100000Z",
            "SUMMARY:Planning",
            "DESCRIPTION:Bring the made-up notes",
            "CLASS:PRIVATE",
            "X-MADEUP:keep",
            "BEGIN:VALARM",
            "ACTION:DISPLAY",
            "DESCRIPTION:Reminder",
            "TRIGGER:-PT10M",
            "END:VALARM",
            "BEGIN:VALARM",
            "ACTION:EMAIL",
            "SUMMARY:Made-up mail alarm",
            "DESCRIPTION:Made-up",
            "ATTENDEE:mailto:sam@example.test",
            "TRIGGER:-PT1H",
            "END:VALARM",
            "END:VEVENT",
            "END:VCALENDAR",
        ])
    }

    fn got(object: &str) -> Reply {
        Reply { status: "200 OK", headers: "ETag: \"e1\"\r\n".into(), body: object.to_string() }
    }

    fn done() -> Reply {
        status("204 No Content", "")
    }

    fn dav(base: &str) -> Dav {
        let login = Login { user: "sam@example.test".into(), password: "made-up-pass".into() };
        Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login, None).unwrap()
    }

    /// A draft that changes nothing it may leave open: no guests, busy, no repeat change.
    fn draft(start: i64, end: i64, title: &str) -> EventDraft {
        EventDraft {
            calendar_id: 1,
            title: title.into(),
            start_utc: Some(start),
            end_utc: Some(end),
            start_date: None,
            end_date: None,
            zone: "Europe/Berlin".into(),
            repeat: None,
            guests: vec![],
            guests_can_invite: None,
            video_url: String::new(),
            location: String::new(),
            reminder_minutes: None,
            description: None,
            visibility: None,
            busy: true,
        }
    }

    /// The standup's own guests, as the edit form sends them back.
    /// The Dec 15 day of `standup()`, from its title to its end.
    const DAY_AS_OPENED: &str = "SUMMARY:Standup (moved)\r\nATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.test\r\nEND:VEVENT";

    /// That day after a `standup_draft` series edit made from it: Room 4 and Lee added.
    fn day_as_drafted(title: &str) -> String {
        let lee = "ATTENDEE;CN=Lee;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:lee@example.test";
        format!("SUMMARY:{title}\r\nATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.test\r\n{lee}\r\nLOCATION:Room 4\r\nORGANIZER:mailto:lee@example.test\r\nEND:VEVENT")
    }

    fn standup_draft(start: i64, end: i64, title: &str) -> EventDraft {
        let guest = |address: &str, name: &str| Guest { address: address.into(), name: name.into() };
        EventDraft { location: "Room 4".into(), guests: vec![guest("lee@example.test", "Lee"), guest("sam@example.test", "Sam")], ..draft(start, end, title) }
    }

    /// The cached instance, with the times the app showed for it.
    fn seen<'a>(key: &'a str, etag: Option<&'a str>) -> Cached<'a> {
        let timed = |start: i64, minutes: i64| (Some(start), Some(start + minutes * 60));
        let ((start_utc, end_utc), (start_date, end_date)) = match key {
            DEC_22 => (timed(AT_22, 15), (None, None)),
            DEC_15 => (timed(AT_15 + 3600, 15), (None, None)),
            PLANNING => (timed(1_797_325_200, 60), (None, None)),
            REVIEW_25 => (timed(AT_25, 30), (None, None)),
            "/dav/calendars/sam/work/standup.ics#20270629T070000Z" => (timed(1_814_252_400, 15), (None, None)),
            "/dav/calendars/sam/work/review.ics#20270320T080000Z" => (timed(AT_25 - 5 * 86_400, 30), (None, None)),
            "/dav/calendars/sam/work/gym.ics#20261222" => ((None, None), (Some("2026-12-22"), Some("2026-12-23"))),
            other => panic!("no cached times for {other}"),
        };
        Cached { key, etag, start_utc, end_utc, start_date, end_date }
    }

    fn body(request: &str) -> &str {
        request.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or_default()
    }

    fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
        let head = request.split_once("\r\n\r\n").map_or(request, |(h, _)| h);
        head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()))
    }

    /// The object written by an update: GET, then PUT.
    async fn written(object: &str, write: impl AsyncFnOnce(&Dav) -> Result<()>) -> String {
        let (base, server) = serve(vec![got(object), done()]).await;
        write(&dav(&base)).await.unwrap();
        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("GET "), "{}", requests[0]);
        assert!(requests[1].starts_with("PUT "), "{}", requests[1]);
        assert_eq!(header(&requests[1], "if-match"), Some("\"e1\""));
        assert_eq!(header(&requests[1], "content-type"), Some("text/calendar; charset=utf-8"));
        body(&requests[1]).to_string()
    }

    #[tokio::test]
    async fn patching_keeps_every_line_it_does_not_change() {
        let edit = standup_draft(AT_22, AT_22 + 900, "Standup v2");
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_22, Some("\"e1\"")), &edit, WriteScope::Series, true).await).await;
        assert_eq!(put, standup().replace("SUMMARY:Standup\r\n", "SUMMARY:Standup v2\r\n"));
        // A guest added: the others' lines stay as the server folded them.
        let mut edit = standup_draft(AT_22, AT_22 + 900, "Standup");
        edit.guests.push(Guest { address: "kim@example.test".into(), name: "Kim".into() });
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_22, None), &edit, WriteScope::Series, true).await).await;
        let sam = "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE;ROLE=REQ-PARTICIPANT:mailto:Sam@Example.test\r\n";
        let kim = "ATTENDEE;CN=Kim;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:kim@example.test\r\n";
        assert_eq!(put, standup().replace(sam, &format!("{sam}{kim}")));
        // A single event: the title only, with the alarms, the class and the X- line kept.
        let edit = EventDraft { description: Some("Bring the made-up notes".into()), ..draft(1_797_325_200, 1_797_328_800, "Planning 2") };
        let put = written(&planning(), async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        assert_eq!(put, planning().replace("SUMMARY:Planning\r\n", "SUMMARY:Planning 2\r\n"));
    }

    #[tokio::test]
    async fn a_value_with_a_newline_cannot_add_a_property() {
        let hostile = "Lunch\r\nATTENDEE:mailto:mallory@example.test\rX-INJECTED:1\nEND:VEVENT";
        let mut edit = draft(1_797_325_200, 1_797_328_800, hostile);
        edit.location = "Caf\u{e9}\nX-INJECTED:2".into();
        edit.description = Some("one\r\ntwo\u{0}".into());
        edit.guests = vec![Guest { address: "kim@example.test\r\nX-INJECTED:3".into(), name: "Kim\"\r\nX-INJECTED:4;\u{7}".into() }];
        let put = written(&planning(), async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        let (base, server) = serve(vec![status("201 Created", "")]).await;
        create(&dav(&base), WORK, true, &edit).await.unwrap();
        let created = body(&server.await.unwrap()[0]).to_string();
        for object in [put, created] {
            let lines = object::read(&object);
            assert!(lines.iter().all(|l| !l.name().starts_with("X-INJECTED")), "{object}");
            assert_eq!(lines.iter().filter(|l| l.name() == "END" && l.value() == "VEVENT").count(), 1, "{object}");
            let attendees: Vec<&Line> = lines.iter().filter(|l| l.name() == "ATTENDEE" && !l.value().contains("sam@")).collect();
            assert_eq!(attendees.len(), 1, "{object}");
            assert!(!object.contains('\u{0}') && !object.contains('\u{7}'));
            let event = &ical::parse(&object).unwrap()[0];
            assert_eq!(event.summary.as_deref(), Some("Lunch\nATTENDEE:mailto:mallory@example.test\rX-INJECTED:1\nEND:VEVENT".replace('\r', "").as_str()));
            assert_eq!(event.location.as_deref(), Some("Caf\u{e9}\nX-INJECTED:2"));
            assert_eq!(event.attendees.iter().filter(|a| a.address.starts_with("kim@")).count(), 1);
        }
    }

    #[tokio::test]
    async fn editing_one_instance_adds_an_override() {
        let edit = standup_draft(AT_22 + 3600, AT_22 + 5400, "Standup (late)");
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_22, Some("\"e1\"")), &edit, WriteScope::This, true).await).await;
        let original = standup();
        let kept = original.strip_suffix("END:VCALENDAR\r\n").unwrap();
        assert!(put.starts_with(kept), "the master and the other override are untouched");
        let added = &put[kept.len()..];
        let lines: Vec<String> = object::read(added).into_iter().map(|l| l.text).collect();
        let has = |line: &str| lines.iter().any(|l| l == line);
        assert!(has("RECURRENCE-ID;TZID=Europe/Berlin:20261222T090000"), "{added}");
        assert!(has("DTSTART;TZID=Europe/Berlin:20261222T100000") && has("DTEND;TZID=Europe/Berlin:20261222T103000"), "{added}");
        assert!(has("SUMMARY:Standup (late)") && has("SEQUENCE:3") && has("CATEGORIES:WORK,DAILY") && has("X-MADEUP-COLOUR:teal"), "{added}");
        assert!(has("TRIGGER:-PT10M") && has("ACTION:EMAIL"), "the alarms come along");
        assert!(!lines.iter().any(|l| l.starts_with("RRULE") || l.starts_with("EXDATE")), "{added}");
        assert_eq!(lines.last().map(String::as_str), Some("END:VCALENDAR"));
        // The instance the object already moves: its override changes, in place.
        let edit = EventDraft { location: String::new(), guests: vec![Guest { address: "Sam@example.test".into(), name: "Sam".into() }], ..draft(AT_15 + 3600, AT_15 + 4500, "Standup (moved again)") };
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::This, true).await).await;
        assert_eq!(put, standup().replace("SUMMARY:Standup (moved)\r\n", "SUMMARY:Standup (moved again)\r\n"));
    }

    #[tokio::test]
    async fn editing_the_series_shifts_the_master() {
        // The 22 December instance moves from 09:00 to 10:30 Berlin time: so does every one.
        let mut edit = standup_draft(AT_22 + 5400, AT_22 + 6300, "Standup");
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_22, Some("\"e1\"")), &edit, WriteScope::Series, true).await).await;
        let expected = standup()
            .replace("DTSTART;TZID=Europe/Berlin:20261201T090000", "DTSTART;TZID=Europe/Berlin:20261201T103000")
            .replace("DTEND;TZID=Europe/Berlin:20261201T091500", "DTEND;TZID=Europe/Berlin:20261201T104500")
            .replace("SEQUENCE:2", "SEQUENCE:3")
            .replace("EXDATE;TZID=Europe/Berlin:20261208T090000", "EXDATE;TZID=Europe/Berlin:20261208T103000")
            .replace("RECURRENCE-ID;TZID=Europe/Berlin:20261215T090000", "RECURRENCE-ID;TZID=Europe/Berlin:20261215T103000");
        assert_eq!(put, expected, "the rule kept; the excluded day and the override move with the series (R-37)");
        // A new preset replaces the rule only; the moved instance counts from where it is now.
        edit = EventDraft { repeat: Some(Repeat::Daily), ..standup_draft(AT_15 + 3600, AT_15 + 4500, "Standup") };
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::Series, true).await).await;
        let expected = standup().replace("RRULE:FREQ=WEEKLY;UNTIL=20271231T235959Z", "RRULE:FREQ=DAILY").replace("SEQUENCE:2", "SEQUENCE:3").replace(DAY_AS_OPENED, &day_as_drafted("Standup"));
        assert_eq!(put, expected, "the title, place and guest the form changed on that day reach it too");
        // In summer (Berlin at +02:00) a one-hour move is still one hour of local time.
        let july = 1_814_252_400; // 2027-06-29 07:00:00 UTC, 09:00 in Berlin
        let edit = standup_draft(july + 3600, july + 4500, "Standup");
        let key = "/dav/calendars/sam/work/standup.ics#20270629T070000Z";
        let put = written(&standup(), async |dav| update(dav, &seen(key, None), &edit, WriteScope::Series, true).await).await;
        assert!(put.contains("DTSTART;TZID=Europe/Berlin:20261201T100000\r\n"), "{put}");
        // A series cannot turn all-day from one instance.
        let all_day = EventDraft { start_utc: None, end_utc: None, start_date: Some("2026-12-22".into()), end_date: Some("2026-12-23".into()), ..standup_draft(0, 0, "Standup") };
        let (base, server) = serve(vec![got(&standup())]).await;
        let error = update(&dav(&base), &seen(DEC_22, None), &all_day, WriteScope::Series, true).await.err().unwrap();
        assert_eq!(error.0, "All events of a series cannot change between all-day and timed. Change this event only.");
        assert_eq!(server.await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn deleting_one_instance_adds_an_exdate() {
        let put = written(&standup(), async |dav| delete(dav, DEC_22, Some("\"e1\""), WriteScope::This).await).await;
        let expected = standup().replace("SEQUENCE:2\r\n", "SEQUENCE:2\r\nEXDATE;TZID=Europe/Berlin:20261222T090000\r\n");
        assert_eq!(put, expected, "a new EXDATE after the master's other lines; the old one kept");
        // The moved instance: its override goes too.
        let put = written(&standup(), async |dav| delete(dav, DEC_15, None, WriteScope::This).await).await;
        assert!(put.contains("EXDATE;TZID=Europe/Berlin:20261215T090000\r\n"), "{put}");
        assert!(!put.contains("Standup (moved)") && put.matches("BEGIN:VEVENT").count() == 1, "{put}");
        // An all-day series takes a date.
        let all_day = standup().replace("DTSTART;TZID=Europe/Berlin:20261201T090000", "DTSTART;VALUE=DATE:20261201").replace("DTEND;TZID=Europe/Berlin:20261201T091500", "DTEND;VALUE=DATE:20261202");
        let put = written(&all_day, async |dav| delete(dav, "/dav/calendars/sam/work/standup.ics#20261222", None, WriteScope::This).await).await;
        assert!(put.contains("EXDATE;VALUE=DATE:20261222\r\n"), "{put}");
    }

    #[tokio::test]
    async fn deleting_the_series_deletes_the_resource_with_if_match() {
        for (key, scope) in [(DEC_22, WriteScope::Series), (PLANNING, WriteScope::This), (PLANNING, WriteScope::Series)] {
            let (base, server) = serve(vec![done()]).await;
            delete(&dav(&base), key, Some("\"e7\""), scope).await.unwrap();
            let requests = server.await.unwrap();
            let path = key.split('#').next().unwrap();
            assert!(requests[0].starts_with(&format!("DELETE {path} ")), "{}", requests[0]);
            assert_eq!(header(&requests[0], "if-match"), Some("\"e7\""));
        }
        // Without a cached version, the current one is asked first; one already gone is done.
        let (base, server) = serve(vec![got(&planning()), status("404 Not Found", "")]).await;
        delete(&dav(&base), PLANNING, None, WriteScope::Series).await.unwrap();
        let requests = server.await.unwrap();
        assert_eq!(header(&requests[1], "if-match"), Some("\"e1\""));
        let (base, _server) = serve(vec![status("412 Precondition Failed", "")]).await;
        assert_eq!(delete(&dav(&base), PLANNING, Some("\"e0\""), WriteScope::Series).await.err().unwrap().0, CHANGED);
    }

    #[tokio::test]
    async fn an_rsvp_changes_only_my_partstat() {
        let put = written(&standup(), async |dav| respond(dav, DEC_22, EventResponse::Accepted).await).await;
        let expected = standup()
            .replace(
                "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE;ROLE=REQ-PARTICIPANT:mailto:Sam@Example.test",
                "ATTENDEE;CN=Sam;ROLE=REQ-PARTICIPANT;PARTSTAT=ACCEPTED:mailto:Sam@Example.test",
            )
            .replace("ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.test", "ATTENDEE;CN=Sam;PARTSTAT=ACCEPTED:mailto:sam@example.test");
        assert_eq!(unfolded(&put), unfolded(&expected), "Lee, the mail alarm's attendee and every other line unchanged");
        assert!(put.contains("PARTSTAT=ACCEPTED:mailto:Sam@Example.t\r\n est\r\n"), "only the line written is folded anew");
        let (base, server) = serve(vec![got(&planning())]).await;
        let error = respond(&dav(&base), PLANNING, EventResponse::Declined).await.err().unwrap();
        assert_eq!(error.0, "You are not a guest of this event.");
        assert_eq!(server.await.unwrap().len(), 1, "nothing written");
    }

    #[tokio::test]
    async fn a_changed_event_on_the_server_is_not_overwritten() {
        let edit = standup_draft(AT_22, AT_22 + 900, "Standup v2");
        let (base, server) = serve(vec![got(&standup())]).await;
        let error = update(&dav(&base), &seen(DEC_22, Some("\"e0\"")), &edit, WriteScope::Series, true).await.err().unwrap();
        assert_eq!(error.0, "This event changed on the server. It was refreshed; try again.");
        assert_eq!(server.await.unwrap().len(), 1, "only read");
        let (base, server) = serve(vec![got(&standup())]).await;
        assert_eq!(delete(&dav(&base), DEC_22, Some("\"e0\""), WriteScope::This).await.err().unwrap().0, CHANGED);
        assert_eq!(server.await.unwrap().len(), 1);
        // Changed between the read and the write: the server's 412.
        let (base, _server) = serve(vec![got(&standup()), status("412 Precondition Failed", "")]).await;
        assert_eq!(update(&dav(&base), &seen(DEC_22, None), &edit, WriteScope::Series, true).await.err().unwrap().0, CHANGED);
        let (base, _server) = serve(vec![got(&standup()), status("412 Precondition Failed", "")]).await;
        assert_eq!(respond(&dav(&base), DEC_22, EventResponse::Declined).await.err().unwrap().0, CHANGED);
        // No version from the server: nothing is written.
        let (base, server) = serve(vec![status("200 OK", &standup())]).await;
        assert!(update(&dav(&base), &seen(DEC_22, None), &edit, WriteScope::Series, true).await.err().unwrap().0.contains("did not say which version"));
        assert_eq!(server.await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn guests_are_refused_without_scheduling() {
        let edit = standup_draft(AT_22, AT_22 + 900, "Standup");
        let (base, server) = serve(vec![]).await;
        let at = dav(&base);
        assert_eq!(create(&at, WORK, false, &edit).await.err().unwrap().0, NO_INVITATIONS);
        assert_eq!(update(&at, &seen(DEC_22, None), &edit, WriteScope::Series, false).await.err().unwrap().0, NO_INVITATIONS);
        assert_eq!(NO_INVITATIONS, "This calendar server does not send invitations, so guests cannot be added here.");
        assert!(server.await.unwrap().is_empty());
        // Without guests the same calendar takes the event.
        let (base, server) = serve(vec![status("201 Created", "")]).await;
        create(&dav(&base), WORK, false, &draft(AT_22, AT_22 + 900, "Alone")).await.unwrap();
        assert_eq!(server.await.unwrap().len(), 1);
    }

    /// The body and the path of a created event.
    async fn created(edit: &EventDraft) -> (String, String) {
        let (base, server) = serve(vec![status("201 Created", "")]).await;
        let path = create(&dav(&base), WORK, true, edit).await.unwrap();
        let request = server.await.unwrap().remove(0);
        assert!(request.starts_with(&format!("PUT {path} ")), "{request}");
        assert_eq!(header(&request, "if-none-match"), Some("*"));
        assert_eq!(header(&request, "if-match"), None);
        (body(&request).to_string(), path)
    }

    fn unfolded(object: &str) -> Vec<String> {
        object::read(object).into_iter().map(|l| l.text).collect()
    }

    #[tokio::test]
    async fn new_events_are_written_in_utc_with_the_preset_rrule() {
        let mut edit = draft(AT_22, AT_22 + 1800, "Planning");
        edit.reminder_minutes = Some(Reminder::Minutes(10));
        edit.guests = vec![
            Guest { address: "kim@example.test".into(), name: "Kim".into() },
            Guest { address: "KIM@example.test".into(), name: "Kim again".into() },
        ];
        let (put, path) = created(&edit).await;
        let uid = path.strip_prefix(WORK).and_then(|p| p.strip_suffix(".ics")).unwrap();
        assert_eq!(uid.len(), 36);
        let lines = unfolded(&put);
        let has = |line: &str| lines.iter().any(|l| l == line);
        assert!(has(&format!("UID:{uid}")) && has("DTSTART:20261222T080000Z") && has("DTEND:20261222T083000Z"), "{put}");
        assert!(has("ORGANIZER:mailto:sam@example.test") && has("TRIGGER:-PT10M") && has("SUMMARY:Planning"), "{put}");
        assert_eq!(lines.iter().filter(|l| l.starts_with("ATTENDEE")).count(), 1, "one guest in any case");
        assert!(!put.contains("VTIMEZONE") && !put.contains("RRULE"), "{put}");
        // All day, weekly: dates, and the preset's rule from the start.
        let all_day = EventDraft { start_utc: None, end_utc: None, start_date: Some("2026-12-22".into()), end_date: Some("2026-12-23".into()), repeat: Some(Repeat::Weekly), ..draft(0, 0, "Gym") };
        let (put, _) = created(&all_day).await;
        let lines = unfolded(&put);
        for line in ["DTSTART;VALUE=DATE:20261222", "DTEND;VALUE=DATE:20261223", "RRULE:FREQ=WEEKLY"] {
            assert!(lines.iter().any(|l| l == line), "{line} in {put}");
        }
        assert!(!lines.iter().any(|l| l.starts_with("ORGANIZER") || l.starts_with("BEGIN:VALARM")), "{put}");
    }

    #[tokio::test]
    async fn a_weekly_series_in_los_angeles_repeats_on_its_local_tuesday() {
        // Tue 2026-12-15 23:30 in Los Angeles is already Wednesday in UTC.
        let start = 1_797_406_200; // 2026-12-16 07:30:00 UTC
        let edit = EventDraft { zone: "America/Los_Angeles".into(), repeat: Some(Repeat::Weekly), ..draft(start, start + 1800, "Late call") };
        let (put, _) = created(&edit).await;
        let lines = unfolded(&put);
        assert!(lines.iter().any(|l| l == "DTSTART;TZID=America/Los_Angeles:20261215T233000"), "{put}");
        assert!(lines.iter().any(|l| l == "DTEND;TZID=America/Los_Angeles:20261216T000000"), "{put}");
        assert!(lines.iter().any(|l| l == "RRULE:FREQ=WEEKLY"), "no weekday of its own: it repeats on the start's local Tuesday");
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        assert_eq!(chrono::Datelike::weekday(&day), chrono::Weekday::Tue);
        assert!(put.find("BEGIN:VTIMEZONE").unwrap() < put.find("BEGIN:VEVENT").unwrap());
        for line in ["TZID:America/Los_Angeles", "TZOFFSETFROM:-0700", "TZOFFSETTO:-0800", "TZNAME:PST", "TZNAME:PDT"] {
            assert!(lines.iter().any(|l| l == line), "{line} in {put}");
        }
        // The read side sees the same instant.
        let event = &ical::parse(&put).unwrap()[0];
        assert_eq!(when(&event.start), When::At(start));
    }

    #[tokio::test]
    async fn a_berlin_series_is_drafted_in_its_zone() {
        let start = AT_15; // Tue 2026-12-15 08:00 UTC, 09:00 in Berlin
        let edit = EventDraft { repeat: Some(Repeat::Weekdays), ..draft(start, start + 900, "Standup") };
        let (put, _) = created(&edit).await;
        let lines = unfolded(&put);
        let has = |line: &str| lines.iter().any(|l| l == line);
        assert!(has("DTSTART;TZID=Europe/Berlin:20261215T090000") && has("RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"), "{put}");
        // Winter time since October 2026, summer time from the last Sunday in March 2027.
        assert!(has("BEGIN:STANDARD") && has("DTSTART:20261025T030000") && has("TZOFFSETFROM:+0200") && has("TZOFFSETTO:+0100"), "{put}");
        assert!(has("BEGIN:DAYLIGHT") && has("DTSTART:20270328T020000") && has("TZNAME:CEST"), "{put}");
        let rdates: Vec<&String> = lines.iter().filter(|l| l.starts_with("RDATE:")).collect();
        assert_eq!(rdates.len(), 2);
        assert!(rdates.iter().any(|r| r.contains("20271031T030000")) && rdates.iter().any(|r| r.contains("20280326T020000")));
        // A zone the database does not know: UTC, and no VTIMEZONE.
        let unknown = EventDraft { zone: "Made/Up".into(), ..edit };
        let (put, _) = created(&unknown).await;
        assert!(unfolded(&put).iter().any(|l| l == "DTSTART:20261215T080000Z") && !put.contains("VTIMEZONE"), "{put}");
    }

    #[tokio::test]
    async fn a_single_event_made_to_repeat_takes_its_zone() {
        let edit = EventDraft { repeat: Some(Repeat::Weekly), description: Some("Bring the made-up notes".into()), ..draft(1_797_325_200, 1_797_328_800, "Planning") };
        let put = written(&planning(), async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::Series, true).await).await;
        let lines = unfolded(&put);
        let has = |line: &str| lines.iter().any(|l| l == line);
        assert!(has("DTSTART;TZID=Europe/Berlin:20261215T100000") && has("DTEND;TZID=Europe/Berlin:20261215T110000"), "{put}");
        assert!(has("RRULE:FREQ=WEEKLY") && has("SEQUENCE:1") && has("TZID:Europe/Berlin") && has("X-MADEUP:keep"), "{put}");
        assert!(put.find("BEGIN:VTIMEZONE").unwrap() < put.find("BEGIN:VEVENT").unwrap());
        // A changed time on an event in a zone stays in that zone.
        let edit = standup_draft(AT_15 + 7200, AT_15 + 8100, "Standup (moved)");
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::This, true).await).await;
        assert!(put.contains("DTSTART;TZID=Europe/Berlin:20261215T110000\r\n"), "{put}");
        assert_eq!(put.matches("BEGIN:VTIMEZONE").count(), 1, "the object's own VTIMEZONE, kept");
    }

    #[tokio::test]
    async fn left_open_fields_keep_the_server_value_and_no_reminder_removes_only_mine() {
        let keep = EventDraft { description: None, ..draft(1_797_325_200, 1_797_328_800, "Planning") };
        let put = written(&planning(), async |dav| update(dav, &seen(PLANNING, None), &keep, WriteScope::This, true).await).await;
        assert_eq!(put, planning(), "nothing changed, nothing rewritten");
        let none = EventDraft { reminder_minutes: Some(Reminder::None), visibility: Some(Visibility::Default), ..keep.clone() };
        let put = written(&planning(), async |dav| update(dav, &seen(PLANNING, None), &none, WriteScope::This, true).await).await;
        let expected = planning().replace("CLASS:PRIVATE\r\n", "").replace("BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Reminder\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\n", "");
        assert_eq!(put, expected, "the mail alarm is not the app's");
        let thirty = EventDraft { reminder_minutes: Some(Reminder::Minutes(30)), busy: false, ..keep.clone() };
        let put = written(&planning(), async |dav| update(dav, &seen(PLANNING, None), &thirty, WriteScope::This, true).await).await;
        let expected = planning()
            .replace("X-MADEUP:keep\r\n", "X-MADEUP:keep\r\nTRANSP:TRANSPARENT\r\n")
            .replace("BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Reminder\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\n", "")
            .replace("END:VEVENT", "BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Reminder\r\nTRIGGER:-PT30M\r\nEND:VALARM\r\nEND:VEVENT");
        assert_eq!(put, expected);
        let ten = EventDraft { reminder_minutes: Some(Reminder::Minutes(10)), guests_can_invite: Some(true), ..keep };
        let put = written(&planning(), async |dav| update(dav, &seen(PLANNING, None), &ten, WriteScope::This, true).await).await;
        assert_eq!(put, planning(), "the same reminder, and guests_can_invite has no CalDAV line");
    }

    #[tokio::test]
    async fn a_typed_video_link_goes_in_once() {
        let link = "https://meet.example.test/abc-123";
        let edit = EventDraft { video_url: link.into(), location: "Room 4".into(), description: None, ..draft(1_797_325_200, 1_797_328_800, "Planning") };
        let put = written(&planning(), async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        assert!(put.contains(&format!("DESCRIPTION:{link}\\nBring the made-up notes\r\n")), "{put}");
        assert!(put.contains("LOCATION:Room 4\r\n"));
        let with_link = planning().replace("DESCRIPTION:Bring the made-up notes", &format!("DESCRIPTION:{link}\\nBring"));
        let edit = EventDraft { location: String::new(), ..edit };
        let put = written(&with_link, async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        assert_eq!(put, with_link, "already there");
    }

    #[tokio::test]
    async fn a_write_never_follows_a_redirect() {
        let edit = draft(1_797_325_200, 1_797_328_800, "Planning 2");
        let moved = Reply { status: "307 Temporary Redirect", headers: "Location: /dav/calendars/sam/elsewhere.ics\r\n".into(), body: String::new() };
        let (base, server) = serve(vec![got(&planning()), moved]).await;
        let error = update(&dav(&base), &seen(PLANNING, None), &edit, WriteScope::This, true).await.err().unwrap();
        assert!(error.0.contains("refused the request (307"), "{}", error.0);
        assert_eq!(server.await.unwrap().len(), 2, "the redirect was not followed");
        let moved = Reply { status: "301 Moved Permanently", headers: "Location: /dav/x.ics\r\n".into(), body: String::new() };
        let (base, server) = serve(vec![moved]).await;
        assert!(delete(&dav(&base), PLANNING, Some("\"e1\""), WriteScope::Series).await.is_err());
        assert_eq!(server.await.unwrap().len(), 1);
        // An event or a calendar on another server is not written to.
        let (base, server) = serve(vec![]).await;
        let dav = dav(&base);
        assert!(delete(&dav, "https://elsewhere.test/x.ics", Some("\"e1\""), WriteScope::Series).await.err().unwrap().0.contains("elsewhere.test"));
        assert!(create(&dav, "//elsewhere.test/work/", true, &edit).await.err().unwrap().0.contains("elsewhere.test"));
        assert!(respond(&dav, "https://elsewhere.test/x.ics", EventResponse::Accepted).await.is_err());
        assert!(server.await.unwrap().is_empty());
    }

    fn review() -> String {
        ics(&[
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "PRODID:-//Example//Made-up//EN",
            "BEGIN:VEVENT",
            "UID:review-1",
            "DTSTART;TZID=Europe/Berlin:20270304T090000",
            "DTEND;TZID=Europe/Berlin:20270304T093000",
            "RRULE:FREQ=WEEKLY",
            "EXDATE;TZID=Europe/Berlin:20270311T090000,20270401T090000",
            "EXDATE:20270415T070000Z",
            "SUMMARY:Review",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:review-1",
            "RECURRENCE-ID;TZID=Europe/Berlin:20270318T090000",
            "DTSTART;TZID=Europe/Berlin:20270318T113000",
            "DTEND;TZID=Europe/Berlin:20270318T120000",
            "SUMMARY:Review (moved)",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:review-1",
            "RECURRENCE-ID;X-MADEUP=1:20270408T070000Z",
            "DTSTART:20270408T120000Z",
            "DTEND:20270408T123000Z",
            "SUMMARY:Review (summer, moved)",
            "END:VEVENT",
            "END:VCALENDAR",
        ])
    }

    /// Thu 2027-03-25 09:00 in Berlin, the last Thursday before the clocks go forward.
    const REVIEW_25: &str = "/dav/calendars/sam/work/review.ics#20270325T080000Z";
    const AT_25: i64 = 1_805_961_600; // 2027-03-25 08:00:00 UTC

    #[tokio::test]
    async fn a_deleted_thursday_stays_deleted_when_the_series_moves() {
        let edit = draft(AT_25 + 3600, AT_25 + 5400, "Review");
        let put = written(&review(), async |dav| update(dav, &seen(REVIEW_25, None), &edit, WriteScope::Series, true).await).await;
        let expected = review()
            .replace("DTSTART;TZID=Europe/Berlin:20270304T090000", "DTSTART;TZID=Europe/Berlin:20270304T100000")
            .replace("DTEND;TZID=Europe/Berlin:20270304T093000", "DTEND;TZID=Europe/Berlin:20270304T103000")
            .replace("EXDATE;TZID=Europe/Berlin:20270311T090000,20270401T090000", "EXDATE;TZID=Europe/Berlin:20270311T100000,20270401T100000")
            .replace("EXDATE:20270415T070000Z", "EXDATE:20270415T080000Z")
            .replace("SUMMARY:Review\r\n", "SUMMARY:Review\r\nSEQUENCE:1\r\n");
        let expected = override_moved(&expected);
        assert_eq!(put, expected, "summer Thursdays at 10:00 Berlin too, each line in its own form");
    }

    /// The overrides' RECURRENCE-IDs at 10:00 Berlin: their own times stay.
    fn override_moved(object: &str) -> String {
        object
            .replace("RECURRENCE-ID;TZID=Europe/Berlin:20270318T090000", "RECURRENCE-ID;TZID=Europe/Berlin:20270318T100000")
            .replace("RECURRENCE-ID;X-MADEUP=1:20270408T070000Z", "RECURRENCE-ID;X-MADEUP=1:20270408T080000Z")
    }

    #[tokio::test]
    async fn an_override_stays_attached_when_the_series_moves() {
        let edit = draft(AT_25 + 3600, AT_25 + 5400, "Review");
        let put = written(&review(), async |dav| update(dav, &seen(REVIEW_25, None), &edit, WriteScope::Series, true).await).await;
        let events = ical::parse(&put).unwrap();
        let master_start = when(&events[0].start);
        assert_eq!(master_start, when(&Time::Local { date_time: chrono::NaiveDate::from_ymd_opt(2027, 3, 4).unwrap().and_hms_opt(10, 0, 0).unwrap(), zone: Some("Europe/Berlin".into()) }));
        let ids: Vec<When> = events[1..].iter().map(|e| when(e.recurrence_id.as_ref().unwrap())).collect();
        // 18 March 10:00 Berlin (+01:00) and 8 April 10:00 Berlin (+02:00): instances of the moved series.
        assert_eq!(ids, [When::At(1_805_360_400), When::At(1_807_171_200)]);
        assert_eq!(events[1].start, Time::Local { date_time: chrono::NaiveDate::from_ymd_opt(2027, 3, 18).unwrap().and_hms_opt(11, 30, 0).unwrap(), zone: Some("Europe/Berlin".into()) });
        assert_eq!(events[2].start, Time::Utc(1_807_185_600), "the overrides' own times stay");
        // A Saturday series moved to Sunday: the excluded Sat 27 March becomes Sun 28 March, the
        // day the clocks go forward, still at 09:00 Berlin (07:00 UTC, not 08:00).
        let saturdays = review().replace("20270304T09", "20270306T09").replace("EXDATE:20270415T070000Z", "EXDATE:20270327T080000Z");
        let sunday = AT_25 - 4 * 86_400; // Sun 2027-03-21 08:00 UTC, 09:00 in Berlin
        let edit = draft(sunday, sunday + 1800, "Review");
        let key = "/dav/calendars/sam/work/review.ics#20270320T080000Z";
        let put = written(&saturdays, async |dav| update(dav, &seen(key, None), &edit, WriteScope::Series, true).await).await;
        assert!(put.contains("EXDATE;TZID=Europe/Berlin:20270312T090000,20270402T090000\r\n"), "{put}");
        assert!(put.contains("EXDATE:20270328T070000Z\r\n") && put.contains("RECURRENCE-ID;X-MADEUP=1:20270409T070000Z\r\n"), "{put}");
        assert!(put.contains("RECURRENCE-ID;TZID=Europe/Berlin:20270319T090000\r\n"), "{put}");
    }

    #[tokio::test]
    async fn an_all_day_series_moved_a_day_moves_its_excluded_date() {
        let object = ics(&[
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "PRODID:-//Example//Made-up//EN",
            "BEGIN:VEVENT",
            "UID:gym-1",
            "DTSTART;VALUE=DATE:20261201",
            "DTEND;VALUE=DATE:20261202",
            "RRULE:FREQ=WEEKLY",
            "EXDATE;VALUE=DATE:20261208,20261215",
            "SUMMARY:Gym",
            "END:VEVENT",
            "END:VCALENDAR",
        ]);
        let edit = EventDraft { start_utc: None, end_utc: None, start_date: Some("2026-12-23".into()), end_date: Some("2026-12-24".into()), ..draft(0, 0, "Gym") };
        let key = "/dav/calendars/sam/work/gym.ics#20261222";
        let put = written(&object, async |dav| update(dav, &seen(key, None), &edit, WriteScope::Series, true).await).await;
        let expected = object
            .replace("DTSTART;VALUE=DATE:20261201", "DTSTART;VALUE=DATE:20261202")
            .replace("DTEND;VALUE=DATE:20261202", "DTEND;VALUE=DATE:20261203")
            .replace("EXDATE;VALUE=DATE:20261208,20261215", "EXDATE;VALUE=DATE:20261209,20261216")
            .replace("SUMMARY:Gym\r\n", "SUMMARY:Gym\r\nSEQUENCE:1\r\n");
        assert_eq!(put, expected);
    }

    #[tokio::test]
    async fn a_rule_only_change_leaves_the_excluded_days() {
        let edit = EventDraft { repeat: Some(Repeat::Daily), ..draft(AT_25, AT_25 + 1800, "Review") };
        let put = written(&review(), async |dav| update(dav, &seen(REVIEW_25, None), &edit, WriteScope::Series, true).await).await;
        let expected = review().replace("RRULE:FREQ=WEEKLY", "RRULE:FREQ=DAILY").replace("SUMMARY:Review\r\n", "SUMMARY:Review\r\nSEQUENCE:1\r\n");
        assert_eq!(put, expected, "start unchanged: EXDATE and RECURRENCE-ID as they were");
    }

    /// The standup as Outlook names Berlin's zone: a TZID the time-zone database does not know.
    fn outlook_standup() -> String {
        standup().replace("Europe/Berlin", "W. Europe Standard Time")
    }

    fn outlook_planning() -> String {
        planning()
            .replace("DTSTART:20261215T090000Z", "DTSTART;TZID=W. Europe Standard Time:20261215T100000")
            .replace("DTEND:20261215T100000Z", "DTEND;TZID=W. Europe Standard Time:20261215T110000")
    }

    /// Floating times: no zone at all.
    fn floating_planning() -> String {
        planning().replace("DTSTART:20261215T090000Z", "DTSTART:20261215T100000").replace("DTEND:20261215T100000Z", "DTEND:20261215T110000")
    }

    const UNREADABLE: &str = "This event uses a time zone HankoMail cannot read, so its time cannot be changed here. Change it in the app that created it.";

    #[tokio::test]
    async fn a_title_edit_in_a_zone_hankomail_cannot_read_moves_nothing() {
        let object = outlook_standup();
        let edit = standup_draft(AT_22, AT_22 + 900, "Standup v2");
        let put = written(&object, async |dav| update(dav, &seen(DEC_22, None), &edit, WriteScope::Series, true).await).await;
        assert_eq!(put, object.replace("SUMMARY:Standup\r\n", "SUMMARY:Standup v2\r\n"), "times, EXDATE and SEQUENCE byte-identical");
        let edit = EventDraft { description: Some("Bring the made-up notes".into()), ..draft(1_797_325_200, 1_797_328_800, "Planning 2") };
        for object in [outlook_planning(), floating_planning()] {
            let put = written(&object, async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::Series, true).await).await;
            assert_eq!(put, object.replace("SUMMARY:Planning\r\n", "SUMMARY:Planning 2\r\n"));
        }
    }

    #[tokio::test]
    async fn a_title_edit_on_a_floating_series_moves_nothing() {
        let object = standup().replace(";TZID=Europe/Berlin", "");
        let edit = standup_draft(AT_22, AT_22 + 900, "Standup v2");
        let put = written(&object, async |dav| update(dav, &seen(DEC_22, None), &edit, WriteScope::Series, true).await).await;
        assert_eq!(put, object.replace("SUMMARY:Standup\r\n", "SUMMARY:Standup v2\r\n"));
    }

    #[tokio::test]
    async fn a_time_change_in_a_zone_hankomail_cannot_read_is_refused() {
        let later = |start: i64, minutes: i64, title: &str| standup_draft(start + 3600, start + 3600 + minutes * 60, title);
        // An override in such a zone might be any instance: a change to one day is refused too.
        let one_day = "This event uses a time zone HankoMail cannot read, so one of its days cannot be changed or deleted here. Change it in the app that created it.";
        let title_only = EventDraft { location: String::new(), ..draft(AT_15 + 3600, AT_15 + 4500, "Standup (moved again)") };
        let cases = [
            (outlook_standup(), DEC_22, later(AT_22, 15, "Standup"), WriteScope::Series, UNREADABLE),
            (outlook_standup(), DEC_15, later(AT_15 + 3600, 15, "Standup (moved)"), WriteScope::This, one_day),
            (outlook_standup(), DEC_15, title_only, WriteScope::This, one_day),
            (standup().replace(";TZID=Europe/Berlin", ""), DEC_22, later(AT_22, 15, "Standup"), WriteScope::Series, UNREADABLE),
            (outlook_planning(), PLANNING, later(1_797_325_200, 60, "Planning"), WriteScope::This, UNREADABLE),
            (floating_planning(), PLANNING, later(1_797_325_200, 60, "Planning"), WriteScope::This, UNREADABLE),
        ];
        for (object, key, edit, scope, message) in cases {
            let (base, server) = serve(vec![got(&object)]).await;
            let error = update(&dav(&base), &seen(key, None), &edit, scope, true).await.err().unwrap();
            assert_eq!(error.0, message, "{key}");
            assert_eq!(server.await.unwrap().len(), 1, "read, nothing written");
        }
        let (base, server) = serve(vec![got(&outlook_standup())]).await;
        assert_eq!(delete(&dav(&base), DEC_15, None, WriteScope::This).await.err().unwrap().0, one_day);
        assert_eq!(server.await.unwrap().len(), 1);
        // Without overrides, one day of such a series becomes an override of its own, in UTC.
        let plain = outlook_standup();
        let at = plain.rfind("BEGIN:VEVENT").unwrap();
        let plain = format!("{}END:VCALENDAR\r\n", &plain[..at]);
        let edit = later(AT_22, 15, "Standup (late)");
        let put = written(&plain, async |dav| update(dav, &seen(DEC_22, None), &edit, WriteScope::This, true).await).await;
        let added = &put[plain.len() - "END:VCALENDAR\r\n".len()..];
        let lines = unfolded(added);
        for line in ["RECURRENCE-ID:20261222T080000Z", "DTSTART:20261222T090000Z", "DTEND:20261222T091500Z", "SUMMARY:Standup (late)"] {
            assert!(lines.iter().any(|l| l == line), "{line} in {added}");
        }
    }

    /// The standup whose only override (DEC_15) names its day in a way HankoMail cannot place.
    fn unplaceable_override(floating: bool) -> String {
        let placed = "RECURRENCE-ID;TZID=Europe/Berlin:20261215T090000";
        let unplaced = if floating { "RECURRENCE-ID:20261215T090000" } else { "RECURRENCE-ID;TZID=W. Europe Standard Time:20261215T090000" };
        standup().replace(placed, unplaced)
    }

    #[tokio::test]
    async fn an_unplaceable_override_a_week_away_does_not_block_another_day() {
        let one_day = "This event uses a time zone HankoMail cannot read, so one of its days cannot be changed or deleted here. Change it in the app that created it.";
        for floating in [false, true] {
            let object = unplaceable_override(floating);
            // DEC_22 is a week from the override: deleted, and the override stays as it was.
            let put = written(&object, async |dav| delete(dav, DEC_22, None, WriteScope::This).await).await;
            let expected = object.replace("SEQUENCE:2\r\n", "SEQUENCE:2\r\nEXDATE;TZID=Europe/Berlin:20261222T090000\r\n");
            assert_eq!(put, expected, "floating {floating}");
            // Edited: a new override is added after the old one, which stays.
            let edit = standup_draft(AT_22, AT_22 + 900, "Standup (one day)");
            let put = written(&object, async |dav| update(dav, &seen(DEC_22, None), &edit, WriteScope::This, true).await).await;
            assert!(put.starts_with(object.trim_end_matches("END:VCALENDAR\r\n")), "floating {floating}: {put}");
            let added = unfolded(&put[object.len() - "END:VCALENDAR\r\n".len()..]);
            for line in ["RECURRENCE-ID;TZID=Europe/Berlin:20261222T090000", "SUMMARY:Standup (one day)"] {
                assert!(added.iter().any(|l| l == line), "{line} in {added:?}");
            }
            // DEC_15 itself could be that override: refused, read but nothing written.
            for scope_edit in [true, false] {
                let (base, server) = serve(vec![got(&object)]).await;
                let title_only = EventDraft { location: String::new(), ..draft(AT_15 + 3600, AT_15 + 4500, "Standup (moved again)") };
                let error = match scope_edit {
                    true => update(&dav(&base), &seen(DEC_15, None), &title_only, WriteScope::This, true).await,
                    false => delete(&dav(&base), DEC_15, None, WriteScope::This).await,
                };
                assert_eq!(error.err().unwrap().0, one_day, "floating {floating}");
                assert_eq!(server.await.unwrap().len(), 1);
            }
        }
    }

    #[tokio::test]
    async fn an_unplaceable_override_near_an_all_day_instance_blocks_only_that_day() {
        let object = ics(&[
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "PRODID:-//Example//Made-up//EN",
            "BEGIN:VEVENT",
            "UID:gym-1",
            "DTSTART;VALUE=DATE:20261201",
            "DTEND;VALUE=DATE:20261202",
            "RRULE:FREQ=WEEKLY",
            "SUMMARY:Gym",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:gym-1",
            "RECURRENCE-ID;TZID=W. Europe Standard Time:20261222T000000",
            "DTSTART;VALUE=DATE:20261222",
            "DTEND;VALUE=DATE:20261223",
            "SUMMARY:Gym (moved)",
            "END:VEVENT",
            "END:VCALENDAR",
        ]);
        let (base, server) = serve(vec![got(&object)]).await;
        assert!(delete(&dav(&base), "/dav/calendars/sam/work/gym.ics#20261222", None, WriteScope::This).await.is_err());
        assert_eq!(server.await.unwrap().len(), 1, "read, nothing written");
        let put = written(&object, async |dav| delete(dav, "/dav/calendars/sam/work/gym.ics#20261229", None, WriteScope::This).await).await;
        assert!(put.contains("EXDATE;VALUE=DATE:20261229\r\n") && put.contains("SUMMARY:Gym (moved)"), "{put}");
    }

    #[tokio::test]
    async fn an_address_with_a_name_or_password_is_not_written_to() {
        let (base, server) = serve(vec![]).await;
        let with_login = base.replace("http://", "http://x:y@");
        let dav = dav(&base);
        let error = delete(&dav, &format!("{with_login}/dav/calendars/sam/work/planning.ics"), Some("\"e1\""), WriteScope::Series).await.err().unwrap();
        assert_eq!(error.0, "An address with a name or password in it is not used.");
        let only_name = base.replace("http://", "http://x@");
        assert!(respond(&dav, &format!("{only_name}/dav/calendars/sam/work/planning.ics"), EventResponse::Accepted).await.is_err());
        assert!(server.await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_reminder_out_of_range_is_refused_the_same_way_everywhere() {
        let (base, server) = serve(vec![]).await;
        let at = dav(&base);
        for minutes in [i64::MIN, -1, 40_321, i64::MAX] {
            let edit = EventDraft { reminder_minutes: Some(Reminder::Minutes(minutes)), ..draft(AT_22, AT_22 + 900, "Planning") };
            let created = create(&at, WORK, true, &edit).await.err().unwrap();
            let updated = update(&at, &seen(PLANNING, None), &edit, WriteScope::This, true).await.err().unwrap();
            assert_eq!(created.0, "A reminder can be from 0 minutes to 4 weeks before the event.", "{minutes}");
            assert_eq!(updated.0, created.0, "{minutes}");
        }
        assert!(server.await.unwrap().is_empty(), "refused before any request");
        let longest = EventDraft { reminder_minutes: Some(Reminder::Minutes(40_320)), ..draft(AT_22, AT_22 + 900, "Planning") };
        let (put, _) = created(&longest).await;
        assert!(put.contains("TRIGGER:-PT40320M\r\n"), "{put}");
    }

    #[tokio::test]
    async fn a_series_that_stops_repeating_loses_its_excluded_and_extra_days() {
        let object = standup().replace("SEQUENCE:2\r\n", "SEQUENCE:2\r\nRDATE;TZID=Europe/Berlin:20261224T090000\r\n");
        let edit = EventDraft { repeat: Some(Repeat::None), ..standup_draft(AT_22, AT_22 + 900, "Standup") };
        let put = written(&object, async |dav| update(dav, &seen(DEC_22, None), &edit, WriteScope::Series, true).await).await;
        let expected = object
            .replace("RRULE:FREQ=WEEKLY;UNTIL=20271231T235959Z\r\n", "")
            .replace("EXDATE;TZID=Europe/Berlin:20261208T090000\r\n", "")
            .replace("RDATE;TZID=Europe/Berlin:20261224T090000\r\n", "")
            .replace("SEQUENCE:2", "SEQUENCE:3");
        assert_eq!(put, expected);
    }

    #[tokio::test]
    async fn a_series_move_moves_its_extra_days_and_keeps_the_end_in_its_own_zone() {
        let object = standup()
            .replace("SEQUENCE:2\r\n", "SEQUENCE:2\r\nRDATE;TZID=Europe/Berlin:20261224T090000\r\n")
            .replace("DTEND;TZID=Europe/Berlin:20261201T091500", "DTEND;TZID=Europe/London:20261201T081500");
        let edit = standup_draft(AT_22 + 5400, AT_22 + 6300, "Standup");
        let put = written(&object, async |dav| update(dav, &seen(DEC_22, None), &edit, WriteScope::Series, true).await).await;
        assert!(put.contains("\r\nRDATE;TZID=Europe/Berlin:20261224T103000\r\n"), "{put}");
        assert!(put.contains("\r\nDTEND;TZID=Europe/London:20261201T094500\r\n"), "{put}");
        assert!(put.contains("\r\nDTSTART;TZID=Europe/Berlin:20261201T103000\r\n"), "{put}");
    }

    #[tokio::test]
    async fn an_rsvp_to_the_series_keeps_a_day_answered_on_its_own() {
        let own = "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.test";
        let object = standup().replace(own, "ATTENDEE;CN=Sam;PARTSTAT=TENTATIVE:mailto:sam@example.test");
        let put = written(&object, async |dav| respond(dav, DEC_22, EventResponse::Declined).await).await;
        let events = ical::parse(&put).unwrap();
        let mine = |e: &VEvent| e.attendees.iter().find(|a| a.address.eq_ignore_ascii_case("sam@example.test")).unwrap().partstat.clone();
        assert_eq!(mine(&events[0]).as_deref(), Some("DECLINED"));
        assert_eq!(mine(&events[1]).as_deref(), Some("TENTATIVE"), "the day answered on its own keeps its answer");
        // Answered from that day itself, the day takes the answer as well.
        let put = written(&object, async |dav| respond(dav, DEC_15, EventResponse::Declined).await).await;
        let events = ical::parse(&put).unwrap();
        assert_eq!((mine(&events[0]).as_deref(), mine(&events[1]).as_deref()), (Some("DECLINED"), Some("DECLINED")));
    }

    #[tokio::test]
    async fn a_series_edit_from_a_changed_day_shows_on_that_day() {
        let edit = standup_draft(AT_15 + 3600, AT_15 + 4500, "Daily sync");
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::Series, true).await).await;
        let expected = standup().replace("SUMMARY:Standup\r\n", "SUMMARY:Daily sync\r\n").replace(DAY_AS_OPENED, &day_as_drafted("Daily sync"));
        assert_eq!(put, expected, "the place and guest the form added to that day reach it too");
    }

    #[tokio::test]
    async fn the_organizer_is_never_the_username() {
        let (base, server) = serve(vec![status("201 Created", "")]).await;
        let login = Login { user: "sam".into(), password: "made-up-pass".into() };
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "", login, None).unwrap();
        let edit = EventDraft { guests: vec![Guest { address: "kim@example.test".into(), name: "Kim".into() }], ..draft(AT_22, AT_22 + 900, "Lunch") };
        create(&dav, WORK, true, &edit).await.unwrap();
        let put = body(&server.await.unwrap()[0]).to_string();
        assert!(!put.contains("ORGANIZER"), "{put}");
    }

    #[tokio::test]
    async fn a_changed_text_keeps_its_language_and_drops_what_no_longer_matches() {
        let object = planning()
            .replace("SUMMARY:Planning\r\n", "SUMMARY;LANGUAGE=en;ALTREP=\"cid:summary\":Planning\r\n")
            .replace("DESCRIPTION:Bring the made-up notes\r\n", "DESCRIPTION;LANGUAGE=en:Bring the made-up notes\r\nX-ALT-DESC;FMTTYPE=text/html:<p>Bring the made-up notes</p>\r\n");
        let edit = EventDraft { description: Some("Bring the new notes".into()), ..draft(1_797_325_200, 1_797_328_800, "Planning 2") };
        let put = written(&object, async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        let lines = unfolded(&put);
        assert!(lines.iter().any(|l| l == "SUMMARY;LANGUAGE=en:Planning 2"), "{put}");
        assert!(lines.iter().any(|l| l == "DESCRIPTION;LANGUAGE=en:Bring the new notes"), "{put}");
        assert!(!put.contains("X-ALT-DESC"), "{put}");
        // A title change alone leaves the other description as it is.
        let edit = EventDraft { description: Some("Bring the made-up notes".into()), ..draft(1_797_325_200, 1_797_328_800, "Planning 2") };
        let put = written(&object, async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        assert!(put.contains("X-ALT-DESC"), "{put}");
    }

    #[tokio::test]
    async fn seconds_or_the_repeated_hour_are_not_a_move() {
        // 30 seconds off what the app shows: a title edit in a zone HankoMail cannot read works.
        let object = outlook_standup();
        let edit = standup_draft(AT_22, AT_22 + 900, "Standup v2");
        let cached = Cached { key: DEC_22, etag: None, start_utc: Some(AT_22 + 30), end_utc: Some(AT_22 + 930), start_date: None, end_date: None };
        let put = written(&object, async |dav| update(dav, &cached, &edit, WriteScope::Series, true).await).await;
        assert_eq!(put, object.replace("SUMMARY:Standup\r\n", "SUMMARY:Standup v2\r\n"));
        // 02:30 on 25 October 2026 happens twice in Berlin; the form gives back the first (and
        // the end, 03:30, as it was).
        let (first, second) = (1_792_888_200, 1_792_891_800); // 00:30 and 01:30 UTC
        let object = outlook_planning();
        let edit = EventDraft { description: Some("Bring the made-up notes".into()), ..draft(first, second + 3600, "Planning 2") };
        let cached = Cached { key: PLANNING, etag: None, start_utc: Some(second), end_utc: Some(second + 3600), start_date: None, end_date: None };
        let put = written(&object, async |dav| update(dav, &cached, &edit, WriteScope::This, true).await).await;
        assert_eq!(put, object.replace("SUMMARY:Planning\r\n", "SUMMARY:Planning 2\r\n"));
    }

    #[tokio::test]
    async fn writes_go_only_inside_the_calendar_home() {
        let (base, server) = serve(vec![]).await;
        let at = dav(&base);
        let edit = draft(AT_22, AT_22 + 900, "Lunch");
        for href in ["/dav/calendars/lee/work/planning.ics", "/dav/calendars/sam/../lee/planning.ics", "/dav/calendars/samuel/planning.ics", "/dav/calendars/sam"] {
            let refused = |e: Error| assert!(e.0.contains("outside this account's calendars"), "{href}: {}", e.0);
            refused(delete(&at, href, Some("\"e1\""), WriteScope::Series).await.err().unwrap());
            refused(respond(&at, href, EventResponse::Accepted).await.err().unwrap());
            refused(create(&at, href, true, &edit).await.err().unwrap());
            let cached = Cached { key: href, etag: None, start_utc: Some(AT_22), end_utc: Some(AT_22 + 900), start_date: None, end_date: None };
            refused(update(&at, &cached, &edit, WriteScope::This, true).await.err().unwrap());
        }
        assert!(server.await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_time_past_the_year_9999_is_refused_before_any_request() {
        let (base, server) = serve(vec![]).await;
        let at = dav(&base);
        let far = 253_402_300_800; // 10000-01-01 00:00:00 UTC
        for edit in [draft(far, far + 900, "Far"), draft(far - 900, far, "Far"), draft(-62_198_755_200, 0, "Far")] {
            assert_eq!(create(&at, WORK, true, &edit).await.err().unwrap().0, "The event's time is not valid.");
            assert_eq!(update(&at, &seen(PLANNING, None), &edit, WriteScope::This, true).await.err().unwrap().0, "The event's time is not valid.");
        }
        assert!(server.await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_title_with_an_unclosed_quote_is_renamed_to_exactly_the_new_title() {
        let object = planning().replace("SUMMARY:Planning\r\n", "SUMMARY;X-MADEUP=\"a:Planning\r\n");
        let edit = draft(1_797_325_200, 1_797_328_800, "Planning 2");
        let put = written(&object, async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        assert_eq!(ical::parse(&put).unwrap()[0].summary.as_deref(), Some("Planning 2"), "{put}");
    }

    #[tokio::test]
    async fn a_rewritten_text_drops_its_old_encoding_charset_and_value_type() {
        let object = planning().replace("SUMMARY:Planning\r\n", "SUMMARY;LANGUAGE=en;ENCODING=8BIT;CHARSET=utf-8;VALUE=TEXT:Planning\r\n");
        let edit = draft(1_797_325_200, 1_797_328_800, "Planning 2");
        let put = written(&object, async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        assert!(unfolded(&put).iter().any(|l| l == "SUMMARY;LANGUAGE=en:Planning 2"), "{put}");
    }

    #[tokio::test]
    async fn an_rsvp_to_the_series_answers_a_day_reset_or_never_answered() {
        let series = "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE;ROLE=REQ-PARTICIPANT:mailto:Sam@Example.test";
        let accepted = standup().replace(series, "ATTENDEE;CN=Sam;PARTSTAT=ACCEPTED;ROLE=REQ-PARTICIPANT:mailto:Sam@Example.test");
        let day = "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.test";
        let mine = |e: &VEvent| e.attendees.iter().find(|a| a.address.eq_ignore_ascii_case("sam@example.test")).unwrap().partstat.clone();
        for object in [accepted.clone(), accepted.replace(day, "ATTENDEE;CN=Sam:mailto:sam@example.test")] {
            let put = written(&object, async |dav| respond(dav, DEC_22, EventResponse::Declined).await).await;
            let events = ical::parse(&put).unwrap();
            assert_eq!((mine(&events[0]).as_deref(), mine(&events[1]).as_deref()), (Some("DECLINED"), Some("DECLINED")), "{put}");
        }
    }

    #[tokio::test]
    async fn an_event_with_a_stray_end_line_can_be_edited_answered_and_deleted() {
        let object = planning().replace("X-MADEUP:keep\r\n", "X-MADEUP:keep\r\nEND:VALARM\r\n");
        let edit = draft(1_797_325_200, 1_797_328_800, "Planning 2");
        let put = written(&object, async |dav| update(dav, &seen(PLANNING, None), &edit, WriteScope::This, true).await).await;
        assert_eq!(put, object.replace("SUMMARY:Planning\r\n", "SUMMARY:Planning 2\r\n"));
        let object = standup().replace("CATEGORIES:WORK,DAILY\r\n", "CATEGORIES:WORK,DAILY\r\nEND:VALARM\r\n");
        let put = written(&object, async |dav| respond(dav, DEC_22, EventResponse::Accepted).await).await;
        assert!(put.contains("CATEGORIES:WORK,DAILY\r\nEND:VALARM\r\nX-MADEUP-COLOUR:teal\r\n"), "{put}");
        assert_eq!(ical::parse(&put).unwrap().len(), 2, "{put}");
        let put = written(&object, async |dav| delete(dav, DEC_22, None, WriteScope::This).await).await;
        assert!(put.contains("EXDATE;TZID=Europe/Berlin:20261222T090000\r\n"), "{put}");
    }

    #[tokio::test]
    async fn a_series_edit_from_a_changed_day_keeps_the_series_own_place_and_guests() {
        let sam = Guest { address: "sam@example.test".into(), name: "Sam".into() };
        // The form as the Dec 15 day fills it: no place, only Sam.
        let edit = EventDraft { guests: vec![sam.clone()], ..draft(AT_15 + 3600, AT_15 + 4500, "Daily sync") };
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::Series, true).await).await;
        let expected = standup().replace("SUMMARY:Standup\r\n", "SUMMARY:Daily sync\r\n").replace("SUMMARY:Standup (moved)\r\n", "SUMMARY:Daily sync\r\n");
        assert_eq!(put, expected);
        // A guest added from that day joins the series; Lee stays.
        let kim = Guest { address: "kim@example.test".into(), name: "Kim".into() };
        let edit = EventDraft { guests: vec![sam, kim], ..draft(AT_15 + 3600, AT_15 + 4500, "Standup (moved)") };
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::Series, true).await).await;
        let events = ical::parse(&put).unwrap();
        let addresses: Vec<String> = events[0].attendees.iter().map(|a| a.address.to_lowercase()).collect();
        assert_eq!(addresses, ["lee@example.test", "sam@example.test", "kim@example.test"], "{put}");
        assert_eq!(events[0].location.as_deref(), Some("Room 4"));
        assert_eq!(events[0].summary.as_deref(), Some("Standup"));
    }

    /// The guests of each event in a written object, in order, in lower case.
    fn guests_of(put: &str) -> Vec<Vec<String>> {
        ical::parse(put).unwrap().iter().map(|e| e.attendees.iter().map(|a| a.address.to_lowercase()).collect()).collect()
    }

    #[tokio::test]
    async fn a_series_edit_that_removes_a_guest_of_the_day_only_removes_it_from_the_day() {
        let day = "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.test";
        let object = standup().replace(day, &format!("{day}\r\nATTENDEE;CN=Kim;PARTSTAT=NEEDS-ACTION:mailto:kim@example.test"));
        let sam = Guest { address: "sam@example.test".into(), name: "Sam".into() };
        let edit = EventDraft { guests: vec![sam], ..draft(AT_15 + 3600, AT_15 + 4500, "Standup (moved)") };
        let put = written(&object, async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::Series, true).await).await;
        assert_eq!(guests_of(&put), [vec!["lee@example.test", "sam@example.test"], vec!["sam@example.test"]], "{put}");
        assert!(put.contains("LOCATION:Room 4\r\n") && put.contains("SUMMARY:Standup\r\n"), "the series is untouched: {put}");
    }

    #[tokio::test]
    async fn a_series_edit_that_adds_a_guest_of_the_series_adds_it_to_the_day() {
        let guest = |address: &str, name: &str| Guest { address: address.into(), name: name.into() };
        let edit = EventDraft { guests: vec![guest("lee@example.test", "Lee"), guest("sam@example.test", "Sam")], ..draft(AT_15 + 3600, AT_15 + 4500, "Standup (moved)") };
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::Series, true).await).await;
        assert_eq!(guests_of(&put), [vec!["lee@example.test", "sam@example.test"], vec!["sam@example.test", "lee@example.test"]], "{put}");
        let events = ical::parse(&put).unwrap();
        assert_eq!(events[0].location.as_deref(), Some("Room 4"));
        assert_eq!(events[1].location, None, "the place the edit left as it was stays the day's own");
        assert!(put.contains("\r\nORGANIZER:mailto:lee@example.test\r\nEND:VEVENT") && !put.contains("ORGANIZER:mailto:sam"), "the day names the series' organizer: {put}");
    }

    #[tokio::test]
    async fn a_series_edit_that_sets_the_day_title_back_to_the_series_title_shows_on_the_day() {
        let sam = Guest { address: "sam@example.test".into(), name: "Sam".into() };
        let edit = EventDraft { guests: vec![sam], ..draft(AT_15 + 3600, AT_15 + 4500, "Standup") };
        let put = written(&standup(), async |dav| update(dav, &seen(DEC_15, None), &edit, WriteScope::Series, true).await).await;
        let summaries: Vec<Option<String>> = ical::parse(&put).unwrap().into_iter().map(|e| e.summary).collect();
        assert_eq!(summaries, [Some("Standup".to_string()), Some("Standup".to_string())], "{put}");
    }

    #[tokio::test]
    async fn an_rsvp_to_the_series_keeps_a_delegated_day() {
        let day = "ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.test";
        let delegated = "ATTENDEE;CN=Sam;PARTSTAT=DELEGATED;DELEGATED-TO=\"mailto:kim@example.test\":mailto:sam@example.test";
        let object = standup().replace(day, delegated);
        let put = written(&object, async |dav| respond(dav, DEC_22, EventResponse::Accepted).await).await;
        let events = ical::parse(&put).unwrap();
        let mine = |e: &VEvent| e.attendees.iter().find(|a| a.address.eq_ignore_ascii_case("sam@example.test")).unwrap().partstat.clone();
        assert_eq!((mine(&events[0]).as_deref(), mine(&events[1]).as_deref()), (Some("ACCEPTED"), Some("DELEGATED")), "{put}");
        assert!(unfolded(&put).iter().any(|l| l == delegated), "the day's own answer stays as written: {put}");
    }

    #[tokio::test]
    async fn a_series_move_moves_its_extra_periods_and_keeps_their_length() {
        let object = standup().replace("SEQUENCE:2\r\n", "SEQUENCE:2\r\nRDATE;VALUE=PERIOD:20261224T080000Z/PT1H,20261226T080000Z/20261226T090000Z\r\n");
        let edit = standup_draft(AT_22 + 5400, AT_22 + 6300, "Standup");
        let put = written(&object, async |dav| update(dav, &seen(DEC_22, None), &edit, WriteScope::Series, true).await).await;
        assert!(unfolded(&put).iter().any(|l| l == "RDATE;VALUE=PERIOD:20261224T093000Z/PT1H,20261226T093000Z/20261226T103000Z"), "{put}");
    }
}
