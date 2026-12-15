//! Microsoft Graph calendars: the account's calendars and the instances in the window (read),
//! and the writes in `write.rs`.
//! Every function takes Graph's `/me` address; the app passes `ME`, the tests a stand-in.
//! The access token is the calendar's own (`sessions::calendar_secret`), never the mail one.

use std::collections::HashSet;

use reqwest::{StatusCode, Url};
use serde_json::Value;

use super::model::{Attendee, EventResponse};
use super::remote::{call_link, colour_index, read_capped, reconnect, send_failed, Fetched, Window, MAX_PAGES, MAX_PAGE_BYTES};
use crate::db::{CalendarRow, EventRow};
use crate::error::{Error, Result};

mod recurrence;
pub(crate) mod write;

pub(crate) const ME: &str = "https://graph.microsoft.com/v1.0/me";
const NAME: &str = "Outlook Calendar";
/// The most of an error reply read to find its code.
const MAX_ERROR_BYTES: usize = 64 * 1024;
/// Graph's times in the calendar view come in UTC; all-day events too, at midnight.
const PREFER_UTC: &str = "outlook.timezone=\"UTC\"";

fn invalid_address() -> Error {
    Error(format!("{NAME}'s address is not valid."))
}

/// The base address with these path segments added, each escaped.
fn endpoint(base: &str, segments: &[&str]) -> Result<Url> {
    // The url crate collapses "." and ".." segments, which would read another address.
    if segments.iter().any(|s| *s == "." || *s == "..") {
        return Err(invalid_address());
    }
    let mut url = Url::parse(base).map_err(|_| invalid_address())?;
    url.path_segments_mut().map_err(|_| invalid_address())?.pop_if_empty().extend(segments);
    Ok(url)
}

/// A next link, followed only on the server of `base` (in the app, https://graph.microsoft.com)
/// and under its path (`/v1.0/me`): the same scheme, host and port, and no user name. The token
/// is never sent anywhere else.
fn follow(base: &str, link: &str) -> Result<Url> {
    let base = Url::parse(base).map_err(|_| invalid_address())?;
    let under = |path: &str| path == base.path() || path.strip_prefix(base.path()).is_some_and(|rest| rest.starts_with('/'));
    let next = Url::parse(link).ok().filter(|next| {
        next.origin() == base.origin() && next.username().is_empty() && next.password().is_none() && under(next.path())
    });
    next.ok_or_else(|| Error(format!("{NAME} pointed the next page to another server. It was not read.")))
}

/// One page, as JSON. A withdrawn grant asks to reconnect; any other refusal names its status.
async fn page(client: &reqwest::Client, url: &Url, token: &str) -> Result<Value> {
    let request = client.get(url.clone()).bearer_auth(token).header("Prefer", PREFER_UTC);
    let response = request.send().await.map_err(|e| send_failed(NAME, e))?;
    if !response.status().is_success() {
        return Err(failure(response).await);
    }
    let body = read_capped(response, MAX_PAGE_BYTES).await?;
    serde_json::from_slice(&body).map_err(|_| unreadable())
}

fn unreadable() -> Error {
    Error(format!("{NAME} sent a reply this app cannot read."))
}

/// The error for a reply that is not a success: "reconnect" for a lost or withdrawn grant,
/// otherwise the status.
async fn failure(response: reqwest::Response) -> Error {
    let status = response.status();
    match status {
        StatusCode::UNAUTHORIZED => reconnect(NAME),
        StatusCode::FORBIDDEN => {
            let body = read_capped(response, MAX_ERROR_BYTES).await.unwrap_or_default();
            let detail: Value = serde_json::from_slice(&body).unwrap_or_default();
            if detail["error"]["code"] == "ErrorAccessDenied" { reconnect(NAME) } else { refused(status) }
        }
        _ => refused(status),
    }
}

/// The provider's answer is never shown: it can hold the account's address.
fn refused(status: StatusCode) -> Error {
    Error(format!("{NAME} refused the request ({status})."))
}

