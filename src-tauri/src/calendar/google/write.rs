//! Google Calendar writes: create, change and delete an event, and answer an invitation. Google
//! sends the invitations and updates to the guests (`sendUpdates=all`).

use reqwest::header::IF_MATCH;
use reqwest::{RequestBuilder, StatusCode, Url};
use serde_json::{json, Value};

use super::{endpoint, failure, video, when, NAME};
use crate::calendar::model::{EventDraft, EventResponse, Guest, Reminder, Visibility, WriteScope};
use crate::calendar::remote::{has_link, link_first, place_video_link, read_capped, rfc3339, rrule, send_failed, Target, MAX_PAGE_BYTES};
use crate::error::{Error, Result};

/// What a write answers when the event changed at Google since it was read.
const CHANGED: &str = "This event changed in Google Calendar. It was refreshed; try again.";

/// One calendar of the account, as the API addresses it.
struct Calendar<'a> {
    client: &'a reqwest::Client,
    base: &'a str,
    token: &'a str,
    id: &'a str,
}

impl Calendar<'_> {
    /// The calendar's events, or one event; a write tells the guests (`sendUpdates=all`).
    fn url(&self, event: Option<&str>, write: bool) -> Result<Url> {
        let mut url = endpoint(self.base, &["calendars", self.id, "events"])?;
        if let Some(event) = event {
            url = endpoint(url.as_str(), &[event])?;
        }
        if write {
            url.query_pairs_mut().append_pair("sendUpdates", "all");
        }
        Ok(url)
    }

    async fn send(&self, request: RequestBuilder) -> Result<reqwest::Response> {
        request.bearer_auth(self.token).send().await.map_err(|e| send_failed(NAME, e))
    }

    async fn get(&self, event: &str) -> Result<Value> {
        answer(self.send(self.client.get(self.url(Some(event), false)?)).await?).await
    }

    /// Change the event's fields in `body`, only if it is still at `etag` when one is known.
    async fn patch(&self, event: &str, etag: Option<&str>, body: &Value) -> Result<()> {
        let mut request = self.client.patch(self.url(Some(event), true)?).json(body);
        if let Some(etag) = etag {
            request = request.header(IF_MATCH, etag);
        }
        answer(self.send(request).await?).await.map(drop)
    }
}

fn calendar<'a>(client: &'a reqwest::Client, base: &'a str, token: &'a str, id: &'a str) -> Calendar<'a> {
    Calendar { client, base, token, id }
}

/// A reply's JSON (null when empty). 412 is a changed event; other failures map as for reads.
async fn answer(response: reqwest::Response) -> Result<Value> {
    match response.status() {
        StatusCode::PRECONDITION_FAILED => Err(Error(CHANGED.into())),
        status if !status.is_success() => Err(failure(response).await),
        _ => {
            let body = read_capped(response, MAX_PAGE_BYTES).await?;
            if body.is_empty() {
                return Ok(Value::Null);
            }
            serde_json::from_slice(&body).map_err(|_| unreadable())
        }
    }
}

fn unreadable() -> Error {
    Error(format!("{NAME} sent a reply this app cannot read."))
}

/// Create the event in the calendar; Google invites its guests. Answers the new event's id.
pub(crate) async fn create(client: &reqwest::Client, base: &str, token: &str, calendar_remote: &str, draft: &EventDraft) -> Result<String> {
    let at = calendar(client, base, token, calendar_remote);
    let mut body = changes(draft, &Value::Null, Some(draft.description.as_deref().unwrap_or_default()));
    // A new event has nothing to clear, and gets the defaults for what the draft leaves open.
    for key in ["start", "end"] {
        body[key].as_object_mut().into_iter().for_each(|time| time.retain(|_, value| !value.is_null()));
    }
    let defaults = [("guestsCanInviteOthers", json!(false)), ("visibility", json!("default")), ("reminders", json!({ "useDefault": true }))];
    for (key, default) in defaults {
        if body.get(key).is_none() {
            body[key] = default;
        }
    }
    // Rules name no day (RFC 5545 §3.3.10: they repeat from the start), so a series moved to
    // another day later repeats on that day.
    if let Some(rule) = draft.repeat.and_then(|preset| rrule(preset, None)) {
        body["recurrence"] = json!([rule]);
    }
    let event = answer(at.send(client.post(at.url(None, true)?).json(&body)).await?).await?;
    event["id"].as_str().map(String::from).ok_or_else(unreadable)
}

/// Change the instance (`This`) or the whole series to the draft. A series' master moves by as
/// much as the instance did. Nothing is written when the event changed since it was cached.
pub(crate) async fn update(client: &reqwest::Client, base: &str, token: &str, target: &Target, draft: &EventDraft, scope: WriteScope) -> Result<()> {
    let series = match scope {
        WriteScope::Series => Some(target.series_id.as_deref().ok_or_else(|| Error("This event does not repeat.".into()))?),
        WriteScope::This => None,
    };
    let at = calendar(client, base, token, &target.calendar_remote);
    let instance = at.get(&target.remote_id).await?;
    let current = instance["etag"].as_str();
    if target.etag.as_deref().is_some_and(|cached| current != Some(cached)) {
        return Err(Error(CHANGED.into()));
    }
    let Some(series) = series else {
        let mut body = changes(draft, &instance, draft.description.as_deref());
        // An instance holds no rule of its own; a single event may be made to repeat.
        if let Some(rule) = draft.repeat.filter(|_| target.series_id.is_none()).and_then(|p| rrule(p, None)) {
            body["recurrence"] = json!([rule]);
        }
        return at.patch(&target.remote_id, current, &body).await;
    };
    let master = at.get(series).await?;
    let body = series_changes(draft, &instance, &master)?;
    at.patch(series, master["etag"].as_str(), &body).await
}

