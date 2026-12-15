//! Microsoft Graph calendar writes: create, change and delete an event, and answer an
//! invitation. Graph sends the invitations, updates and cancellations to the guests itself.

use chrono::NaiveDate;
use reqwest::{RequestBuilder, StatusCode, Url};
use serde_json::{json, Value};

use super::recurrence::{recurrence, shifted};
use super::{endpoint, failure, is_iana, page, refused, unreadable, video, when, MAX_ERROR_BYTES, NAME};
use crate::calendar::model::{EventDraft, EventResponse, Guest, Reminder, Repeat, Visibility, WriteScope};
use crate::calendar::remote::{escape_html, first_in_html, has_link, link_first, local_time, place_video_link, read_capped, send_failed, wall_time_repeats, Target, MAX_PAGE_BYTES};
use crate::error::{Error, Result};

/// What a write answers when the event changed in Outlook since it was read.
const CHANGED: &str = "This event changed in Outlook Calendar. It was refreshed; try again.";

/// Send a write; its reply's JSON (null when empty). Failures map as for reads.
async fn send(request: RequestBuilder, token: &str) -> Result<Value> {
    answer(request.bearer_auth(token).send().await.map_err(|e| send_failed(NAME, e))?).await
}

/// Send the draft's change, written in the event's zone by `body`. When Graph refuses that zone
/// (not every IANA name is on its list), it is sent once more in UTC. Only the error's code is
/// read from Graph's reply; the reply itself is never shown.
async fn send_zoned(request: impl Fn(&Value) -> RequestBuilder, token: &str, draft: &EventDraft, body: impl Fn(&EventDraft) -> Result<Value>) -> Result<Value> {
    let response = request(&body(draft)?).bearer_auth(token).send().await.map_err(|e| send_failed(NAME, e))?;
    if response.status() != StatusCode::BAD_REQUEST || zone(draft) == "UTC" {
        return answer(response).await;
    }
    let reply = read_capped(response, MAX_ERROR_BYTES).await.unwrap_or_default();
    let detail: Value = serde_json::from_slice(&reply).unwrap_or_default();
    if detail["error"]["code"] != "TimeZoneNotSupportedException" {
        return Err(refused(StatusCode::BAD_REQUEST));
    }
    let in_utc = EventDraft { zone: String::new(), ..draft.clone() };
    send(request(&body(&in_utc)?), token).await
}

/// A reply's JSON (null when empty). Failures map as for reads.
async fn answer(response: reqwest::Response) -> Result<Value> {
    if !response.status().is_success() {
        return Err(failure(response).await);
    }
    let body = read_capped(response, MAX_PAGE_BYTES).await?;
    if body.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&body).map_err(|_| unreadable())
}

/// One event (an occurrence, a series' master or a single event), as `/me/events/{id}`.
fn event(base: &str, id: &str) -> Result<Url> {
    endpoint(base, &["events", id])
}

/// The series' master for `Series`; none for `This`.
fn series_of(target: &Target, scope: WriteScope) -> Result<Option<&str>> {
    match scope {
        WriteScope::Series => target.series_id.as_deref().map(Some).ok_or_else(|| Error("This event does not repeat.".into())),
        WriteScope::This => Ok(None),
    }
}

/// Create the event in the calendar; Graph invites its guests. Answers the new event's id.
pub(crate) async fn create(client: &reqwest::Client, base: &str, token: &str, calendar_remote: &str, draft: &EventDraft) -> Result<String> {
    let url = endpoint(base, &["calendars", calendar_remote, "events"])?;
    let created = send_zoned(|body| client.post(url.clone()).json(body), token, draft, new_event).await?;
    created["id"].as_str().map(String::from).ok_or_else(unreadable)
}

/// A new event as Graph's fields. It gets the default for what the draft leaves open; a
/// reminder left open is left out, so the mailbox's default reminder applies.
fn new_event(draft: &EventDraft) -> Result<Value> {
    let mut body = changes(draft, &Value::Null, Some(draft.description.as_deref().unwrap_or_default()));
    if body.get("sensitivity").is_none() {
        body["sensitivity"] = "normal".into();
    }
    if let Some(preset) = draft.repeat.filter(|p| *p != Repeat::None) {
        body["recurrence"] = recurrence(preset, start_day(draft)?, zone(draft), &Value::Null);
    }
    Ok(body)
}

/// Change the occurrence (`This`) or the whole series to the draft. A series' master moves by as
/// much as the occurrence did. Nothing is written when the event changed since it was cached.
pub(crate) async fn update(client: &reqwest::Client, base: &str, token: &str, target: &Target, draft: &EventDraft, scope: WriteScope) -> Result<()> {
    let series = series_of(target, scope)?;
    let instance = page(client, &event(base, &target.remote_id)?, token).await?;
    if target.etag.as_deref().is_some_and(|cached| instance["changeKey"].as_str() != Some(cached)) {
        return Err(Error(CHANGED.into()));
    }
    let master = match series {
        Some(series) => page(client, &event(base, series)?, token).await?,
        None => Value::Null,
    };
    let body = |draft: &EventDraft| match series {
        Some(_) => series_changes(draft, &instance, &master),
        None => {
            let mut body = changes(draft, &instance, draft.description.as_deref());
            // An occurrence holds no pattern of its own; a single event may be made to repeat.
            // "Does not repeat" on a single event is no change: no recurrence is sent.
            if let Some(preset) = draft.repeat.filter(|p| *p != Repeat::None && target.series_id.is_none()) {
                body["recurrence"] = recurrence(preset, start_day(draft)?, zone(draft), &Value::Null);
            }
            Ok(body)
        }
    };
    let url = event(base, series.unwrap_or(&target.remote_id))?;
    send_zoned(|body| client.patch(url.clone()).json(body), token, draft, body).await.map(drop)
}

/// Delete the occurrence or the whole series. Deleting a meeting on the organizer's calendar
/// sends the guests a cancellation (Graph's event-delete). One already gone is done.
pub(crate) async fn delete(client: &reqwest::Client, base: &str, token: &str, target: &Target, scope: WriteScope) -> Result<()> {
    let id = series_of(target, scope)?.unwrap_or(&target.remote_id);
    let request = client.delete(event(base, id)?).bearer_auth(token);
    let response = request.send().await.map_err(|e| send_failed(NAME, e))?;
    match response.status() {
        StatusCode::NOT_FOUND => Ok(()),
        status if status.is_success() => Ok(()),
        _ => Err(failure(response).await),
    }
}

/// Answer an invitation; Graph sends the answer to the organizer.
pub(crate) async fn respond(client: &reqwest::Client, base: &str, token: &str, target: &Target, response: EventResponse) -> Result<()> {
    let action = match response {
        EventResponse::Accepted => "accept",
        EventResponse::Tentative => "tentativelyAccept",
        EventResponse::Declined => "decline",
        EventResponse::NeedsAction => return Err(Error("An answer cannot be taken back in Outlook Calendar.".into())),
    };
    let url = endpoint(base, &["events", &target.remote_id, action])?;
    send(client.post(url).json(&json!({ "sendResponse": true })), token).await.map(drop)
}