/// Every item of a listing, through its next links; at most `MAX_PAGES` pages.
async fn every_item(client: &reqwest::Client, base: &str, first: Url, token: &str, what: &str) -> Result<Vec<Value>> {
    let (mut url, mut items) = (first, Vec::new());
    for _ in 0..MAX_PAGES {
        let mut json = page(client, &url, token).await?;
        if let Value::Array(list) = json["value"].take() {
            items.extend(list);
        }
        let Some(next) = json["@odata.nextLink"].as_str() else {
            return Ok(items);
        };
        url = follow(base, next)?;
    }
    Err(Error(format!("{NAME} has too many {what} to list.")))
}

/// The account's calendars: those of `/calendars` and of every calendar group, each once.
/// A calendar the user cannot edit (a shared or holiday calendar) is read-only.
pub(crate) async fn calendars(client: &reqwest::Client, base: &str, token: &str) -> Result<Vec<CalendarRow>> {
    let mut items = every_item(client, base, endpoint(base, &["calendars"])?, token, "calendars").await?;
    let mut groups = endpoint(base, &["calendarGroups"])?;
    groups.query_pairs_mut().append_pair("$expand", "calendars");
    for mut group in every_item(client, base, groups, token, "calendar groups").await? {
        if let Value::Array(list) = group["calendars"].take() {
            items.extend(list);
        }
        // A group with more calendars than one page holds links to the rest.
        if let Some(next) = group["calendars@odata.nextLink"].as_str() {
            items.extend(every_item(client, base, follow(base, next)?, token, "calendars").await?);
        }
    }
    let mut seen = HashSet::new();
    Ok(items.iter().filter_map(calendar_row).filter(|row| seen.insert(row.remote_id.clone())).collect())
}

fn calendar_row(item: &Value) -> Option<CalendarRow> {
    let id = item["id"].as_str()?;
    let writable = item["canEdit"].as_bool() == Some(true);
    Some(CalendarRow {
        remote_id: id.to_string(),
        name: item["name"].as_str().unwrap_or(id).to_string(),
        color: colour_index(item["hexColor"].as_str(), id),
        read_only: !writable,
        can_invite: writable,
    })
}

/// Every instance of the calendar in the window, repeating events expanded by Graph. Graph has
/// no marker for the view, so the result is always `Rows`.
pub(crate) async fn instances(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    calendar_id: &str,
    window: &Window,
) -> Result<Fetched> {
    let mut first = endpoint(base, &["calendars", calendar_id, "calendarView"])?;
    first
        .query_pairs_mut()
        .append_pair("startDateTime", &window.from_rfc3339())
        .append_pair("endDateTime", &window.to_rfc3339())
        .append_pair("$top", "500");
    let items = every_item(client, base, first, token, "events in this calendar").await?;
    Ok(Fetched::Rows { rows: items.iter().filter_map(event_row).collect(), marker: None })
}

/// One instance as stored. Cancelled instances and ones without a readable time are dropped.
/// An HTML body is kept as Graph gives it, and only sanitised when shown.
fn event_row(item: &Value) -> Option<EventRow> {
    if item["isCancelled"].as_bool() == Some(true) {
        return None;
    }
    let id = item["id"].as_str()?;
    let all_day = item["isAllDay"].as_bool() == Some(true);
    let (start_utc, start_date) = when(&item["start"], all_day)?;
    let (end_utc, end_date) = when(&item["end"], all_day)?;
    let organizer = item["organizer"]["emailAddress"]["address"].as_str().unwrap_or_default();
    let attendees: Vec<Attendee> =
        item["attendees"].as_array().into_iter().flatten().filter_map(|a| attendee(a, organizer)).collect();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    Some(EventRow {
        remote_id: id.to_string(),
        instance_key: id.to_string(),
        series_id: item["seriesMasterId"].as_str().map(String::from),
        title: text(&item["subject"]),
        location: text(&item["location"]["displayName"]),
        description: text(&item["body"]["content"]),
        description_is_html: item["body"]["contentType"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("html")),
        start_utc,
        end_utc,
        start_date,
        end_date,
        zone: item["originalStartTimeZone"].as_str().filter(|z| is_iana(z)).map(String::from),
        status: "confirmed".to_string(),
        busy: item["showAs"].as_str() != Some("free"),
        private: matches!(item["sensitivity"].as_str(), Some("private" | "confidential")),
        organizer: organizer.to_string(),
        my_response: my_response(item, !attendees.is_empty()),
        video_url: video(item),
        reminder_minutes: item["reminderMinutesBeforeStart"].as_i64().filter(|_| item["isReminderOn"] == true),
        etag: text(&item["changeKey"]),
        attendees,
    })
}