/// Delete the instance or the whole series; Google tells the guests. One already gone is done.
pub(crate) async fn delete(client: &reqwest::Client, base: &str, token: &str, target: &Target, scope: WriteScope) -> Result<()> {
    let id = match scope {
        WriteScope::Series => target.series_id.as_deref().ok_or_else(|| Error("This event does not repeat.".into()))?,
        WriteScope::This => &target.remote_id,
    };
    let at = calendar(client, base, token, &target.calendar_remote);
    let response = at.send(client.delete(at.url(Some(id), true)?)).await?;
    if response.status() == StatusCode::GONE {
        return Ok(());
    }
    answer(response).await.map(drop)
}

/// Answer an invitation: the user's own response changes, every other guest stays as Google has
/// them, and the event must not have changed in between.
pub(crate) async fn respond(client: &reqwest::Client, base: &str, token: &str, target: &Target, response: EventResponse) -> Result<()> {
    let at = calendar(client, base, token, &target.calendar_remote);
    let event = at.get(&target.remote_id).await?;
    let mut attendees = event["attendees"].as_array().cloned().unwrap_or_default();
    let me = attendees.iter_mut().find(|a| a["self"] == true).ok_or_else(|| Error("You are not a guest of this event.".into()))?;
    me["responseStatus"] = match response {
        EventResponse::Accepted => "accepted",
        EventResponse::Tentative => "tentative",
        EventResponse::Declined => "declined",
        EventResponse::NeedsAction => "needsAction",
    }
    .into();
    at.patch(&target.remote_id, event["etag"].as_str(), &json!({ "attendees": attendees })).await
}

/// The draft as Google's fields, changing `event` (null for a new one). `description` none
/// leaves the event's description as it is, unless a typed link has nowhere else to go: it then
/// goes on that description's first line. A typed link that is the event's own call link is
/// not added again, and guests who stay keep their answers.
fn changes(draft: &EventDraft, event: &Value, description: Option<&str>) -> Value {
    let link = if video(event).as_deref() == Some(draft.video_url.as_str()) { "" } else { draft.video_url.as_str() };
    let (location, mut description) = place_video_link(link, &draft.location, description);
    let own = event["description"].as_str().unwrap_or_default();
    if description.is_none() && !link.is_empty() && !has_link(&location, link) {
        // Google descriptions may be HTML (they hold tags), where the link is escaped and a
        // newline is no line break.
        description = link_first(link, own, own.contains('<'));
    }
    let mut body = json!({
        "summary": draft.title,
        "start": time(draft.start_utc, draft.start_date.as_deref(), &draft.zone),
        "end": time(draft.end_utc, draft.end_date.as_deref(), &draft.zone),
        "location": location,
        "attendees": attendees(&draft.guests, &event["attendees"]),
        "transparency": if draft.busy { "opaque" } else { "transparent" },
    });
    // None keeps what Google has: the key is left out.
    if let Some(can) = draft.guests_can_invite {
        body["guestsCanInviteOthers"] = can.into();
    }
    if let Some(visibility) = draft.visibility {
        body["visibility"] = match visibility {
            Visibility::Default => "default",
            Visibility::Public => "public",
            Visibility::Private => "private",
        }
        .into();
    }
    if let Some(reminder) = draft.reminder_minutes {
        let overrides = match reminder {
            Reminder::None => json!([]),
            Reminder::Minutes(minutes) => json!([{ "method": "popup", "minutes": minutes }]),
        };
        body["reminders"] = json!({ "useDefault": false, "overrides": overrides });
    }
    if let Some(description) = description {
        body["description"] = description.into();
    }
    body
}

/// A start or end. The other kind is cleared, so a change between all-day and timed holds.
fn time(utc: Option<i64>, date: Option<&str>, zone: &str) -> Value {
    let mut time = match utc {
        Some(seconds) => json!({ "dateTime": rfc3339(seconds), "date": null }),
        None => json!({ "date": date, "dateTime": null }),
    };
    if !zone.is_empty() {
        time["timeZone"] = zone.into();
    }
    time
}

/// The guests as Google's attendees, each address once (in any case): one already on the event
/// stays as Google has them (with their answer), a new one is added by address and name.
fn attendees(guests: &[Guest], current: &Value) -> Vec<Value> {
    let current = current.as_array().map(Vec::as_slice).unwrap_or_default();
    let known = |address: &str| current.iter().find(|a| a["email"].as_str().is_some_and(|e| e.eq_ignore_ascii_case(address)));
    let added = |guest: &Guest| match guest.name.as_str() {
        "" => json!({ "email": guest.address }),
        name => json!({ "email": guest.address, "displayName": name }),
    };
    let mut seen = std::collections::HashSet::new();
    guests
        .iter()
        .filter(|g| seen.insert(g.address.to_lowercase()))
        .map(|g| known(&g.address).cloned().unwrap_or_else(|| added(g)))
        .collect()
}