/// The draft as Graph's fields, changing `event` (null for a new one). What the event already
/// has is left out where Graph would otherwise lose more (a room's address, the zone), and so is
/// every "keep" field of the draft that is none. `description` none keeps the body, unless a
/// typed link has nowhere else to go: it then goes on the body's first line.
fn changes(draft: &EventDraft, event: &Value, description: Option<&str>) -> Value {
    let link = if video(event).as_deref() == Some(draft.video_url.as_str()) { "" } else { draft.video_url.as_str() };
    let (location, description) = place_video_link(link, &draft.location, description);
    let zone = zone(draft);
    // A time in the hour repeated when summer time ends is written in UTC, so it means the
    // instant chosen; a series keeps its zone, so it repeats at the same local time.
    let repeats = draft.repeat.is_some_and(|p| p != Repeat::None);
    let at = |utc: Option<i64>, date: Option<&str>| match utc {
        Some(seconds) if !repeats && wall_time_repeats(seconds, zone) => time(utc, None, "UTC"),
        _ => time(utc, date, zone),
    };
    let mut body = json!({
        "subject": draft.title,
        "start": at(draft.start_utc, draft.start_date.as_deref()),
        "end": at(draft.end_utc, draft.end_date.as_deref()),
        "isAllDay": draft.start_utc.is_none(),
        "attendees": attendees(&draft.guests, &event["attendees"]),
    });
    let all_day = event["isAllDay"] == true;
    let same = |key: &str, utc: Option<i64>, date: Option<&str>| when(&event[key], all_day) == Some((utc, date.map(String::from)));
    if same("start", draft.start_utc, draft.start_date.as_deref()) && same("end", draft.end_utc, draft.end_date.as_deref()) {
        unset(&mut body, &["start", "end", "isAllDay"]);
    }
    if event.is_null() || event["location"]["displayName"].as_str().unwrap_or_default() != location {
        body["location"] = json!({ "displayName": location });
    }
    if event.is_null() || (event["showAs"] != "free") != draft.busy {
        body["showAs"] = if draft.busy { "busy" } else { "free" }.into();
    }
    if let Some(visibility) = draft.visibility {
        body["sensitivity"] = if visibility == Visibility::Private { "private" } else { "normal" }.into();
    }
    match draft.reminder_minutes {
        Some(Reminder::None) => body["isReminderOn"] = false.into(),
        Some(Reminder::Minutes(minutes)) => {
            body["isReminderOn"] = true.into();
            body["reminderMinutesBeforeStart"] = minutes.into();
        }
        None => {}
    }
    if !event.is_null() {
        unchanged_guests_and_title(&mut body, draft, event);
    }
    match (description.as_deref(), meeting_html(event)) {
        // A Teams meeting's body holds its join block: the new text goes ahead of it, and the
        // rest is kept as it is.
        (Some(""), Some(_)) => {}
        (Some(text), Some(own)) => {
            let text = escape_html(text).replace("\r\n", "<br>").replace('\n', "<br>");
            body["body"] = json!({ "contentType": "html", "content": first_in_html(own, &format!("{text}<br>")) });
        }
        (Some(text), None) => body["body"] = json!({ "contentType": "text", "content": text }),
        (None, _) => {
            if let Some(kept) = with_link(link, &location, &event["body"]) {
                body["body"] = kept;
            }
        }
    }
    body
}

/// Leaves out the guests when their addresses (in any case) are the event's, and the title when
/// it is the event's, so Graph sends the guests no update for them.
fn unchanged_guests_and_title(body: &mut Value, draft: &EventDraft, event: &Value) {
    let addresses = |list: Vec<&str>| list.into_iter().map(str::to_lowercase).collect::<std::collections::HashSet<_>>();
    let current = event["attendees"].as_array().into_iter().flatten().filter_map(|a| a["emailAddress"]["address"].as_str());
    if addresses(draft.guests.iter().map(|g| g.address.as_str()).collect()) == addresses(current.collect()) {
        unset(body, &["attendees"]);
    }
    if event["subject"] == draft.title.as_str() {
        unset(body, &["subject"]);
    }
}

fn unset(body: &mut Value, keys: &[&str]) {
    if let Some(fields) = body.as_object_mut() {
        keys.iter().for_each(|key| drop(fields.remove(*key)));
    }
}

/// The event's own body with the typed link on its first line; none when the link is already in
/// the location or the body. In an HTML body it is escaped and goes first inside `<body>`.
fn with_link(link: &str, location: &str, own: &Value) -> Option<Value> {
    if link.is_empty() || has_link(location, link) {
        return None;
    }
    let html = own["contentType"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("html"));
    let content = link_first(link, own["content"].as_str().unwrap_or_default(), html)?;
    Some(json!({ "contentType": if html { "html" } else { "text" }, "content": content }))
}

/// The HTML body of an online (Teams) meeting; none for any other event.
fn meeting_html(event: &Value) -> Option<&str> {
    let online = event["onlineMeeting"].is_object() || event["isOnlineMeeting"] == true;
    let html = event["body"]["contentType"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("html"));
    event["body"]["content"].as_str().filter(|_| online && html)
}

/// The zone the times are written in: the event's IANA zone (Graph's dateTimeTimeZone takes
/// them), so a series keeps its local time across summer time; UTC when the time-zone database
/// does not know the zone.
fn zone(draft: &EventDraft) -> &str {
    if is_iana(&draft.zone) && local_time(0, &draft.zone).is_some() { &draft.zone } else { "UTC" }
}

/// The wall time of a UTC instant in `zone` (a zone `zone()` chose, so known; UTC otherwise).
fn wall(seconds: i64, zone: &str) -> Option<chrono::NaiveDateTime> {
    local_time(seconds, zone).or_else(|| chrono::DateTime::from_timestamp(seconds, 0).map(|at| at.naive_utc()))
}

fn wall_time(at: chrono::NaiveDateTime, zone: &str) -> Value {
    json!({ "dateTime": at.format("%Y-%m-%dT%H:%M:%S").to_string(), "timeZone": zone })
}

/// A start or end: an instant as its wall time in `zone`, or a date's midnight in `zone`.
fn time(utc: Option<i64>, date: Option<&str>, zone: &str) -> Value {
    match utc {
        Some(seconds) => match local_time(seconds, zone) {
            Some(at) => wall_time(at, zone),
            None => time(Some(seconds), None, "UTC"),
        },
        None => json!({ "dateTime": format!("{}T00:00:00", date.unwrap_or_default()), "timeZone": zone }),
    }
}

fn day(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.get(..10)?, "%Y-%m-%d").ok()
}

/// The start's date in the zone it is written in: an all-day event's own date, a timed
/// event's local date.
fn start_day(draft: &EventDraft) -> Result<NaiveDate> {
    let date = match draft.start_utc {
        Some(seconds) => wall(seconds, zone(draft)).map(|at| at.date()),
        None => draft.start_date.as_deref().and_then(day),
    };
    date.ok_or_else(|| Error("The event's start is not valid.".into()))
}

/// The guests as Graph's attendees, each address once (in any case): one already on the event
/// keeps their kind (required, optional), a new one is required. Answers are Graph's own.
fn attendees(guests: &[Guest], current: &Value) -> Vec<Value> {
    let current = current.as_array().map(Vec::as_slice).unwrap_or_default();
    let known = |address: &str| {
        current.iter().find(|a| a["emailAddress"]["address"].as_str().is_some_and(|e| e.eq_ignore_ascii_case(address)))
    };
    let added = |guest: &Guest| match guest.name.as_str() {
        "" => json!({ "emailAddress": { "address": guest.address }, "type": "required" }),
        name => json!({ "emailAddress": { "address": guest.address, "name": name }, "type": "required" }),
    };
    let mut seen = std::collections::HashSet::new();
    guests
        .iter()
        .filter(|g| seen.insert(g.address.to_lowercase()))
        .map(|g| match known(&g.address) {
            Some(a) => json!({ "emailAddress": a["emailAddress"], "type": a["type"].as_str().unwrap_or("required") }),
            None => added(g),
        })
        .collect()
}