/// A start or end. Graph writes `dateTime` without a zone and with seven decimals; asked for
/// UTC, it is UTC. An all-day event keeps only the date part.
fn when(time: &Value, all_day: bool) -> Option<(Option<i64>, Option<String>)> {
    let text = time["dateTime"].as_str()?;
    if all_day {
        let date = chrono::NaiveDate::parse_from_str(text.get(..10)?, "%Y-%m-%d").ok()?;
        return Some((None, Some(date.format("%Y-%m-%d").to_string())));
    }
    if let Ok(instant) = chrono::DateTime::parse_from_rfc3339(text) {
        return Some((Some(instant.timestamp()), None));
    }
    let naive = chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").ok()?;
    Some((Some(naive.and_utc().timestamp()), None))
}

/// An IANA name such as Europe/Berlin, as against a Windows name ("W. Europe Standard Time") or
/// a custom zone ("tzone://Microsoft/Custom").
fn is_iana(zone: &str) -> bool {
    zone.contains('/') && !zone.contains(':') && !zone.contains(char::is_whitespace)
}

fn attendee(item: &Value, organizer: &str) -> Option<Attendee> {
    let address = item["emailAddress"]["address"].as_str()?;
    let organizer = !organizer.is_empty() && address.eq_ignore_ascii_case(organizer);
    Some(Attendee {
        address: address.to_string(),
        name: item["emailAddress"]["name"].as_str().unwrap_or_default().to_string(),
        response: if organizer { EventResponse::Accepted } else { answer(item["status"]["response"].as_str()) },
        organizer,
    })
}

fn answer(response: Option<&str>) -> EventResponse {
    match response {
        Some("accepted") => EventResponse::Accepted,
        Some("tentativelyAccepted") => EventResponse::Tentative,
        Some("declined") => EventResponse::Declined,
        _ => EventResponse::NeedsAction,
    }
}

/// The user's answer when the event is an invitation: none for the organizer, and none for an
/// event without guests that the user never had to answer (a holiday, a shared calendar's).
fn my_response(item: &Value, has_guests: bool) -> Option<EventResponse> {
    let response = item["responseStatus"]["response"].as_str();
    if item["isOrganizer"] == true || response == Some("organizer") {
        return None;
    }
    if !has_guests && matches!(response, None | Some("none")) {
        return None;
    }
    Some(answer(response))
}