/// The draft as a change to the series' master: the times move by as much as the instance's,
/// and a new rule replaces the old one, keeping the master's other lines (excluded days).
fn series_changes(draft: &EventDraft, instance: &Value, master: &Value) -> Result<Value> {
    let mut body = changes(draft, master, draft.description.as_deref());
    body["start"] = moved((draft.start_utc, draft.start_date.as_deref()), &instance["start"], &master["start"], &draft.zone)?;
    body["end"] = moved((draft.end_utc, draft.end_date.as_deref()), &instance["end"], &master["end"], &draft.zone)?;
    if let Some(preset) = draft.repeat {
        let kept = master["recurrence"].as_array().into_iter().flatten().filter(|line| !line.as_str().is_some_and(|l| l.starts_with("RRULE:")));
        body["recurrence"] = match rrule(preset, None) {
            Some(rule) => std::iter::once(Value::from(rule)).chain(kept.cloned()).collect(),
            None => json!([]),
        };
    }
    Ok(body)
}

/// The master's start or end, moved by as much as the instance's: `new` against `old`.
fn moved(new: (Option<i64>, Option<&str>), old: &Value, master: &Value, zone: &str) -> Result<Value> {
    let day = |d: &str| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok();
    let (old, master) = (when(old).ok_or_else(unreadable)?, when(master).ok_or_else(unreadable)?);
    match (new, old, master) {
        ((Some(new), _), (Some(old), _), (Some(master), _)) => Ok(time(Some(master + new - old), None, zone)),
        ((None, Some(new)), (None, Some(old)), (None, Some(master))) => {
            let (new, old, master) = (day(new).ok_or_else(unreadable)?, day(&old).ok_or_else(unreadable)?, day(&master).ok_or_else(unreadable)?);
            let date = (master + (new - old)).format("%Y-%m-%d").to_string();
            Ok(time(None, Some(&date), zone))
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

    const TOKEN: &str = "made-up-access-token";
    const START: i64 = 1_796_914_800; // Thu 2026-12-10 15:00:00 UTC
    const MEET: &str = "https://meet.google.com/abc-defg-hij";
    const CHANGED: &str = "This event changed in Google Calendar. It was refreshed; try again.";
    const INSTANCE: &str = r#"{
      "id": "standup4d5e6f_20261210T080000Z", "etag": "\"3301000000000007\"", "status": "confirmed",
      "summary": "Stand-up", "recurringEventId": "standup4d5e6f", "location": "",
      "start": { "dateTime": "2026-12-10T09:00:00+01:00", "timeZone": "Europe/Berlin" },
      "end": { "dateTime": "2026-12-10T09:15:00+01:00", "timeZone": "Europe/Berlin" },
      "hangoutLink": "https://meet.google.com/abc-defg-hij",
      "attendees": [
        { "email": "robin.example@gmail.com", "organizer": true, "self": true, "responseStatus": "accepted" },
        { "email": "kim.example@gmail.com", "displayName": "Kim Example", "responseStatus": "accepted", "comment": "Made-up note" },
        { "email": "lee.example@gmail.com", "responseStatus": "tentative" }
      ]
    }"#;
    const MASTER: &str = r#"{
      "id": "standup4d5e6f", "etag": "\"3301000000000003\"", "status": "confirmed", "summary": "Stand-up",
      "start": { "dateTime": "2026-12-01T09:00:00+01:00", "timeZone": "Europe/Berlin" },
      "end": { "dateTime": "2026-12-01T09:15:00+01:00", "timeZone": "Europe/Berlin" },
      "recurrence": ["RRULE:FREQ=DAILY", "EXDATE;TZID=Europe/Berlin:20261205T090000"],
      "hangoutLink": "https://meet.google.com/abc-defg-hij",
      "attendees": [
        { "email": "robin.example@gmail.com", "organizer": true, "self": true, "responseStatus": "accepted" },
        { "email": "kim.example@gmail.com", "displayName": "Kim Example", "responseStatus": "declined" }
      ]
    }"#;

    fn api(base: &str) -> String {
        format!("{base}/calendar/v3")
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
                Guest { address: "kim.example@gmail.com".into(), name: "Kim Example".into() },
                Guest { address: "lee.example@gmail.com".into(), name: String::new() },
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

    fn standup() -> Target {
        Target {
            calendar_remote: "primary".into(),
            remote_id: "standup4d5e6f_20261210T080000Z".into(),
            series_id: Some("standup4d5e6f".into()),
            etag: Some("\"3301000000000007\"".into()),
        }
    }

    fn single() -> Target {
        Target { remote_id: "planning1a2b3c".into(), series_id: None, etag: None, ..standup() }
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
        let (base, server) = serve(vec![ok(r#"{ "id": "made-up-new-id", "status": "confirmed" }"#)]).await;
        let id = create(&http().unwrap(), &api(&base), TOKEN, "primary", d).await;
        (id, server.await.unwrap())
    }

    async fn updated(replies: Vec<Reply>, target: &Target, d: &EventDraft, scope: WriteScope) -> (Result<()>, Vec<String>) {
        let (base, server) = serve(replies).await;
        let result = update(&http().unwrap(), &api(&base), TOKEN, target, d, scope).await;
        (result, server.await.unwrap())
    }

    #[tokio::test]
    async fn creating_sends_updates_to_guests_and_the_zone() {
        let d = EventDraft {
            repeat: Some(Repeat::Weekly),
            guests_can_invite: Some(true),
            video_url: "https://video.example.com/room-7".into(),
            reminder_minutes: Some(Reminder::Minutes(15)),
            description: Some("Agenda".into()),
            visibility: Some(Visibility::Private),
            busy: false,
            ..draft()
        };
        let (id, requests) = created(&d).await;
        assert_eq!(id.unwrap(), "made-up-new-id");
        assert_eq!(requests.len(), 1);
        assert_eq!(request_line(&requests[0]), "POST /calendar/v3/calendars/primary/events?sendUpdates=all HTTP/1.1");
        assert_eq!(header(&requests[0], "authorization"), Some(format!("Bearer {TOKEN}").as_str()));
        let sent = body(&requests[0]);
        assert_eq!(sent["summary"], "Planning with Kim");
        assert_eq!(sent["start"]["dateTime"], "2026-12-10T15:00:00Z");
        assert_eq!(sent["start"]["timeZone"], "Europe/Berlin");
        assert_eq!(sent["end"]["dateTime"], "2026-12-10T16:00:00Z");
        assert_eq!(sent["end"]["timeZone"], "Europe/Berlin");
        assert_eq!(sent["start"].get("date"), None);
        // A timed start's own weekday is the provider's to work out in the event's zone.
        assert_eq!(sent["recurrence"], json!(["RRULE:FREQ=WEEKLY"]));
        assert_eq!(sent["attendees"], json!([
            { "email": "kim.example@gmail.com", "displayName": "Kim Example" },
            { "email": "lee.example@gmail.com" },
        ]));
        assert_eq!(sent["guestsCanInviteOthers"], true);
        assert_eq!(sent["visibility"], "private");
        assert_eq!(sent["transparency"], "transparent");
        assert_eq!(sent["reminders"], json!({ "useDefault": false, "overrides": [{ "method": "popup", "minutes": 15 }] }));
        assert_eq!(sent["location"], "https://video.example.com/room-7");
        assert_eq!(sent["description"], "Agenda");

        // The defaults: no repeat, no reminder, busy; a link with a location goes on the first line.
        let d = EventDraft {
            repeat: Some(Repeat::None),
            reminder_minutes: Some(Reminder::None),
            location: "Room 4".into(),
            video_url: "https://video.example.com/room-7".into(),
            description: None,
            guests: Vec::new(),
            ..draft()
        };
        let (_, requests) = created(&d).await;
        let sent = body(&requests[0]);
        assert_eq!(sent.get("recurrence"), None);
        assert_eq!(sent["reminders"], json!({ "useDefault": false, "overrides": [] }));
        assert_eq!((sent["visibility"].as_str(), sent["transparency"].as_str()), (Some("default"), Some("opaque")));
        assert_eq!((sent["location"].as_str(), sent["description"].as_str()), (Some("Room 4"), Some("https://video.example.com/room-7")));
        assert_eq!((sent["guestsCanInviteOthers"].as_bool(), sent["attendees"].clone()), (Some(false), json!([])));
        let (base, server) = serve(vec![ok("{}")]).await;
        let calendar = "en.usa#holiday@group.v.calendar.google.com";
        create(&http().unwrap(), &api(&base), TOKEN, calendar, &draft()).await.err().unwrap();
        let requests = server.await.unwrap();
        assert!(request_line(&requests[0]).starts_with("POST /calendar/v3/calendars/en.usa%23holiday@group.v.calendar.google.com/events?"));
    }

    #[tokio::test]
    async fn an_all_day_end_is_exclusive_on_the_wire() {
        // The draft's end is already the day after the last one, as the API wants it.
        let d = EventDraft { repeat: Some(Repeat::Yearly), ..all_day("2026-12-12", "2026-12-16") };
        let (_, requests) = created(&d).await;
        let sent = body(&requests[0]);
        assert_eq!(sent["start"]["date"], "2026-12-12");
        assert_eq!(sent["end"]["date"], "2026-12-16");
        assert_eq!((sent["start"].get("dateTime"), sent["end"].get("dateTime")), (None, None));
        // The rule names no day: it repeats from the start, so moving the start moves the series.
        assert_eq!(sent["recurrence"], json!(["RRULE:FREQ=YEARLY"]));
        let d = EventDraft { repeat: Some(Repeat::Weekly), ..all_day("2026-12-17", "2026-12-18") };
        let (_, requests) = created(&d).await;
        let sent = body(&requests[0]);
        assert_eq!((sent["start"]["date"].as_str(), sent["end"]["date"].as_str()), (Some("2026-12-17"), Some("2026-12-18")));
        assert_eq!(sent["recurrence"], json!(["RRULE:FREQ=WEEKLY"]));
    }

    #[tokio::test]
    async fn editing_this_event_patches_the_instance() {
        let d = EventDraft {
            title: "Stand-up, moved".into(),
            repeat: Some(Repeat::Daily),
            video_url: MEET.into(),
            guests: vec![
                Guest { address: "robin.example@gmail.com".into(), name: String::new() },
                Guest { address: "Kim.Example@gmail.com".into(), name: "Kim Example".into() },
                Guest { address: "sam.example@gmail.com".into(), name: "Sam Example".into() },
            ],
            ..draft()
        };
        let (result, requests) = updated(vec![ok(INSTANCE), ok(INSTANCE)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(request_line(&requests[0]), "GET /calendar/v3/calendars/primary/events/standup4d5e6f_20261210T080000Z HTTP/1.1");
        assert_eq!(request_line(&requests[1]), "PATCH /calendar/v3/calendars/primary/events/standup4d5e6f_20261210T080000Z?sendUpdates=all HTTP/1.1");
        assert_eq!(header(&requests[1], "if-match"), Some("\"3301000000000007\""));
        let sent = body(&requests[1]);
        assert_eq!(sent["summary"], "Stand-up, moved");
        assert_eq!(sent["start"], json!({ "dateTime": "2026-12-10T15:00:00Z", "date": null, "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["end"], json!({ "dateTime": "2026-12-10T16:00:00Z", "date": null, "timeZone": "Europe/Berlin" }));
        assert_eq!(sent.get("recurrence"), None, "one instance holds no rule");
        assert_eq!(sent["location"], "", "the event's own call link is not added again");
        // The guests who stay keep their answers; a new guest is added.
        assert_eq!(sent["attendees"], json!([
            { "email": "robin.example@gmail.com", "organizer": true, "self": true, "responseStatus": "accepted" },
            { "email": "kim.example@gmail.com", "displayName": "Kim Example", "responseStatus": "accepted", "comment": "Made-up note" },
            { "email": "sam.example@gmail.com", "displayName": "Sam Example" },
        ]));

        // A single event can be made to repeat; an all-day change clears the time.
        let d = EventDraft { repeat: Some(Repeat::Monthly), ..all_day("2026-12-16", "2026-12-17") };
        let planning = r#"{ "id": "planning1a2b3c", "etag": "\"3301000000000001\"", "start": { "dateTime": "2026-12-10T15:00:00Z" }, "end": { "dateTime": "2026-12-10T16:00:00Z" } }"#;
        let (result, requests) = updated(vec![ok(planning), ok(planning)], &single(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(request_line(&requests[1]), "PATCH /calendar/v3/calendars/primary/events/planning1a2b3c?sendUpdates=all HTTP/1.1");
        assert_eq!(header(&requests[1], "if-match"), Some("\"3301000000000001\""));
        let sent = body(&requests[1]);
        assert_eq!(sent["start"], json!({ "date": "2026-12-16", "dateTime": null, "timeZone": "Europe/Berlin" }));
        assert_eq!(sent["recurrence"], json!(["RRULE:FREQ=MONTHLY"]));
    }

    #[tokio::test]
    async fn an_edit_keeps_the_rule_and_a_formatted_description() {
        // The dialog's contract: repeat None keeps the series' rule; description None keeps an HTML
        // description, so neither field is sent at all.
        let d = EventDraft { repeat: None, description: None, location: "Room 4".into(), ..draft() };
        for scope in [WriteScope::This, WriteScope::Series] {
            let replies = match scope {
                WriteScope::This => vec![ok(INSTANCE), ok(INSTANCE)],
                WriteScope::Series => vec![ok(INSTANCE), ok(MASTER), ok(MASTER)],
            };
            let (result, requests) = updated(replies, &standup(), &d, scope).await;
            result.unwrap();
            let sent = body(requests.last().unwrap());
            assert_eq!(sent.get("recurrence"), None, "{scope:?}");
            assert_eq!(sent.get("description"), None, "{scope:?}");
            assert_eq!(sent["location"], "Room 4", "{scope:?}");
        }
        // A single event with repeat None stays single; Repeat::None on it sends nothing either.
        let planning = r#"{ "id": "planning1a2b3c", "etag": "\"e\"", "start": { "dateTime": "2026-12-10T15:00:00Z" }, "end": { "dateTime": "2026-12-10T16:00:00Z" } }"#;
        let d = EventDraft { repeat: Some(Repeat::None), description: Some("Plain text".into()), ..draft() };
        let (result, requests) = updated(vec![ok(planning), ok(planning)], &single(), &d, WriteScope::This).await;
        result.unwrap();
        let sent = body(&requests[1]);
        assert_eq!(sent.get("recurrence"), None);
        assert_eq!(sent["description"], "Plain text");
    }

    #[tokio::test]
    async fn editing_the_series_moves_the_master_by_the_same_shift() {
        // The instance moves from 08:00–08:15 UTC to 09:30–10:00 UTC: the master moves as much.
        let d = EventDraft { start_utc: Some(1_796_895_000), end_utc: Some(1_796_896_800), repeat: Some(Repeat::Weekly), ..draft() };
        let (result, requests) = updated(vec![ok(INSTANCE), ok(MASTER), ok(MASTER)], &standup(), &d, WriteScope::Series).await;
        result.unwrap();
        assert_eq!(requests.len(), 3);
        assert_eq!(request_line(&requests[0]), "GET /calendar/v3/calendars/primary/events/standup4d5e6f_20261210T080000Z HTTP/1.1");
        assert_eq!(request_line(&requests[1]), "GET /calendar/v3/calendars/primary/events/standup4d5e6f HTTP/1.1");
        assert_eq!(request_line(&requests[2]), "PATCH /calendar/v3/calendars/primary/events/standup4d5e6f?sendUpdates=all HTTP/1.1");
        assert_eq!(header(&requests[2], "if-match"), Some("\"3301000000000003\""));
        let sent = body(&requests[2]);
        assert_eq!(sent["start"]["dateTime"], "2026-12-01T09:30:00Z");
        assert_eq!(sent["end"]["dateTime"], "2026-12-01T10:00:00Z");
        // The new rule replaces the old one; the master's excluded days stay.
        assert_eq!(sent["recurrence"], json!(["RRULE:FREQ=WEEKLY", "EXDATE;TZID=Europe/Berlin:20261205T090000"]));
        // Guests are matched against the master's list, with their answers there.
        assert_eq!(sent["attendees"][0], json!({ "email": "kim.example@gmail.com", "displayName": "Kim Example", "responseStatus": "declined" }));

        // All-day: moved by whole days. Repeat::None makes the series a single event.
        let instance = r#"{ "id": "trip_20261212", "etag": "\"i\"", "recurringEventId": "trip", "start": { "date": "2026-12-12" }, "end": { "date": "2026-12-13" } }"#;
        let master = r#"{ "id": "trip", "etag": "\"m\"", "start": { "date": "2026-12-05" }, "end": { "date": "2026-12-06" }, "recurrence": ["RRULE:FREQ=WEEKLY;BYDAY=SA"] }"#;
        let target = Target { remote_id: "trip_20261212".into(), series_id: Some("trip".into()), etag: Some("\"i\"".into()), ..standup() };
        let d = EventDraft { repeat: Some(Repeat::None), ..all_day("2026-12-14", "2026-12-16") };
        let (result, requests) = updated(vec![ok(instance), ok(master), ok(master)], &target, &d, WriteScope::Series).await;
        result.unwrap();
        let sent = body(&requests[2]);
        assert_eq!((sent["start"]["date"].as_str(), sent["end"]["date"].as_str()), (Some("2026-12-07"), Some("2026-12-09")));
        assert_eq!(sent["recurrence"], json!([]));

        // A series cannot switch between all-day and timed: nothing is written.
        let (result, requests) = updated(vec![ok(instance), ok(master)], &target, &draft(), WriteScope::Series).await;
        assert!(result.unwrap_err().0.contains("all-day"));
        assert!(requests.iter().all(|r| !r.starts_with("PATCH")));
        // An event that does not repeat has no series to change.
        let (base, _server) = serve(vec![]).await;
        let error = update(&http().unwrap(), &api(&base), TOKEN, &single(), &draft(), WriteScope::Series).await.unwrap_err();
        assert_eq!(error.0, "This event does not repeat.");
    }

    #[tokio::test]
    async fn deleting_the_series_deletes_the_master() {
        let (base, server) = serve(vec![status("204 No Content", ""), status("204 No Content", ""), status("410 Gone", "{}")]).await;
        let client = http().unwrap();
        delete(&client, &api(&base), TOKEN, &standup(), WriteScope::Series).await.unwrap();
        delete(&client, &api(&base), TOKEN, &standup(), WriteScope::This).await.unwrap();
        delete(&client, &api(&base), TOKEN, &single(), WriteScope::This).await.unwrap();
        let requests = server.await.unwrap();
        assert_eq!(request_line(&requests[0]), "DELETE /calendar/v3/calendars/primary/events/standup4d5e6f?sendUpdates=all HTTP/1.1");
        assert_eq!(request_line(&requests[1]), "DELETE /calendar/v3/calendars/primary/events/standup4d5e6f_20261210T080000Z?sendUpdates=all HTTP/1.1");
        assert_eq!(request_line(&requests[2]), "DELETE /calendar/v3/calendars/primary/events/planning1a2b3c?sendUpdates=all HTTP/1.1", "already gone is done");
        let (base, server) = serve(vec![status("500 Internal Server Error", "{}")]).await;
        let error = delete(&client, &api(&base), TOKEN, &single(), WriteScope::This).await.unwrap_err();
        assert!(error.0.contains("500") && !error.0.contains(TOKEN), "{}", error.0);
        server.await.unwrap();
        let (base, _server) = serve(vec![]).await;
        let error = delete(&client, &api(&base), TOKEN, &single(), WriteScope::Series).await.unwrap_err();
        assert_eq!(error.0, "This event does not repeat.");
    }

    #[tokio::test]
    async fn an_rsvp_changes_only_my_response_and_keeps_the_other_guests() {
        let (base, server) = serve(vec![ok(INSTANCE), ok(INSTANCE)]).await;
        respond(&http().unwrap(), &api(&base), TOKEN, &standup(), EventResponse::Declined).await.unwrap();
        let requests = server.await.unwrap();
        assert_eq!(request_line(&requests[0]), "GET /calendar/v3/calendars/primary/events/standup4d5e6f_20261210T080000Z HTTP/1.1");
        assert_eq!(request_line(&requests[1]), "PATCH /calendar/v3/calendars/primary/events/standup4d5e6f_20261210T080000Z?sendUpdates=all HTTP/1.1");
        assert_eq!(header(&requests[1], "if-match"), Some("\"3301000000000007\""));
        let sent = body(&requests[1]);
        assert_eq!(keys(&sent), ["attendees"]);
        let mut expected: Value = serde_json::from_str::<Value>(INSTANCE).unwrap()["attendees"].clone();
        expected[0]["responseStatus"] = "declined".into();
        assert_eq!(sent["attendees"], expected);
        for (response, wire) in [(EventResponse::Accepted, "accepted"), (EventResponse::Tentative, "tentative"), (EventResponse::NeedsAction, "needsAction")] {
            let (base, server) = serve(vec![ok(INSTANCE), ok(INSTANCE)]).await;
            respond(&http().unwrap(), &api(&base), TOKEN, &standup(), response).await.unwrap();
            assert_eq!(body(&server.await.unwrap()[1])["attendees"][0]["responseStatus"], wire);
        }
        // Not a guest: nothing is written.
        let (base, server) = serve(vec![ok(MASTER.replace("\"self\": true, ", "").as_str())]).await;
        let error = respond(&http().unwrap(), &api(&base), TOKEN, &standup(), EventResponse::Accepted).await.unwrap_err();
        assert_eq!(error.0, "You are not a guest of this event.");
        assert_eq!(server.await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_changed_event_is_not_overwritten() {
        // The cache holds an older version than Google: nothing is written.
        let stale = Target { etag: Some("\"3301000000000005\"".into()), ..standup() };
        for scope in [WriteScope::This, WriteScope::Series] {
            let (result, requests) = updated(vec![ok(INSTANCE)], &stale, &draft(), scope).await;
            assert_eq!(result.unwrap_err().0, CHANGED);
            assert_eq!(requests.len(), 1);
        }
        // Google refuses the write because the event changed in between.
        let refused = || status("412 Precondition Failed", r#"{ "error": { "code": 412, "message": "Precondition Failed" } }"#);
        let (result, _) = updated(vec![ok(INSTANCE), refused()], &standup(), &draft(), WriteScope::This).await;
        assert_eq!(result.unwrap_err().0, CHANGED);
        let (result, _) = updated(vec![ok(INSTANCE), ok(MASTER), refused()], &standup(), &draft(), WriteScope::Series).await;
        assert_eq!(result.unwrap_err().0, CHANGED);
        let (base, _server) = serve(vec![ok(INSTANCE), refused()]).await;
        let error = respond(&http().unwrap(), &api(&base), TOKEN, &standup(), EventResponse::Accepted).await.unwrap_err();
        assert_eq!(error.0, CHANGED);
    }

    #[tokio::test]
    async fn a_typed_link_goes_on_the_kept_descriptions_first_line() {
        // A formatted description the dialog cannot show, a filled location and a new link: the
        // link goes on the first line of the event's own description (the instance's or the
        // master's), never dropped.
        let link = "https://video.example.com/room-9";
        let instance = INSTANCE.replace("\"location\": \"\"", "\"location\": \"\", \"description\": \"<p>Agenda</p>\"");
        let master = MASTER.replace("\"summary\": \"Stand-up\"", "\"summary\": \"Stand-up\", \"description\": \"Plain notes\"");
        let d = EventDraft { description: None, location: "Room 4".into(), video_url: link.into(), ..draft() };
        let (result, requests) = updated(vec![ok(&instance), ok(&instance)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        let sent = body(&requests[1]);
        assert_eq!(sent["location"], "Room 4");
        assert_eq!(sent["description"], format!("{link}<br><p>Agenda</p>"));
        let (result, requests) = updated(vec![ok(&instance), ok(&master), ok(&master)], &standup(), &d, WriteScope::Series).await;
        result.unwrap();
        assert_eq!(body(&requests[2])["description"], format!("{link}\nPlain notes"));
        // No description yet: the link is the description.
        let (result, requests) = updated(vec![ok(INSTANCE), ok(INSTANCE)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(body(&requests[1])["description"], link);
        // Already on the event's description: nothing is written there.
        let with_link = INSTANCE.replace("\"location\": \"\"", &format!("\"location\": \"\", \"description\": \"Join: {link}\""));
        let (result, requests) = updated(vec![ok(&with_link), ok(&with_link)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(body(&requests[1]).get("description"), None);
    }

    #[tokio::test]
    async fn a_typed_link_is_not_mistaken_for_a_longer_one_on_the_event() {
        // The description (kept, not shown in the dialog) holds a longer link that starts with
        // the typed one: the typed link is still written, on its first line.
        let typed = "https://video.example.com/room-9";
        let notes = "Old call: https://video.example.com/room-99";
        let instance = INSTANCE.replace("\"location\": \"\"", &format!("\"location\": \"\", \"description\": \"{notes}\""));
        let d = EventDraft { description: None, location: "Room 4".into(), video_url: typed.into(), ..draft() };
        let (result, requests) = updated(vec![ok(&instance), ok(&instance)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(body(&requests[1])["description"], format!("{typed}\n{notes}"));
        // In an HTML description, the typed link inside an attribute counts as present.
        let html = format!("<a href='{typed}'>Join</a>");
        let instance = INSTANCE.replace("\"location\": \"\"", &format!("\"location\": \"\", \"description\": \"{html}\""));
        let (result, requests) = updated(vec![ok(&instance), ok(&instance)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(body(&requests[1]).get("description"), None);
    }

    #[tokio::test]
    async fn a_typed_link_with_an_ampersand_is_escaped_in_html_and_not_added_again() {
        let link = "https://video.example.com/j/123?pwd=made-up&from=app";
        let escaped = "https://video.example.com/j/123?pwd=made-up&amp;from=app";
        let d = EventDraft { description: None, location: "Room 4".into(), video_url: link.into(), ..draft() };
        let on = |description: &str| INSTANCE.replace("\"location\": \"\"", &format!("\"location\": \"\", \"description\": \"{description}\""));
        // An HTML description: the link goes first, escaped, ended by a line break tag.
        let instance = on("<p>Agenda</p>");
        let (result, requests) = updated(vec![ok(&instance), ok(&instance)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(body(&requests[1])["description"], format!("{escaped}<br><p>Agenda</p>"));
        // A plain description keeps the link as typed, on its own line.
        let instance = on("Plain notes");
        let (result, requests) = updated(vec![ok(&instance), ok(&instance)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        assert_eq!(body(&requests[1])["description"], format!("{link}\nPlain notes"));
        // Saved once, the event holds the escaped link: saving again adds nothing.
        for saved in [format!("{escaped}<br><p>Agenda</p>"), format!("<p>Join: <a href=\\\"{escaped}\\\">{escaped}</a></p>"), format!("{link}\\nPlain notes")] {
            let instance = on(&saved);
            let (result, requests) = updated(vec![ok(&instance), ok(&instance)], &standup(), &d, WriteScope::This).await;
            result.unwrap();
            assert_eq!(body(&requests[1]).get("description"), None, "{saved}");
        }
    }

    #[tokio::test]
    async fn a_title_only_edit_keeps_guest_rights_visibility_and_reminder() {
        // The dialog sends none for what the user did not change: Google keeps its own value.
        let d = EventDraft { guests_can_invite: None, visibility: None, reminder_minutes: None, ..draft() };
        for scope in [WriteScope::This, WriteScope::Series] {
            let replies = match scope {
                WriteScope::This => vec![ok(INSTANCE), ok(INSTANCE)],
                WriteScope::Series => vec![ok(INSTANCE), ok(MASTER), ok(MASTER)],
            };
            let (result, requests) = updated(replies, &standup(), &d, scope).await;
            result.unwrap();
            let sent = body(requests.last().unwrap());
            for key in ["guestsCanInviteOthers", "visibility", "reminders"] {
                assert_eq!(sent.get(key), None, "{key} {scope:?}");
            }
            assert_eq!(sent["summary"], "Planning with Kim");
        }
        // Changed, each is sent: no reminder is no override and no calendar default.
        let d = EventDraft { guests_can_invite: Some(false), visibility: Some(Visibility::Public), reminder_minutes: Some(Reminder::None), ..draft() };
        let (result, requests) = updated(vec![ok(INSTANCE), ok(INSTANCE)], &standup(), &d, WriteScope::This).await;
        result.unwrap();
        let sent = body(&requests[1]);
        assert_eq!((sent["guestsCanInviteOthers"].as_bool(), sent["visibility"].as_str()), (Some(false), Some("public")));
        assert_eq!(sent["reminders"], json!({ "useDefault": false, "overrides": [] }));
    }

    #[tokio::test]
    async fn a_new_event_without_choices_gets_the_defaults() {
        let d = EventDraft { guests_can_invite: None, visibility: None, reminder_minutes: None, ..draft() };
        let (_, requests) = created(&d).await;
        let sent = body(&requests[0]);
        assert_eq!(sent["guestsCanInviteOthers"], false);
        assert_eq!(sent["visibility"], "default");
        assert_eq!(sent["reminders"], json!({ "useDefault": true }), "the calendar's default reminder");
    }

    #[tokio::test]
    async fn a_series_moved_to_another_day_repeats_on_the_new_day() {
        // A weekly all-day series on Thursdays; this Thursday moves to Friday for all events.
        let instance = r#"{ "id": "yoga_20261210", "etag": "\"i\"", "recurringEventId": "yoga", "start": { "date": "2026-12-10" }, "end": { "date": "2026-12-11" } }"#;
        let master = r#"{ "id": "yoga", "etag": "\"m\"", "start": { "date": "2026-12-03" }, "end": { "date": "2026-12-04" }, "recurrence": ["RRULE:FREQ=WEEKLY"] }"#;
        let target = Target { remote_id: "yoga_20261210".into(), series_id: Some("yoga".into()), etag: Some("\"i\"".into()), ..standup() };
        let d = EventDraft { repeat: Some(Repeat::Weekly), ..all_day("2026-12-11", "2026-12-12") };
        let (result, requests) = updated(vec![ok(instance), ok(master), ok(master)], &target, &d, WriteScope::Series).await;
        result.unwrap();
        let sent = body(&requests[2]);
        assert_eq!(sent["start"]["date"], "2026-12-04", "a Friday");
        assert_eq!(sent["recurrence"], json!(["RRULE:FREQ=WEEKLY"]), "the rule names no day, so it follows the start");
    }

    #[tokio::test]
    async fn a_guest_listed_twice_is_invited_once() {
        let d = EventDraft {
            guests: vec![
                Guest { address: "kim.example@gmail.com".into(), name: "Kim Example".into() },
                Guest { address: "KIM.Example@Gmail.com".into(), name: String::new() },
                Guest { address: "lee.example@gmail.com".into(), name: String::new() },
            ],
            ..draft()
        };
        let (_, requests) = created(&d).await;
        assert_eq!(body(&requests[0])["attendees"], json!([
            { "email": "kim.example@gmail.com", "displayName": "Kim Example" },
            { "email": "lee.example@gmail.com" },
        ]));
    }

    #[tokio::test]
    async fn write_errors_map_as_reads_do() {
        let scope = r#"{ "error": { "code": 403, "errors": [{ "reason": "insufficientPermissions" }] } }"#;
        let rate = r#"{ "error": { "code": 403, "message": "Rate Limit Exceeded for robin.example@gmail.com", "errors": [{ "reason": "rateLimitExceeded" }] } }"#;
        for (reply, reconnect) in [(status("401 Unauthorized", "{}"), true), (status("403 Forbidden", scope), true), (status("403 Forbidden", rate), false), (status("503 Service Unavailable", "{}"), false)] {
            let (base, _server) = serve(vec![reply]).await;
            let error = create(&http().unwrap(), &api(&base), TOKEN, "primary", &draft()).await.unwrap_err();
            assert_eq!(is_reconnect(&error), reconnect, "{}", error.0);
            assert!(error.0.starts_with("Google Calendar"), "{}", error.0);
            assert!(!error.0.contains("robin") && !error.0.contains(TOKEN), "{}", error.0);
        }
        let (base, _server) = serve(vec![status("401 Unauthorized", "{}")]).await;
        let error = respond(&http().unwrap(), &api(&base), TOKEN, &standup(), EventResponse::Accepted).await.unwrap_err();
        assert!(is_reconnect(&error), "{}", error.0);
    }
}