/// The draft as a change to the series' master: the times move by as much as the occurrence's,
/// and the pattern follows a move to another day. A new preset keeps the series' end and zone.
fn series_changes(draft: &EventDraft, instance: &Value, master: &Value) -> Result<Value> {
    let mut body = changes(draft, master, draft.description.as_deref());
    let zone = zone(draft);
    let (start, days) = moved((draft.start_utc, draft.start_date.as_deref()), instance, master, "start", zone)?;
    let (end, _) = moved((draft.end_utc, draft.end_date.as_deref()), instance, master, "end", zone)?;
    if start.is_null() && end.is_null() {
        unset(&mut body, &["start", "end", "isAllDay"]);
    } else {
        let master_time = |key: &str, moved: Value| if moved.is_null() { body_time(master, key, zone) } else { moved };
        body["start"] = master_time("start", start);
        body["end"] = master_time("end", end);
        body["isAllDay"] = draft.start_utc.is_none().into();
    }
    // The pattern's own start date, or else the master's local date.
    let own = &master["recurrence"];
    let from = own["range"]["startDate"].as_str().and_then(day).or_else(|| date_of(master, zone));
    let start_day = from.ok_or_else(unreadable)? + chrono::Duration::days(days);
    match draft.repeat {
        Some(preset) => body["recurrence"] = recurrence(preset, start_day, zone, &own["range"]),
        None if days != 0 && own.is_object() => body["recurrence"] = shifted(own, start_day, days),
        None => {}
    }
    Ok(body)
}

/// The event's start date: an all-day event's own, a timed event's in `zone`.
fn date_of(event: &Value, zone: &str) -> Option<NaiveDate> {
    match when(&event["start"], event["isAllDay"] == true)? {
        (Some(seconds), _) => wall(seconds, zone).map(|at| at.date()),
        (None, date) => date.as_deref().and_then(day),
    }
}

/// The master's own start or end as written back, when only the other one moved.
fn body_time(master: &Value, key: &str, zone: &str) -> Value {
    match when(&master[key], master["isAllDay"] == true) {
        Some((Some(utc), _)) => time(Some(utc), None, zone),
        Some((None, date)) => time(None, date.as_deref(), zone),
        None => Value::Null,
    }
}