/// The Teams link, or else the meeting address; https only, as the interface opens it.
fn video(item: &Value) -> Option<String> {
    [&item["onlineMeeting"]["joinUrl"], &item["onlineMeetingUrl"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|uri| call_link(uri))
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::model::EventResponse;
    use crate::calendar::remote::stand_in::{ok, serve, status, Reply};
    use crate::calendar::remote::{http, is_reconnect, MAX_PAGES, MAX_PAGE_BYTES};

    const CALENDARS_1: &str = include_str!("../../tests/fixtures/calendar/graph/calendars_page_1.json");
    const CALENDARS_2: &str = include_str!("../../tests/fixtures/calendar/graph/calendars_page_2.json");
    const GROUPS: &str = include_str!("../../tests/fixtures/calendar/graph/calendar_groups.json");
    const VIEW_1: &str = include_str!("../../tests/fixtures/calendar/graph/view_page_1.json");
    const VIEW_2: &str = include_str!("../../tests/fixtures/calendar/graph/view_page_2.json");
    const TOKEN: &str = "made-up-access-token";
    const NOW: i64 = 1_797_263_232; // 2026-12-14 15:47:12 UTC
    const CALENDAR: &str = "AAMkAGcalendar-main=";

    fn me(base: &str) -> String {
        format!("{base}/v1.0/me")
    }

    /// A fixture with its next links pointing at the stand-in.
    fn at(fixture: &str, base: &str) -> Reply {
        ok(&fixture.replace("BASE", &me(base)))
    }

    async fn fetch(base: &str, id: &str) -> Result<Fetched> {
        instances(&http().unwrap(), &me(base), TOKEN, id, &Window::around(NOW)).await
    }

    /// The two pages of the calendar view, read through the stand-in, and its requests.
    async fn rows_and_requests() -> (Vec<EventRow>, Vec<String>) {
        let (base, server) = served(&[VIEW_1, VIEW_2]).await;
        let Fetched::Rows { rows, marker } = fetch(&base, CALENDAR).await.unwrap() else {
            panic!("Graph has no skip marker");
        };
        assert_eq!(marker, None);
        (rows, server.await.unwrap())
    }

    /// The stand-in's loop on a listener bound beforehand, so replies can name its address.
    async fn answer(listener: tokio::net::TcpListener, replies: Vec<Reply>) -> Vec<String> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut requests = Vec::new();
        for reply in replies {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 8192];
            let mut request = String::new();
            while !request.contains("\r\n\r\n") {
                let n = stream.read(&mut buffer).await.unwrap();
                assert_ne!(n, 0, "client closed before sending its request");
                request.push_str(&String::from_utf8_lossy(&buffer[..n]));
            }
            requests.push(request);
            let head = format!("HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n", reply.status, reply.body.len(), reply.headers);
            let _ = stream.write_all(format!("{head}{}", reply.body).as_bytes()).await;
        }
        requests
    }

    async fn served(fixtures: &[&str]) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let replies = fixtures.iter().map(|f| at(f, &base)).collect();
        (base.clone(), tokio::spawn(answer(listener, replies)))
    }

    fn row<'a>(rows: &'a [EventRow], id: &str) -> &'a EventRow {
        rows.iter().find(|r| r.remote_id == id).unwrap_or_else(|| panic!("no row {id}"))
    }

    fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
        request.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    fn request_line(request: &str) -> &str {
        request.lines().next().unwrap()
    }

    #[tokio::test]
    async fn calendars_of_every_group_are_listed_once() {
        let (base, server) = served(&[CALENDARS_1, CALENDARS_2, GROUPS]).await;
        let list = calendars(&http().unwrap(), &me(&base), TOKEN).await.unwrap();
        let names: Vec<_> = list.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Calendar", "Birthdays", "United States holidays", "Team rota"]);
        let main = &list[0];
        assert_eq!(main.remote_id, CALENDAR);
        assert!(!main.read_only && main.can_invite);
        assert_eq!(main.color, 0);
        assert_eq!(list[1].color, 1);
        let holidays = &list[2];
        assert!(holidays.read_only && !holidays.can_invite);
        assert_eq!(holidays.color, 2);
        let rota = &list[3];
        assert_eq!(rota.remote_id, "AAMkAGcalendar-rota=");
        assert!(rota.read_only);
        assert_eq!(rota.color, colour_index(None, "AAMkAGcalendar-rota="), "no hexColor: from the id");
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 3);
        assert_eq!(request_line(&requests[0]), "GET /v1.0/me/calendars HTTP/1.1");
        assert!(request_line(&requests[1]).starts_with("GET /v1.0/me/calendars?$skiptoken=made-up-calendars-2 "), "{}", requests[1]);
        assert!(request_line(&requests[2]).starts_with("GET /v1.0/me/calendarGroups?%24expand=calendars "), "{}", requests[2]);
        for request in &requests {
            assert_eq!(header(request, "authorization"), Some(format!("Bearer {TOKEN}").as_str()));
        }
    }

    #[tokio::test]
    async fn a_groups_calendars_are_read_through_their_next_links() {
        let only = r#"{ "value": [] }"#;
        let groups = r#"{ "value": [{ "id": "AAMkAGgroup-other=", "name": "Other calendars",
          "calendars": [{ "id": "AAMkAGcalendar-a=", "name": "Shared A", "canEdit": false }],
          "calendars@odata.nextLink": "BASE/calendarGroups/AAMkAGgroup-other=/calendars?$skiptoken=made-up-group-2" }] }"#;
        let more = r#"{ "value": [{ "id": "AAMkAGcalendar-b=", "name": "Shared B", "canEdit": false }] }"#;
        let (base, server) = served(&[only, groups, more]).await;
        let list = calendars(&http().unwrap(), &me(&base), TOKEN).await.unwrap();
        let names: Vec<_> = list.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Shared A", "Shared B"]);
        let requests = server.await.unwrap();
        assert!(request_line(&requests[2]).starts_with("GET /v1.0/me/calendarGroups/AAMkAGgroup-other=/calendars?$skiptoken=made-up-group-2 "), "{}", requests[2]);
        // A group's next link is followed only on Graph, as every other.
        let elsewhere = groups.replace("BASE", "https://elsewhere.example.com/v1.0/me");
        let (base, server) = served(&[only, &elsewhere]).await;
        let error = calendars(&http().unwrap(), &me(&base), TOKEN).await.unwrap_err();
        assert!(error.0.contains("another server"), "{}", error.0);
        assert_eq!(server.await.unwrap().len(), 2);
    }

    #[test]
    fn next_links_must_stay_on_graph() {
        let next = |link: &str| follow(ME, link);
        assert!(next("https://graph.microsoft.com/v1.0/me/calendars/x/calendarView?$skiptoken=1").is_ok());
        for link in [
            "http://graph.microsoft.com/v1.0/me/calendars?$skiptoken=1",
            "https://graph.microsoft.com.evil.example/v1.0/me/calendars",
            "https://evil.example/https://graph.microsoft.com/v1.0/me",
            "https://made-up@graph.microsoft.com/v1.0/me/calendars",
            "https://graph.microsoft.com:8443/v1.0/me/calendars",
            "https://graph.microsoft.us/v1.0/me/calendars",
            "/v1.0/me/calendars?$skiptoken=1",
            "not a link",
        ] {
            let error = next(link).err().unwrap_or_else(|| panic!("{link} was allowed"));
            assert!(!error.0.contains("evil") && !error.0.contains("made-up"), "{}", error.0);
        }
    }

    #[test]
    fn next_links_must_stay_under_the_base_path() {
        let next = |link: &str| follow(ME, link);
        assert!(next("https://graph.microsoft.com/v1.0/me/calendarView/delta?$skiptoken=1").is_ok());
        assert!(next("https://graph.microsoft.com/v1.0/me?$skiptoken=1").is_ok());
        for link in [
            "https://graph.microsoft.com/v1.0/users/made-up-other/calendars?$skiptoken=1",
            "https://graph.microsoft.com/beta/me/calendars?$skiptoken=1",
            "https://graph.microsoft.com/v1.0/meeting/calendars",
            "https://graph.microsoft.com/v1.0/me/../users/made-up-other/events",
            "https://graph.microsoft.com/v1.0/me/%2e%2e/users/made-up-other/events",
            "https://graph.microsoft.com/",
        ] {
            assert!(next(link).is_err(), "{link} was allowed");
        }
    }

    #[tokio::test]
    async fn calendar_view_pages_through_next_links_on_graph_only() {
        let (rows, requests) = rows_and_requests().await;
        assert_eq!(rows.len(), 4);
        assert_eq!(requests.len(), 2);
        let first = request_line(&requests[0]);
        assert!(first.starts_with("GET /v1.0/me/calendars/AAMkAGcalendar-main=/calendarView?"), "{first}");
        for part in ["startDateTime=2026-10-15T00%3A00%3A00Z", "endDateTime=2028-01-18T00%3A00%3A00Z", "%24top=500"] {
            assert!(first.contains(part), "{part} in {first}");
        }
        assert!(!first.contains("skiptoken"), "{first}");
        assert!(request_line(&requests[1]).contains("%24skiptoken=made-up-view-2"), "{}", requests[1]);
        for request in &requests {
            assert_eq!(header(request, "authorization"), Some(format!("Bearer {TOKEN}").as_str()));
            assert_eq!(header(request, "prefer"), Some("outlook.timezone=\"UTC\""));
        }

        // A next link to another server: an error, and that server never sees the token.
        let elsewhere = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let other = format!("http://127.0.0.1:{}", elsewhere.local_addr().unwrap().port());
        let page = VIEW_1.replace("BASE", &me(&other));
        let (base, server) = serve(vec![ok(&page)]).await;
        let error = fetch(&base, CALENDAR).await.err().unwrap();
        assert!(!error.0.contains("127.0.0.1") && !error.0.contains(TOKEN), "{}", error.0);
        assert_eq!(server.await.unwrap().len(), 1);
        let knock = tokio::time::timeout(std::time::Duration::from_millis(200), elsewhere.accept()).await;
        assert!(knock.is_err(), "the other server was contacted");
        // The same for the calendar list.
        let page = CALENDARS_1.replace("BASE", &me(&other));
        let (base, _server) = serve(vec![ok(&page)]).await;
        assert!(calendars(&http().unwrap(), &me(&base), TOKEN).await.is_err());
        let knock = tokio::time::timeout(std::time::Duration::from_millis(200), elsewhere.accept()).await;
        assert!(knock.is_err(), "the other server was contacted");
    }

    #[tokio::test]
    async fn times_come_in_utc_and_all_day_events_as_dates() {
        let (rows, _) = rows_and_requests().await;
        let planning = row(&rows, "AAMkAGevent-planning=");
        assert_eq!((planning.start_utc, planning.end_utc), (Some(1_796_911_200), Some(1_796_911_200 + 3600)));
        assert_eq!((planning.start_date.as_deref(), planning.end_date.as_deref()), (None, None));
        let standup = row(&rows, "AAMkAGevent-standup-occurrence-20261211=");
        assert_eq!((standup.start_utc, standup.end_utc), (Some(1_796_976_000), Some(1_796_976_000 + 900)));
        let trip = row(&rows, "AAMkAGevent-lisbon=");
        assert_eq!((trip.start_date.as_deref(), trip.end_date.as_deref()), (Some("2026-12-12"), Some("2026-12-16")));
        assert_eq!((trip.start_utc, trip.end_utc), (None, None));
        // Times with an offset or a Z are read for what they say; unreadable ones drop the event.
        let instant = |text: &str| when(&serde_json::json!({ "dateTime": text, "timeZone": "UTC" }), false);
        assert_eq!(instant("2026-12-10T14:00:00.0000000"), Some((Some(1_796_911_200), None)));
        assert_eq!(instant("2026-12-10T14:00:00"), Some((Some(1_796_911_200), None)));
        assert_eq!(instant("2026-12-10T15:00:00+01:00"), Some((Some(1_796_911_200), None)));
        assert_eq!(instant("tomorrow"), None);
        let day = when(&serde_json::json!({ "dateTime": "2026-12-12T00:00:00.0000000" }), true);
        assert_eq!(day, Some((None, Some("2026-12-12".to_string()))));
        assert_eq!(when(&serde_json::json!({ "dateTime": "12/12/2026" }), true), None);
    }

    #[tokio::test]
    async fn windows_zone_names_are_not_stored_as_iana() {
        let (rows, _) = rows_and_requests().await;
        assert_eq!(row(&rows, "AAMkAGevent-planning=").zone.as_deref(), Some("Europe/Berlin"));
        assert_eq!(row(&rows, "AAMkAGevent-lisbon=").zone, None, "W. Europe Standard Time");
        assert_eq!(row(&rows, "AAMkAGevent-standup-occurrence-20261211=").zone, None, "Pacific Standard Time");
        assert_eq!(row(&rows, "AAMkAGevent-hostile=").zone, None, "tzone://Microsoft/Custom");
        for windows in ["UTC", "Customized", "Romance Standard Time", ""] {
            assert!(!is_iana(windows), "{windows}");
        }
        for iana in ["Europe/Berlin", "America/Argentina/Buenos_Aires", "Etc/GMT+5"] {
            assert!(is_iana(iana), "{iana}");
        }
    }

    #[tokio::test]
    async fn my_response_and_attendees_map() {
        let (rows, _) = rows_and_requests().await;
        let planning = row(&rows, "AAMkAGevent-planning=");
        assert_eq!(planning.my_response, Some(EventResponse::Tentative));
        assert_eq!(planning.organizer, "kim.example@outlook.com");
        let guests: Vec<_> = planning.attendees.iter().map(|a| (a.address.as_str(), a.name.as_str(), a.response, a.organizer)).collect();
        assert_eq!(guests, [
            ("robin.example@outlook.com", "Robin Example", EventResponse::Tentative, false),
            ("pat.example@outlook.com", "Pat Example", EventResponse::Accepted, false),
            ("sam.example@outlook.com", "Sam Example", EventResponse::Declined, false),
            ("lee.example@outlook.com", "", EventResponse::NeedsAction, false),
            ("alex.example@outlook.com", "", EventResponse::NeedsAction, false),
            ("Kim.Example@outlook.com", "Kim Example", EventResponse::Accepted, true),
        ]);
        assert_eq!((planning.title.as_str(), planning.location.as_str()), ("Planning with Kim", "Room 4"));
        assert!(planning.busy && !planning.private);
        assert_eq!(planning.status, "confirmed");
        assert_eq!(planning.reminder_minutes, Some(15));
        assert_eq!(planning.etag, "made-up-key-planning");
        assert_eq!((planning.instance_key.as_str(), planning.series_id.as_deref()), ("AAMkAGevent-planning=", None));
        let trip = row(&rows, "AAMkAGevent-lisbon=");
        assert_eq!(trip.my_response, None, "my own event is no invitation");
        assert!(!trip.busy, "shown as free");
        assert_eq!(trip.reminder_minutes, None, "the reminder is off");
        let standup = row(&rows, "AAMkAGevent-standup-occurrence-20261211=");
        assert_eq!(standup.my_response, Some(EventResponse::Accepted));
        assert_eq!(standup.instance_key, "AAMkAGevent-standup-occurrence-20261211=");
        assert_eq!(standup.series_id.as_deref(), Some("AAMkAGevent-standup-master="));
        assert_eq!(standup.reminder_minutes, Some(5));
        let vendor = row(&rows, "AAMkAGevent-hostile=");
        assert_eq!(vendor.my_response, None, "no guests and no answer: no invitation");
        assert!(vendor.private && vendor.busy);
        assert_eq!(vendor.reminder_minutes, Some(0));
        // The cancelled occurrence has readable times; only the cancelled flag drops it.
        let page: serde_json::Value = serde_json::from_str(VIEW_2).unwrap();
        let cancelled = &page["value"][2];
        assert_eq!(cancelled["isCancelled"], true);
        assert!(when(&cancelled["start"], false).is_some() && when(&cancelled["end"], false).is_some());
        assert!(rows.iter().all(|r| r.remote_id != "AAMkAGevent-standup-occurrence-20261214="), "a cancelled instance is dropped");
    }

    #[tokio::test]
    async fn a_withdrawn_grant_asks_to_reconnect() {
        let denied = r#"{ "error": { "code": "ErrorAccessDenied", "message": "Access is denied. Check credentials and try again." } }"#;
        let expired = r#"{ "error": { "code": "InvalidAuthenticationToken", "message": "Access token has expired." } }"#;
        for reply in [status("401 Unauthorized", expired), status("403 Forbidden", denied)] {
            let (base, _server) = serve(vec![reply]).await;
            let error = fetch(&base, CALENDAR).await.err().unwrap();
            assert!(is_reconnect(&error), "{}", error.0);
            assert!(error.0.starts_with("Outlook Calendar"), "{}", error.0);
        }
        let (base, _server) = serve(vec![status("403 Forbidden", denied)]).await;
        let error = calendars(&http().unwrap(), &me(&base), TOKEN).await.err().unwrap();
        assert!(is_reconnect(&error), "{}", error.0);
        let other = r#"{ "error": { "code": "ErrorQuotaExceeded", "message": "robin.example@outlook.com is over quota" } }"#;
        let busy = r#"{ "error": { "code": "ApplicationThrottled", "message": "robin.example@outlook.com sent too many requests" } }"#;
        for (reply, code) in [(status("403 Forbidden", other), "403"), (status("429 Too Many Requests", busy), "429"), (status("503 Service Unavailable", busy), "503"), (status("500 Internal Server Error", busy), "500")] {
            let (base, _server) = serve(vec![reply]).await;
            let error = fetch(&base, CALENDAR).await.err().unwrap();
            assert!(!is_reconnect(&error), "{}", error.0);
            assert!(error.0.contains(code), "{}", error.0);
            assert!(!error.0.contains("robin") && !error.0.contains("quota") && !error.0.contains(TOKEN), "{}", error.0);
        }
    }

    #[tokio::test]
    async fn the_meeting_link_is_kept_only_over_https() {
        let (rows, _) = rows_and_requests().await;
        assert_eq!(row(&rows, "AAMkAGevent-planning=").video_url.as_deref(), Some("https://teams.example.com/l/meetup-join/made-up"));
        assert_eq!(row(&rows, "AAMkAGevent-standup-occurrence-20261211=").video_url.as_deref(), Some("https://video.example.com/standup"), "the https one of the two");
        assert_eq!(row(&rows, "AAMkAGevent-hostile=").video_url, None, "javascript: and http: are not offered");
        assert_eq!(row(&rows, "AAMkAGevent-lisbon=").video_url, None);
    }

    #[tokio::test]
    async fn a_hostile_body_is_stored_as_html_untouched() {
        let (rows, _) = rows_and_requests().await;
        let vendor = row(&rows, "AAMkAGevent-hostile=");
        let page: serde_json::Value = serde_json::from_str(VIEW_2).unwrap();
        assert_eq!(vendor.description, page["value"][1]["body"]["content"].as_str().unwrap());
        assert!(vendor.description.contains("<script>") && vendor.description.contains("onerror="));
        assert!(vendor.description_is_html);
        assert!(row(&rows, "AAMkAGevent-planning=").description_is_html);
        let standup = row(&rows, "AAMkAGevent-standup-occurrence-20261211=");
        assert_eq!(standup.description, "Line one\nLine two <not a tag>");
        assert!(!standup.description_is_html, "a text body stays text");
    }

    #[tokio::test]
    async fn too_many_pages_keep_the_cache() {
        let endless = r#"{ "value": [], "@odata.nextLink": "BASE/calendars/x/calendarView?%24skiptoken=made-up-more" }"#;
        let fixtures: Vec<&str> = (0..MAX_PAGES).map(|_| endless).collect();
        let (base, server) = served(&fixtures).await;
        let error = fetch(&base, CALENDAR).await.err().unwrap();
        assert!(error.0.contains("too many"), "{}", error.0);
        assert_eq!(server.await.unwrap().len(), MAX_PAGES, "it stops at the limit");
        let huge = format!(r#"{{ "value": [], "padding": "{}" }}"#, "x".repeat(MAX_PAGE_BYTES));
        let (base, _server) = serve(vec![ok(&huge)]).await;
        let error = fetch(&base, CALENDAR).await.err().unwrap();
        assert!(error.0.contains("too large"), "{}", error.0);
    }

    #[tokio::test]
    async fn dot_calendar_ids_are_refused() {
        // Nothing listens: the request must not be made at all.
        for id in [".", ".."] {
            let error = fetch("http://127.0.0.1:9", id).await.err().unwrap();
            assert_eq!(error.0, "Outlook Calendar's address is not valid.", "{id}");
        }
    }

    #[test]
    fn a_video_link_is_offered_only_as_the_interface_would_open_it() {
        let item = |uri: &str| serde_json::json!({ "onlineMeeting": { "joinUrl": uri } });
        assert_eq!(video(&item("https://teams.microsoft.com/l/meetup-join/made-up")).as_deref(), Some("https://teams.microsoft.com/l/meetup-join/made-up"));
        // A name before an @ hides where the link leads; the interface would not offer it.
        for hidden in ["https://teams.microsoft.com@attacker.example/x", "https://user:pw@teams.example/x", "https://"] {
            assert_eq!(video(&item(hidden)), None, "{hidden}");
        }
        let both = serde_json::json!({ "onlineMeeting": { "joinUrl": "https://a@b.example/" }, "onlineMeetingUrl": "https://teams.microsoft.com/l/made-up" });
        assert_eq!(video(&both).as_deref(), Some("https://teams.microsoft.com/l/made-up"));
    }
}