/// The master's start or end moved by as much as the occurrence's (`new` against the
/// occurrence's own) in wall time in `zone`, so a move across a summer-time change keeps the
/// local time; and by how many local days. Null when it does not move.
fn moved(new: (Option<i64>, Option<&str>), instance: &Value, master: &Value, key: &str, zone: &str) -> Result<(Value, i64)> {
    let read = |event: &Value| when(&event[key], event["isAllDay"] == true).ok_or_else(unreadable);
    let (old, at) = (read(instance)?, read(master)?);
    let local = |s: i64| wall(s, zone).ok_or_else(unreadable);
    match (new, old, at) {
        ((Some(new), _), (Some(old), _), (Some(at), _)) => {
            let from = local(at)?;
            let to = from + (local(new)? - local(old)?);
            Ok((if to == from { Value::Null } else { wall_time(to, zone) }, (to.date() - from.date()).num_days()))
        }
        ((None, Some(new)), (None, Some(old)), (None, Some(at))) => {
            let (new, old, at) = (day(new).ok_or_else(unreadable)?, day(&old).ok_or_else(unreadable)?, day(&at).ok_or_else(unreadable)?);
            let to = at + (new - old);
            let date = to.format("%Y-%m-%d").to_string();
            Ok((if to == at { Value::Null } else { time(None, Some(&date), zone) }, (to - at).num_days()))
        }
        _ => Err(Error("All events of a series cannot change between all-day and timed. Change this event only.".into())),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;
    use crate::calendar::model::{EventDraft, EventResponse, Guest, Reminder, Repeat, Visibility, WriteScope};
    use crate::calendar::remote::stand_in::{ok, serve, status, Reply};
    use crate::calendar::remote::{http, is_reconnect, Target};
    use crate::error::Result;

    const TOKEN: &str = "made-up-access-token";
    const START: i64 = 1_796_914_800; // Thu 2026-12-10 15:00:00 UTC
    const STANDUP: i64 = 1_796_889_600; // Thu 2026-12-10 08:00:00 UTC
    const CALENDAR: &str = "AAMkAGcalendar-main=";
    const CHANGED: &str = "This event changed in Outlook Calendar. It was refreshed; try again.";
    const OCCURRENCE: &str = r#"{
      "id": "AAMkAGevent-standup-occurrence-20261210=", "changeKey": "made-up-key-occurrence",
      "type": "occurrence", "seriesMasterId": "AAMkAGevent-standup-master=",
      "subject": "Stand-up", "isAllDay": false,
      "start": { "dateTime": "2026-12-10T08:00:00.0000000", "timeZone": "UTC" },
      "end": { "dateTime": "2026-12-10T08:15:00.0000000", "timeZone": "UTC" },
      "location": { "displayName": "Room 4", "locationEmailAddress": "room4.example@outlook.com" },
      "showAs": "busy", "sensitivity": "normal", "isReminderOn": true, "reminderMinutesBeforeStart": 5,
      "body": { "contentType": "html", "content": "<html><body><p>Agenda</p></body></html>" },
      "onlineMeeting": { "joinUrl": "https://teams.example.com/l/meetup-join/made-up" },
      "organizer": { "emailAddress": { "name": "Robin Example", "address": "robin.example@outlook.com" } },
      "attendees": [
        { "type": "required", "status": { "response": "accepted" }, "emailAddress": { "name": "Kim Example", "address": "kim.example@outlook.com" } },
        { "type": "optional", "status": { "response": "tentativelyAccepted" }, "emailAddress": { "name": "", "address": "lee.example@outlook.com" } }
      ]
    }"#;
    const MASTER: &str = r#"{
      "id": "AAMkAGevent-standup-master=", "changeKey": "made-up-key-master", "type": "seriesMaster",
      "subject": "Stand-up", "isAllDay": false,
      "start": { "dateTime": "2026-12-01T08:00:00.0000000", "timeZone": "UTC" },
      "end": { "dateTime": "2026-12-01T08:15:00.0000000", "timeZone": "UTC" },
      "location": { "displayName": "Room 4" }, "showAs": "busy",
      "recurrence": {
        "pattern": { "type": "daily", "interval": 1 },
        "range": { "type": "noEnd", "startDate": "2026-12-01", "recurrenceTimeZone": "W. Europe Standard Time" }
      },
      "body": { "contentType": "text", "content": "Plain notes" },
      "attendees": [
        { "type": "required", "status": { "response": "declined" }, "emailAddress": { "name": "Kim Example", "address": "kim.example@outlook.com" } }
      ]
    }"#;
    const GYM: &str = r#"{
      "id": "AAMkAGevent-gym-occurrence-20261210=", "changeKey": "made-up-key-gym", "type": "occurrence",
      "seriesMasterId": "AAMkAGevent-gym-master=", "subject": "Gym", "isAllDay": true,
      "start": { "dateTime": "2026-12-10T00:00:00.0000000", "timeZone": "UTC" },
      "end": { "dateTime": "2026-12-11T00:00:00.0000000", "timeZone": "UTC" },
      "location": { "displayName": "" }, "showAs": "free", "attendees": []
    }"#;
    const GYM_MASTER: &str = r#"{
      "id": "AAMkAGevent-gym-master=", "changeKey": "made-up-key-gym-master", "type": "seriesMaster",
      "subject": "Gym", "isAllDay": true,
      "start": { "dateTime": "2026-12-03T00:00:00.0000000", "timeZone": "UTC" },
      "end": { "dateTime": "2026-12-04T00:00:00.0000000", "timeZone": "UTC" },
      "location": { "displayName": "" }, "showAs": "free", "attendees": [],
      "recurrence": {
        "pattern": { "type": "weekly", "interval": 1, "daysOfWeek": ["thursday"], "firstDayOfWeek": "sunday" },
        "range": { "type": "endDate", "startDate": "2026-12-03", "endDate": "2027-03-25", "recurrenceTimeZone": "Europe/Berlin" }
      }
    }"#;

    fn me(base: &str) -> String {
        format!("{base}/v1.0/me")
    }

    fn draft() -> EventDraft {
        EventDraft {
            calendar_id: 1,
            title: "Planning with Kim".into(),
            start_utc: Some(START),
            end_utc: Some(START + 3600),
            start_date: None,
            end_date: None,
            zone: "Europe/Berlin".into(),
            repeat: None,
            guests: vec![
                Guest { address: "kim.example@outlook.com".into(), name: "Kim Example".into() },
                Guest { address: "lee.example@outlook.com".into(), name: String::new() },
            ],
            guests_can_invite: Some(false),
            video_url: String::new(),
            location: String::new(),
            reminder_minutes: Some(Reminder::Minutes(10)),
            description: Some(String::new()),
            visibility: Some(Visibility::Default),
            busy: true,
        }
    }

    fn all_day(start: &str, end: &str) -> EventDraft {
        EventDraft { start_utc: None, end_utc: None, start_date: Some(start.into()), end_date: Some(end.into()), ..draft() }
    }

    /// The stand-up's occurrence as the dialog sends it back unchanged: the same times, room
    /// and guests, and every "keep" field left as it is.
    fn kept() -> EventDraft {
        EventDraft {
            title: "Stand-up".into(),
            start_utc: Some(STANDUP),
            end_utc: Some(STANDUP + 900),
            location: "Room 4".into(),
            guests_can_invite: None,
            reminder_minutes: None,
            description: None,
            visibility: None,
            ..draft()
        }
    }

    fn standup() -> Target {
        Target {
            calendar_remote: CALENDAR.into(),
            remote_id: "AAMkAGevent-standup-occurrence-20261210=".into(),
            series_id: Some("AAMkAGevent-standup-master=".into()),
            etag: Some("made-up-key-occurrence".into()),
        }
    }

    fn gym() -> Target {
        Target {
            remote_id: "AAMkAGevent-gym-occurrence-20261210=".into(),
            series_id: Some("AAMkAGevent-gym-master=".into()),
            etag: Some("made-up-key-gym".into()),
            ..standup()
        }
    }

    fn single() -> Target {
        Target { series_id: None, ..standup() }
    }

    fn request_line(request: &str) -> &str {
        request.lines().next().unwrap()
    }

    fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
        let head = request.split_once("\r\n\r\n").map_or(request, |(head, _)| head);
        head.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    fn body(request: &str) -> Value {
        serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap()
    }

    fn keys(value: &Value) -> Vec<&str> {
        let mut keys: Vec<_> = value.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort();
        keys
    }

    async fn created(d: &EventDraft) -> (Result<String>, Vec<String>) {
        let (base, server) = serve(vec![ok(r#"{ "id": "made-up-new-id" }"#)]).await;
        let id = create(&http().unwrap(), &me(&base), TOKEN, CALENDAR, d).await;
        (id, server.await.unwrap())
    }

    async fn updated(replies: Vec<Reply>, target: &Target, d: &EventDraft, scope: WriteScope) -> (Result<()>, Vec<String>) {
        let (base, server) = serve(replies).await;
        let result = update(&http().unwrap(), &me(&base), TOKEN, target, d, scope).await;
        (result, server.await.unwrap())
    }

    #[tokio::test]
    async fn creating_sends_required_guests_and_the_zone() {
        let link = "https://video.example.com/room-9";
        let mut d = EventDraft { description: Some("Agenda".into()), location: "Room 4".into(), video_url: link.into(), ..draft() };
        d.guests.insert(1, Guest { address: "KIM.Example@outlook.com".into(), name: "Kim again".into() });
        let (id, requests) = created(&d).await;
        assert_eq!(id.unwrap(), "made-up-new-id");
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request_line(request), "POST /v1.0/me/calendars/AAMkAGcalendar-main=/events HTTP/1.1");
        assert_eq!(header(request, "authorization"), Some(format!("Bearer {TOKEN}").as_str()));
        let sent = body(request);
        assert_eq!(keys(&sent), ["attendees", "body", "end", "isAllDay", "isReminderOn", "location", "reminderMinutesBeforeStart", "sensitivity", "showAs", "start", "subject"]);
        assert_eq!(sent["subject"], "Planning with Kim");
        // A timed event is written as its wall time in its own zone (15:00 UTC is 16:00 in Berlin).
        assert_eq!(sent["start"], json!({ "dateTime": "2026-12-10T16:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["end"], json!({ "dateTime": "2026-12-10T17:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["isAllDay"], false);
        // Every guest is required, and an address listed twice (in any case) is invited once.
        assert_eq!(sent["attendees"], json!([
            { "emailAddress": { "address": "kim.example@outlook.com", "name": "Kim Example" }, "type": "required" },
            { "emailAddress": { "address": "lee.example@outlook.com" }, "type": "required" }
        ]));
        assert_eq!(sent["location"], json!({ "displayName": "Room 4" }));
        assert_eq!(sent["body"], json!({ "contentType": "text", "content": format!("{link}\nAgenda") }));
        assert_eq!((&sent["sensitivity"], &sent["showAs"]), (&json!("normal"), &json!("busy")));
        assert_eq!((&sent["isReminderOn"], &sent["reminderMinutesBeforeStart"]), (&json!(true), &json!(10)));

        // Nothing chosen: the defaults, and the mailbox's own default reminder.
        let open = EventDraft { visibility: None, reminder_minutes: None, description: None, guests_can_invite: None, busy: false, ..draft() };
        let (_, requests) = created(&open).await;
        let sent = body(&requests[0]);
        assert_eq!(keys(&sent), ["attendees", "body", "end", "isAllDay", "location", "sensitivity", "showAs", "start", "subject"]);
        assert_eq!((&sent["sensitivity"], &sent["showAs"]), (&json!("normal"), &json!("free")));
        assert_eq!(sent["body"], json!({ "contentType": "text", "content": "" }));
        assert_eq!(sent["location"], json!({ "displayName": "" }));
        let private = EventDraft { visibility: Some(Visibility::Private), reminder_minutes: Some(Reminder::None), ..draft() };
        let sent = body(&created(&private).await.1[0]);
        assert_eq!(sent["sensitivity"], "private");
        assert_eq!(sent["isReminderOn"], false);
        assert_eq!(sent.get("reminderMinutesBeforeStart"), None);
    }

    #[tokio::test]
    async fn presets_become_patterned_recurrence() {
        let berlin = |date: &str| json!({ "type": "noEnd", "startDate": date, "recurrenceTimeZone": "Europe/Berlin" });
        let weekdays = json!(["monday", "tuesday", "wednesday", "thursday", "friday"]);
        let cases = [
            (Repeat::Daily, json!({ "type": "daily", "interval": 1 })),
            (Repeat::Weekdays, json!({ "type": "weekly", "interval": 1, "daysOfWeek": weekdays, "firstDayOfWeek": "sunday" })),
            (Repeat::Weekly, json!({ "type": "weekly", "interval": 1, "daysOfWeek": ["thursday"], "firstDayOfWeek": "sunday" })),
            (Repeat::Monthly, json!({ "type": "absoluteMonthly", "interval": 1, "dayOfMonth": 10 })),
            (Repeat::Yearly, json!({ "type": "absoluteYearly", "interval": 1, "dayOfMonth": 10, "month": 12 })),
        ];
        for (preset, pattern) in cases {
            let (_, requests) = created(&EventDraft { repeat: Some(preset), ..draft() }).await;
            assert_eq!(body(&requests[0])["recurrence"], json!({ "pattern": pattern, "range": berlin("2026-12-10") }), "{preset:?}");
        }
        for repeat in [None, Some(Repeat::None)] {
            let (_, requests) = created(&EventDraft { repeat, ..draft() }).await;
            assert_eq!(body(&requests[0]).get("recurrence"), None, "{repeat:?}");
        }
        // The day is the start's day in the event's zone: 23:30 UTC on Thursday is Friday in Berlin.
        let late = EventDraft { start_utc: Some(START + 8 * 3600 + 1800), end_utc: Some(START + 9 * 3600), repeat: Some(Repeat::Weekly), ..draft() };
        let sent = body(&created(&late).await.1[0]);
        assert_eq!(sent["recurrence"]["pattern"]["daysOfWeek"], json!(["friday"]));
        assert_eq!(sent["recurrence"]["range"]["startDate"], "2026-12-11");
        // An all-day event repeats in its own zone, from its own date.
        let leap = EventDraft { repeat: Some(Repeat::Yearly), ..all_day("2028-02-29", "2028-03-01") };
        let sent = body(&created(&leap).await.1[0]);
        assert_eq!(sent["recurrence"], json!({
            "pattern": { "type": "absoluteYearly", "interval": 1, "dayOfMonth": 29, "month": 2 },
            "range": { "type": "noEnd", "startDate": "2028-02-29", "recurrenceTimeZone": "Europe/Berlin" }
        }));
    }

    #[tokio::test]
    async fn a_weekly_berlin_series_is_sent_in_its_own_zone() {
        // Thursday 10 December 2026, 09:00 in Berlin (08:00 UTC).
        let d = EventDraft { start_utc: Some(STANDUP), end_utc: Some(STANDUP + 1800), repeat: Some(Repeat::Weekly), ..draft() };
        let sent = body(&created(&d).await.1[0]);
        assert_eq!(sent["start"], json!({ "dateTime": "2026-12-10T09:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["end"], json!({ "dateTime": "2026-12-10T09:30:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["recurrence"], json!({
            "pattern": { "type": "weekly", "interval": 1, "daysOfWeek": ["thursday"], "firstDayOfWeek": "sunday" },
            "range": { "type": "noEnd", "startDate": "2026-12-10", "recurrenceTimeZone": "Europe/Berlin" }
        }));
    }

    #[tokio::test]
    async fn a_late_evening_in_los_angeles_repeats_on_its_local_day() {
        // Tuesday 8 December 2026, 23:30 in Los Angeles: Wednesday 07:30 in UTC.
        let tuesday = 1_796_801_400;
        let d = EventDraft { start_utc: Some(tuesday), end_utc: Some(tuesday + 1800), zone: "America/Los_Angeles".into(), repeat: Some(Repeat::Weekly), ..draft() };
        let sent = body(&created(&d).await.1[0]);
        assert_eq!(sent["start"], json!({ "dateTime": "2026-12-08T23:30:00", "timeZone": "America/Los_Angeles" }));
        assert_eq!(sent["recurrence"]["pattern"]["daysOfWeek"], json!(["tuesday"]));
        assert_eq!(sent["recurrence"]["range"], json!({ "type": "noEnd", "startDate": "2026-12-08", "recurrenceTimeZone": "America/Los_Angeles" }));
        let monthly = EventDraft { repeat: Some(Repeat::Monthly), ..d };
        assert_eq!(body(&created(&monthly).await.1[0])["recurrence"]["pattern"]["dayOfMonth"], 8);
    }

    #[tokio::test]
    async fn an_unknown_zone_falls_back_to_utc() {
        for zone in ["Mars/Olympus_Mons", "W. Europe Standard Time", ""] {
            let d = EventDraft { zone: zone.into(), repeat: Some(Repeat::Weekly), ..draft() };
            let sent = body(&created(&d).await.1[0]);
            assert_eq!(sent["start"], json!({ "dateTime": "2026-12-10T15:00:00", "timeZone": "UTC" }), "{zone:?}");
            assert_eq!(sent["end"], json!({ "dateTime": "2026-12-10T16:00:00", "timeZone": "UTC" }), "{zone:?}");
            assert_eq!(sent["recurrence"]["range"]["recurrenceTimeZone"], "UTC", "{zone:?}");
            assert_eq!(sent["recurrence"]["pattern"]["daysOfWeek"], json!(["thursday"]), "{zone:?}");
        }
    }

    #[tokio::test]
    async fn a_series_move_across_the_autumn_change_keeps_the_local_time() {
        // A weekly Berlin series at 09:00. Its Thursday 22 October occurrence (09:00 summer time,
        // 07:00 UTC) moves to Monday 26 October at 09:00 winter time (08:00 UTC), for all events.
        let occurrence = r#"{
          "id": "AAMkAGevent-review-occurrence-20261022=", "changeKey": "made-up-key-review", "type": "occurrence",
          "seriesMasterId": "AAMkAGevent-review-master=", "subject": "Review", "isAllDay": false,
          "start": { "dateTime": "2026-10-22T07:00:00.0000000", "timeZone": "UTC" },
          "end": { "dateTime": "2026-10-22T08:00:00.0000000", "timeZone": "UTC" },
          "location": { "displayName": "" }, "showAs": "busy", "attendees": []
        }"#;
        let master = r#"{
          "id": "AAMkAGevent-review-master=", "changeKey": "made-up-key-review-master", "type": "seriesMaster",
          "subject": "Review", "isAllDay": false,
          "start": { "dateTime": "2026-10-01T07:00:00.0000000", "timeZone": "UTC" },
          "end": { "dateTime": "2026-10-01T08:00:00.0000000", "timeZone": "UTC" },
          "location": { "displayName": "" }, "showAs": "busy", "attendees": [],
          "recurrence": {
            "pattern": { "type": "weekly", "interval": 1, "daysOfWeek": ["thursday"], "firstDayOfWeek": "sunday" },
            "range": { "type": "noEnd", "startDate": "2026-10-01", "recurrenceTimeZone": "Europe/Berlin" }
          }
        }"#;
        let monday = 1_793_001_600; // Mon 2026-10-26 08:00:00 UTC
        let d = EventDraft { title: "Review".into(), start_utc: Some(monday), end_utc: Some(monday + 3600), guests: vec![], ..kept() };
        let target = Target { remote_id: "AAMkAGevent-review-occurrence-20261022=".into(), series_id: Some("AAMkAGevent-review-master=".into()), etag: None, ..standup() };
        let (result, requests) = updated(vec![ok(occurrence), ok(master), ok(master)], &target, &d, WriteScope::Series).await;
        result.unwrap();
        let sent = body(&requests[2]);
        assert_eq!(sent["start"], json!({ "dateTime": "2026-10-05T09:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["end"], json!({ "dateTime": "2026-10-05T10:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["recurrence"]["pattern"]["daysOfWeek"], json!(["monday"]));
        assert_eq!(sent["recurrence"]["range"]["startDate"], "2026-10-05");
    }

    #[tokio::test]
    async fn a_zone_graph_refuses_is_sent_again_in_utc() {
        let refused = r#"{ "error": { "code": "TimeZoneNotSupportedException", "message": "A time zone with name Europe/Madrid robin.example@outlook.com was not found." } }"#;
        let d = EventDraft { zone: "Europe/Madrid".into(), repeat: Some(Repeat::Weekly), ..draft() };
        let (base, server) = serve(vec![status("400 Bad Request", refused), ok(r#"{ "id": "made-up-new-id" }"#)]).await;
        let id = create(&http().unwrap(), &me(&base), TOKEN, CALENDAR, &d).await.unwrap();
        assert_eq!(id, "made-up-new-id");
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(body(&requests[0])["start"], json!({ "dateTime": "2026-12-10T16:00:00", "timeZone": "Europe/Madrid" }));
        let again = body(&requests[1]);
        assert_eq!(request_line(&requests[1]), "POST /v1.0/me/calendars/AAMkAGcalendar-main=/events HTTP/1.1");
        assert_eq!(again["start"], json!({ "dateTime": "2026-12-10T15:00:00", "timeZone": "UTC" }));
        assert_eq!(again["end"], json!({ "dateTime": "2026-12-10T16:00:00", "timeZone": "UTC" }));
        assert_eq!(again["recurrence"]["range"]["recurrenceTimeZone"], "UTC");
        // An edit too, and only once: a second refusal is an error that does not quote Graph.
        let (result, requests) = updated(vec![ok(OCCURRENCE), status("400 Bad Request", refused), status("400 Bad Request", refused)], &single(), &EventDraft { zone: "Europe/Madrid".into(), ..draft() }, WriteScope::This).await;
        let error = result.unwrap_err();
        assert_eq!(requests.len(), 3);
        assert_eq!(body(&requests[2])["start"]["timeZone"], "UTC");
        assert!(error.0.contains("400") && !error.0.contains("Madrid") && !error.0.contains("robin"), "{}", error.0);
        // Any other 400 is not sent again.
        let other = r#"{ "error": { "code": "ErrorInvalidRequest", "message": "robin.example@outlook.com" } }"#;
        let (base, server) = serve(vec![status("400 Bad Request", other)]).await;
        let error = create(&http().unwrap(), &me(&base), TOKEN, CALENDAR, &d).await.unwrap_err();
        assert!(error.0.contains("400") && !error.0.contains("robin"), "{}", error.0);
        assert_eq!(server.await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_teams_meetings_body_keeps_its_join_block() {
        let block = r#"<div class=\"teams\"><a href=\"https://teams.example.com/l/meetup-join/made-up\">Join the meeting now</a></div>"#;
        let meeting = OCCURRENCE.replace("<p>Agenda</p>", &format!("<p>Agenda</p>{block}"));
        let d = EventDraft { description: Some("New <notes> & more\nLine two".into()), ..kept() };
        let (result, requests) = updated(vec![ok(&meeting), ok(&meeting)], &single(), &d, WriteScope::This).await;
        result.unwrap();
        let sent = body(&requests[1]);
        assert_eq!(sent["body"]["contentType"], "html");
        let content = sent["body"]["content"].as_str().unwrap();
        assert!(content.starts_with("<html><body>New &lt;notes&gt; &amp; more<br>Line two<br>"), "{content}");
        assert!(content.contains(r#"<a href="https://teams.example.com/l/meetup-join/made-up">Join the meeting now</a></div>"#), "{content}");
        // `isOnlineMeeting` alone counts as well.
        let flagged = meeting.replace(r#""onlineMeeting": { "joinUrl": "https://teams.example.com/l/meetup-join/made-up" },"#, r#""isOnlineMeeting": true,"#);
        let (_, requests) = updated(vec![ok(&flagged), ok(&flagged)], &single(), &d, WriteScope::This).await;
        assert!(body(&requests[1])["body"]["content"].as_str().unwrap().contains("Join the meeting now"));
    }

    #[tokio::test]
    async fn a_reminder_only_edit_sends_no_guests_or_title() {
        // The same guests in another case and order are the same guests.
        let mut d = EventDraft { reminder_minutes: Some(Reminder::Minutes(30)), ..kept() };
        d.guests = vec![
            Guest { address: "LEE.example@outlook.com".into(), name: String::new() },
            Guest { address: "kim.example@outlook.com".into(), name: "Kim".into() },
        ];
        let (result, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &single(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(keys(&body(&requests[1])), ["isReminderOn", "reminderMinutesBeforeStart"]);
    }

    #[tokio::test]
    async fn editing_this_or_the_series_targets_the_right_id() {
        let d = EventDraft { title: "Stand-up (moved)".into(), ..kept() };
        let (result, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(request_line(&requests[0]), "GET /v1.0/me/events/AAMkAGevent-standup-occurrence-20261210= HTTP/1.1");
        assert_eq!(header(&requests[0], "prefer"), Some("outlook.timezone=\"UTC\""));
        assert_eq!(request_line(&requests[1]), "PATCH /v1.0/me/events/AAMkAGevent-standup-occurrence-20261210= HTTP/1.1");
        assert_eq!(header(&requests[1], "authorization"), Some(format!("Bearer {TOKEN}").as_str()));
        let sent = body(&requests[1]);
        assert_eq!(sent["subject"], "Stand-up (moved)");
        assert_eq!(sent.get("recurrence"), None, "an occurrence has no pattern of its own");

        // The series: the master moves by as much as the occurrence did (an hour later), and
        // is written in the event's zone (09:00 UTC is 10:00 in Berlin).
        let later = EventDraft { start_utc: Some(STANDUP + 3600), end_utc: Some(STANDUP + 3600 + 900), ..d.clone() };
        let (result, requests) = updated(vec![ok(OCCURRENCE), ok(MASTER), ok(MASTER)], &standup(), &later, WriteScope::Series).await;
        result.unwrap();
        assert_eq!(requests.len(), 3);
        assert_eq!(request_line(&requests[1]), "GET /v1.0/me/events/AAMkAGevent-standup-master= HTTP/1.1");
        assert_eq!(request_line(&requests[2]), "PATCH /v1.0/me/events/AAMkAGevent-standup-master= HTTP/1.1");
        let sent = body(&requests[2]);
        assert_eq!(sent["start"], json!({ "dateTime": "2026-12-01T10:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["end"], json!({ "dateTime": "2026-12-01T10:15:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent.get("recurrence"), None, "the same day: the series' pattern is kept");

        // A single event has no series to change; nothing is sent.
        let error = update(&http().unwrap(), &me("http://127.0.0.1:9"), TOKEN, &Target { series_id: None, ..standup() }, &d, WriteScope::Series).await.unwrap_err();
        assert_eq!(error.0, "This event does not repeat.");
    }

    #[tokio::test]
    async fn a_title_only_edit_keeps_reminder_sensitivity_body_times_and_pattern() {
        let d = EventDraft { title: "Stand-up (new name)".into(), ..kept() };
        let (result, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &single(), &d, WriteScope::This).await;
        result.unwrap();
        let sent = body(&requests[1]);
        assert_eq!(keys(&sent), ["subject"], "{sent}");
        // A guest added: the list is written, and guests who stay keep their kind; their answers
        // are Graph's own.
        let mut more = d.clone();
        more.guests.push(Guest { address: "pat.example@outlook.com".into(), name: String::new() });
        let (_, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &single(), &more, WriteScope::This).await;
        assert_eq!(body(&requests[1])["attendees"], json!([
            { "emailAddress": { "name": "Kim Example", "address": "kim.example@outlook.com" }, "type": "required" },
            { "emailAddress": { "name": "", "address": "lee.example@outlook.com" }, "type": "optional" },
            { "emailAddress": { "address": "pat.example@outlook.com" }, "type": "required" }
        ]));
        // Each kept field that is changed is written.
        let changed = EventDraft { reminder_minutes: Some(Reminder::None), visibility: Some(Visibility::Private), busy: false, ..d.clone() };
        let (_, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &single(), &changed, WriteScope::This).await;
        let sent = body(&requests[1]);
        assert_eq!(keys(&sent), ["isReminderOn", "sensitivity", "showAs", "subject"]);
        assert_eq!((&sent["isReminderOn"], &sent["sensitivity"], &sent["showAs"]), (&json!(false), &json!("private"), &json!("free")));
        let minutes = EventDraft { reminder_minutes: Some(Reminder::Minutes(30)), description: Some("New notes".into()), ..d.clone() };
        let plain = OCCURRENCE.replace(r#""onlineMeeting": { "joinUrl": "https://teams.example.com/l/meetup-join/made-up" },"#, "");
        let (_, requests) = updated(vec![ok(&plain), ok(&plain)], &single(), &minutes, WriteScope::This).await;
        let sent = body(&requests[1]);
        assert_eq!((&sent["isReminderOn"], &sent["reminderMinutesBeforeStart"]), (&json!(true), &json!(30)));
        assert_eq!(sent["body"], json!({ "contentType": "text", "content": "New notes" }));
        // A single event may be made to repeat.
        let repeats = EventDraft { repeat: Some(Repeat::Daily), ..d };
        let (_, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &single(), &repeats, WriteScope::This).await;
        assert_eq!(body(&requests[1])["recurrence"]["pattern"], json!({ "type": "daily", "interval": 1 }));
    }

    #[tokio::test]
    async fn a_typed_link_goes_on_the_kept_bodys_first_line() {
        let link = "https://video.example.com/room-9?id=1&pwd=2";
        let d = EventDraft { video_url: link.into(), ..kept() };
        let (result, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &single(), &d, WriteScope::This).await;
        result.unwrap();
        let sent = body(&requests[1]);
        assert_eq!(sent.get("location"), None, "the room stays");
        let escaped = "https://video.example.com/room-9?id=1&amp;pwd=2";
        assert_eq!(sent["body"], json!({ "contentType": "html", "content": format!("<html><body>{escaped}<br><p>Agenda</p></body></html>") }));
        // A longer link that starts with the typed one is another link (R-34).
        let longer = OCCURRENCE.replace("<p>Agenda</p>", "<p>https://video.example.com/room-9?id=1&amp;pwd=23</p>");
        let (_, requests) = updated(vec![ok(&longer), ok(&longer)], &single(), &d, WriteScope::This).await;
        assert!(body(&requests[1])["body"]["content"].as_str().unwrap().contains(&format!("{escaped}<br>")));
        // Already in the body: not added again.
        let present = OCCURRENCE.replace("<p>Agenda</p>", &format!("<p><a href=\\\"{escaped}\\\">Join</a></p>"));
        let (_, requests) = updated(vec![ok(&present), ok(&present)], &single(), &d, WriteScope::This).await;
        assert_eq!(body(&requests[1]).get("body"), None);
        // The event's own Teams link typed back is not added at all.
        let own = EventDraft { video_url: "https://teams.example.com/l/meetup-join/made-up".into(), ..kept() };
        let (_, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &single(), &own, WriteScope::This).await;
        assert_eq!(keys(&body(&requests[1])), Vec::<&str>::new());
    }

    #[tokio::test]
    async fn a_series_moved_to_another_day_repeats_on_the_new_day() {
        let friday = EventDraft { title: "Gym".into(), guests: vec![], busy: false, ..all_day("2026-12-11", "2026-12-12") };
        let d = EventDraft { location: String::new(), guests_can_invite: None, reminder_minutes: None, description: None, visibility: None, ..friday };
        let (result, requests) = updated(vec![ok(GYM), ok(GYM_MASTER), ok(GYM_MASTER)], &gym(), &d, WriteScope::Series).await;
        result.unwrap();
        let sent = body(&requests[2]);
        assert_eq!(request_line(&requests[2]), "PATCH /v1.0/me/events/AAMkAGevent-gym-master= HTTP/1.1");
        assert_eq!(sent["start"], json!({ "dateTime": "2026-12-04T00:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["end"], json!({ "dateTime": "2026-12-05T00:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["recurrence"], json!({
            "pattern": { "type": "weekly", "interval": 1, "daysOfWeek": ["friday"], "firstDayOfWeek": "sunday" },
            "range": { "type": "endDate", "startDate": "2026-12-04", "endDate": "2027-03-25", "recurrenceTimeZone": "Europe/Berlin" }
        }));
        // A new preset keeps the series' end and zone.
        let monthly = EventDraft { repeat: Some(Repeat::Monthly), ..d.clone() };
        let (_, requests) = updated(vec![ok(GYM), ok(GYM_MASTER), ok(GYM_MASTER)], &gym(), &monthly, WriteScope::Series).await;
        assert_eq!(body(&requests[2])["recurrence"], json!({
            "pattern": { "type": "absoluteMonthly", "interval": 1, "dayOfMonth": 4 },
            "range": { "type": "endDate", "startDate": "2026-12-04", "endDate": "2027-03-25", "recurrenceTimeZone": "Europe/Berlin" }
        }));
        let stop = EventDraft { repeat: Some(Repeat::None), ..d.clone() };
        let (_, requests) = updated(vec![ok(GYM), ok(GYM_MASTER), ok(GYM_MASTER)], &gym(), &stop, WriteScope::Series).await;
        assert_eq!(body(&requests[2])["recurrence"], Value::Null);
        assert!(body(&requests[2]).get("recurrence").is_some());
        // All-day and timed cannot swap for a whole series.
        let timed = EventDraft { start_utc: Some(START), end_utc: Some(START + 3600), start_date: None, end_date: None, ..d };
        let (result, requests) = updated(vec![ok(GYM), ok(GYM_MASTER)], &gym(), &timed, WriteScope::Series).await;
        assert!(result.unwrap_err().0.contains("all-day and timed"));
        assert_eq!(requests.len(), 2, "nothing written");
    }

    #[tokio::test]
    async fn a_single_events_edit_sends_no_recurrence_unless_it_is_made_to_repeat() {
        let single_event = OCCURRENCE.replace("\"type\": \"occurrence\", \"seriesMasterId\": \"AAMkAGevent-standup-master=\",", "\"type\": \"singleInstance\",");
        // The dialog sends "does not repeat" for a single event it leaves as it is.
        let d = EventDraft { repeat: Some(Repeat::None), title: "Stand-up again".into(), ..kept() };
        let (result, requests) = updated(vec![ok(&single_event), ok(&single_event)], &single(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(keys(&body(&requests[1])), ["subject"]);
        let weekly = EventDraft { repeat: Some(Repeat::Weekly), ..d };
        let (_, requests) = updated(vec![ok(&single_event), ok(&single_event)], &single(), &weekly, WriteScope::This).await;
        assert_eq!(body(&requests[1])["recurrence"]["pattern"]["daysOfWeek"], json!(["thursday"]));
    }

    #[tokio::test]
    async fn a_time_in_the_repeated_autumn_hour_is_written_in_utc() {
        // Berlin's clocks go back from 03:00 to 02:00 on 25 October 2026: 02:30 comes twice, at
        // 00:30 and at 01:30 UTC. Written in UTC, the event keeps the instant chosen.
        let (first, second) = (1_792_888_200, 1_792_891_800); // 2026-10-25 00:30 and 01:30 UTC
        for (start, utc) in [(first, "2026-10-25T00:30:00"), (second, "2026-10-25T01:30:00")] {
            let d = EventDraft { start_utc: Some(start), end_utc: Some(second + 3600), ..draft() };
            let sent = body(&created(&d).await.1[0]);
            assert_eq!(sent["start"], json!({ "dateTime": utc, "timeZone": "UTC" }));
            assert_eq!(sent["end"], json!({ "dateTime": "2026-10-25T03:30:00", "timeZone": "Europe/Berlin" }), "not in the repeated hour");
        }
        // A series keeps its zone, so it repeats at the same local time.
        let daily = EventDraft { start_utc: Some(second), end_utc: Some(second + 3600), repeat: Some(Repeat::Daily), ..draft() };
        let sent = body(&created(&daily).await.1[0]);
        assert_eq!(sent["start"], json!({ "dateTime": "2026-10-25T02:30:00", "timeZone": "Europe/Berlin" }));
    }

    #[tokio::test]
    async fn deleting_a_meeting_notifies_the_guests() {
        // Graph: deleting a meeting on the organizer's calendar sends the guests a cancellation,
        // so a DELETE is all it takes (no separate POST /cancel).
        let (base, server) = serve(vec![status("204 No Content", "")]).await;
        delete(&http().unwrap(), &me(&base), TOKEN, &standup(), WriteScope::This).await.unwrap();
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(request_line(&requests[0]), "DELETE /v1.0/me/events/AAMkAGevent-standup-occurrence-20261210= HTTP/1.1");
        assert_eq!(header(&requests[0], "authorization"), Some(format!("Bearer {TOKEN}").as_str()));
        let (base, server) = serve(vec![status("204 No Content", "")]).await;
        delete(&http().unwrap(), &me(&base), TOKEN, &standup(), WriteScope::Series).await.unwrap();
        assert_eq!(request_line(&server.await.unwrap()[0]), "DELETE /v1.0/me/events/AAMkAGevent-standup-master= HTTP/1.1");
        // One already gone is done.
        let missing = r#"{ "error": { "code": "ErrorItemNotFound", "message": "The specified object was not found in the store." } }"#;
        let (base, _server) = serve(vec![status("404 Not Found", missing)]).await;
        delete(&http().unwrap(), &me(&base), TOKEN, &standup(), WriteScope::This).await.unwrap();
        let error = delete(&http().unwrap(), &me("http://127.0.0.1:9"), TOKEN, &single(), WriteScope::Series).await.unwrap_err();
        assert_eq!(error.0, "This event does not repeat.");
    }

    #[tokio::test]
    async fn an_rsvp_posts_the_matching_action_with_send_response() {
        for (response, action) in [(EventResponse::Accepted, "accept"), (EventResponse::Tentative, "tentativelyAccept"), (EventResponse::Declined, "decline")] {
            let (base, server) = serve(vec![status("202 Accepted", "")]).await;
            respond(&http().unwrap(), &me(&base), TOKEN, &standup(), response).await.unwrap();
            let requests = server.await.unwrap();
            assert_eq!(requests.len(), 1);
            assert_eq!(request_line(&requests[0]), format!("POST /v1.0/me/events/AAMkAGevent-standup-occurrence-20261210=/{action} HTTP/1.1"));
            assert_eq!(body(&requests[0]), json!({ "sendResponse": true }));
        }
        let error = respond(&http().unwrap(), &me("http://127.0.0.1:9"), TOKEN, &standup(), EventResponse::NeedsAction).await.unwrap_err();
        assert!(error.0.contains("cannot"), "{}", error.0);
    }

    #[tokio::test]
    async fn an_all_day_event_is_written_as_midnight_dates() {
        let (_, requests) = created(&all_day("2026-12-12", "2026-12-16")).await;
        let sent = body(&requests[0]);
        assert_eq!(sent["isAllDay"], true);
        assert_eq!(sent["start"], json!({ "dateTime": "2026-12-12T00:00:00", "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["end"], json!({ "dateTime": "2026-12-16T00:00:00", "timeZone": "Europe/Berlin" }));
        // No zone, or a zone that is not an IANA name: UTC midnight.
        for zone in ["", "W. Europe Standard Time"] {
            let (_, requests) = created(&EventDraft { zone: zone.into(), ..all_day("2026-12-12", "2026-12-13") }).await;
            assert_eq!(body(&requests[0])["start"], json!({ "dateTime": "2026-12-12T00:00:00", "timeZone": "UTC" }), "{zone:?}");
        }
        // A timed event made all-day on its own is written as dates as well.
        let d = EventDraft { start_utc: None, end_utc: None, start_date: Some("2026-12-10".into()), end_date: Some("2026-12-11".into()), ..kept() };
        let (_, requests) = updated(vec![ok(OCCURRENCE), ok(OCCURRENCE)], &standup(), &d, WriteScope::This).await;
        let sent = body(&requests[1]);
        assert_eq!((&sent["isAllDay"], &sent["start"]["dateTime"], &sent["end"]["dateTime"]), (&json!(true), &json!("2026-12-10T00:00:00"), &json!("2026-12-11T00:00:00")));
    }

    #[tokio::test]
    async fn a_changed_event_is_not_overwritten() {
        let stale = Target { etag: Some("made-up-key-older".into()), ..standup() };
        let (result, requests) = updated(vec![ok(OCCURRENCE)], &stale, &kept(), WriteScope::This).await;
        assert_eq!(result.unwrap_err().0, CHANGED);
        assert_eq!(requests.len(), 1, "nothing written");
    }

    #[tokio::test]
    async fn write_errors_map_as_reads_do() {
        let denied = r#"{ "error": { "code": "ErrorAccessDenied", "message": "Access is denied." } }"#;
        for reply in [status("401 Unauthorized", ""), status("403 Forbidden", denied)] {
            let (base, _server) = serve(vec![reply]).await;
            let error = create(&http().unwrap(), &me(&base), TOKEN, CALENDAR, &draft()).await.unwrap_err();
            assert!(is_reconnect(&error), "{}", error.0);
        }
        let busy = r#"{ "error": { "code": "ErrorInternalServerError", "message": "robin.example@outlook.com failed" } }"#;
        let (base, _server) = serve(vec![ok(OCCURRENCE), status("500 Internal Server Error", busy)]).await;
        let error = update(&http().unwrap(), &me(&base), TOKEN, &standup(), &kept(), WriteScope::This).await.unwrap_err();
        assert!(!is_reconnect(&error) && error.0.contains("500"), "{}", error.0);
        assert!(!error.0.contains("robin") && !error.0.contains(TOKEN), "{}", error.0);
        let (base, _server) = serve(vec![status("403 Forbidden", busy)]).await;
        let error = respond(&http().unwrap(), &me(&base), TOKEN, &standup(), EventResponse::Accepted).await.unwrap_err();
        assert!(!is_reconnect(&error) && error.0.contains("403"), "{}", error.0);
        // A calendar or event id of "." or ".." is refused before anything is sent.
        let error = create(&http().unwrap(), &me("http://127.0.0.1:9"), TOKEN, "..", &draft()).await.unwrap_err();
        assert_eq!(error.0, "Outlook Calendar's address is not valid.");
    }
}
