//! Google Calendar API v3: the account's calendars and the instances in the window (read), and
//! the writes in `write.rs`.
//! Every function takes the API's base address; the app passes `API`, the tests a stand-in.

use reqwest::{StatusCode, Url};
use serde_json::Value;

use super::model::{Attendee, EventResponse};
use super::remote::{call_link, colour_index, read_capped, reconnect, send_failed, Fetched, Window, MAX_PAGES, MAX_PAGE_BYTES};
use crate::db::{CalendarRow, EventRow};
use crate::error::{Error, Result};

pub(crate) mod write;

pub(crate) const API: &str = "https://www.googleapis.com/calendar/v3";
const NAME: &str = "Google Calendar";
/// The most of an error reply read to find its reason.
const MAX_ERROR_BYTES: usize = 64 * 1024;

/// The base address with these path segments added, each escaped (a calendar id may hold
/// `#`, `/` or `?`).
fn endpoint(base: &str, segments: &[&str]) -> Result<Url> {
    // The url crate collapses "." and ".." segments, which would read another address.
    if segments.iter().any(|s| *s == "." || *s == "..") {
        return Err(Error(format!("{NAME}'s address is not valid.")));
    }
    let mut url = Url::parse(base).map_err(|_| Error(format!("{NAME}'s address is not valid.")))?;
    url.path_segments_mut()
        .map_err(|_| Error(format!("{NAME}'s address is not valid.")))?
        .pop_if_empty()
        .extend(segments);
    Ok(url)
}

/// One page of a listing.
enum Page {
    /// 304: unchanged since the ETag sent.
    NotModified,
    /// 410: the page token has expired.
    Gone,
    /// The page, and its ETag header.
    Body(Value, Option<String>),
}

async fn page(client: &reqwest::Client, url: &Url, token: &str, if_none_match: Option<&str>) -> Result<Page> {
    let mut request = client.get(url.clone()).bearer_auth(token);
    if let Some(etag) = if_none_match {
        request = request.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    let response = request.send().await.map_err(|e| send_failed(NAME, e))?;
    let status = response.status();
    match status {
        StatusCode::NOT_MODIFIED => return Ok(Page::NotModified),
        StatusCode::GONE => return Ok(Page::Gone),
        _ if !status.is_success() => return Err(failure(response).await),
        _ => {}
    }
    let etag = response
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let body = read_capped(response, MAX_PAGE_BYTES).await?;
    let json = serde_json::from_slice(&body).map_err(|_| Error(format!("{NAME} sent a reply this app cannot read.")))?;
    Ok(Page::Body(json, etag))
}

/// The error for a reply that is not a success: "reconnect" for a lost grant or a missing
/// scope, otherwise the status.
async fn failure(response: reqwest::Response) -> Error {
    let status = response.status();
    match status {
        StatusCode::UNAUTHORIZED => reconnect(NAME),
        StatusCode::FORBIDDEN => {
            let body = read_capped(response, MAX_ERROR_BYTES).await.unwrap_or_default();
            if lacks_scope(&body) {
                reconnect(NAME)
            } else if has_reason(&body, &["accessNotConfigured", "SERVICE_DISABLED"]) {
                Error(format!("{NAME} refused the request: the Google Calendar API is off in the Google Cloud project this app signs in with. Turn it on there."))
            } else {
                refused(status)
            }
        }
        _ => refused(status),
    }
}

/// The provider's answer is never shown: it can hold the account's address.
fn refused(status: StatusCode) -> Error {
    Error(format!("{NAME} refused the request ({status})."))
}

/// A 403 for a grant without the calendar scope, as against one for a rate limit.
fn lacks_scope(body: &[u8]) -> bool {
    has_reason(body, &["insufficientPermissions", "ACCESS_TOKEN_SCOPE_INSUFFICIENT"])
}

/// Whether the error reply names one of `wanted` as a reason.
fn has_reason(body: &[u8], wanted: &[&str]) -> bool {
    let detail: Value = serde_json::from_slice(body).unwrap_or_default();
    let error = &detail["error"];
    let reasons = ["errors", "details"]
        .iter()
        .flat_map(|key| error[key].as_array().into_iter().flatten())
        .filter_map(|e| e["reason"].as_str());
    reasons.into_iter().any(|r| wanted.contains(&r))
}

/// The account's calendars, with each one's default popup reminder in minutes. Subscribed
/// calendars such as holidays are read-only; deleted entries are left out.
pub(crate) async fn calendars(client: &reqwest::Client, base: &str, token: &str) -> Result<Vec<(CalendarRow, Option<i64>)>> {
    let first = endpoint(base, &["users", "me", "calendarList"])?;
    let mut url = first.clone();
    url.query_pairs_mut().append_pair("maxResults", "250");
    let mut list = Vec::new();
    for _ in 0..MAX_PAGES {
        let Page::Body(json, _) = page(client, &url, token, None).await? else {
            return Err(Error(format!("{NAME} could not list the calendars. Try again later.")));
        };
        list.extend(json["items"].as_array().into_iter().flatten().filter_map(calendar_row));
        let Some(next) = json["nextPageToken"].as_str() else {
            return Ok(list);
        };
        url = first.clone();
        url.query_pairs_mut().append_pair("maxResults", "250").append_pair("pageToken", next);
    }
    Err(Error(format!("{NAME} has too many calendars to list.")))
}

fn calendar_row(item: &Value) -> Option<(CalendarRow, Option<i64>)> {
    if item["deleted"].as_bool() == Some(true) {
        return None;
    }
    let id = item["id"].as_str()?;
    let name = item["summaryOverride"].as_str().or(item["summary"].as_str()).unwrap_or(id);
    let writable = matches!(item["accessRole"].as_str(), Some("owner" | "writer"));
    let popup = item["defaultReminders"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["method"] == "popup")
        .and_then(|r| r["minutes"].as_i64());
    let row = CalendarRow {
        remote_id: id.to_string(),
        name: name.to_string(),
        color: colour_index(item["backgroundColor"].as_str(), id),
        read_only: !writable,
        can_invite: writable,
    };
    Some((row, popup))
}

/// Every instance of the calendar in the window, repeating events expanded by Google.
/// `marker` is the one the last listing returned: if Google answers that nothing changed, the
/// result is `Unchanged`. A marker holds the window's start too, so it is not sent once the
/// window has moved.
pub(crate) async fn instances(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    calendar_id: &str,
    window: &Window,
    default_reminder: Option<i64>,
    marker: Option<&str>,
) -> Result<Fetched> {
    let first = events_url(base, calendar_id, window)?;
    let scope = format!("{}|", window.from);
    let sent = marker.and_then(|m| m.strip_prefix(scope.as_str()));
    let mut restarted = false;
    'listing: loop {
        let (mut url, mut rows, mut etag) = (first.clone(), Vec::new(), None);
        for number in 0..MAX_PAGES {
            let json = match page(client, &url, token, sent.filter(|_| number == 0)).await? {
                Page::NotModified if number == 0 && sent.is_some() => return Ok(Fetched::Unchanged),
                Page::Gone if !restarted => {
                    restarted = true;
                    continue 'listing;
                }
                Page::Gone => return Err(Error(format!("{NAME} could not list the events (410 Gone). Try again later."))),
                Page::NotModified => return Err(Error(format!("{NAME} could not list the events. Try again later."))),
                Page::Body(json, tag) => {
                    if number == 0 {
                        etag = tag.or(json["etag"].as_str().map(String::from));
                    }
                    json
                }
            };
            rows.extend(json["items"].as_array().into_iter().flatten().filter_map(|i| event_row(i, default_reminder)));
            let Some(next) = json["nextPageToken"].as_str() else {
                return Ok(Fetched::Rows { rows, marker: etag.map(|e| format!("{scope}{e}")) });
            };
            url = first.clone();
            url.query_pairs_mut().append_pair("pageToken", next);
        }
        return Err(Error(format!("{NAME} has too many events to list in this calendar.")));
    }
}

fn events_url(base: &str, calendar_id: &str, window: &Window) -> Result<Url> {
    let mut url = endpoint(base, &["calendars", calendar_id, "events"])?;
    url.query_pairs_mut()
        .append_pair("singleEvents", "true")
        .append_pair("timeMin", &window.from_rfc3339())
        .append_pair("timeMax", &window.to_rfc3339())
        .append_pair("maxResults", "2500")
        .append_pair("showDeleted", "false");
    Ok(url)
}

/// One instance as stored. Cancelled instances and ones without a readable time are dropped.
/// The description is kept as Google gives it, HTML that is only sanitised when shown.
fn event_row(item: &Value, default_reminder: Option<i64>) -> Option<EventRow> {
    let status = item["status"].as_str().unwrap_or("confirmed");
    if status == "cancelled" {
        return None;
    }
    let id = item["id"].as_str()?;
    let (start_utc, start_date) = when(&item["start"])?;
    let (end_utc, end_date) = when(&item["end"])?;
    if start_utc.is_some() != end_utc.is_some() {
        return None;
    }
    let attendees: Vec<Attendee> = item["attendees"].as_array().into_iter().flatten().filter_map(attendee).collect();
    let text = |key: &str| item[key].as_str().unwrap_or_default().to_string();
    Some(EventRow {
        remote_id: id.to_string(),
        instance_key: id.to_string(),
        series_id: item["recurringEventId"].as_str().map(String::from),
        title: text("summary"),
        location: text("location"),
        description: text("description"),
        description_is_html: true,
        start_utc,
        end_utc,
        start_date,
        end_date,
        zone: item["start"]["timeZone"].as_str().map(String::from),
        status: if status == "tentative" { "tentative" } else { "confirmed" }.to_string(),
        busy: item["transparency"].as_str() != Some("transparent"),
        private: matches!(item["visibility"].as_str(), Some("private" | "confidential")),
        organizer: item["organizer"]["email"].as_str().unwrap_or_default().to_string(),
        my_response: item["attendees"].as_array().into_iter().flatten().find(|a| a["self"] == true).map(|a| response(&a["responseStatus"])),
        video_url: video(item),
        reminder_minutes: reminder(&item["reminders"], default_reminder),
        etag: text("etag"),
        attendees,
    })
}

/// A start or end: `dateTime` as Unix seconds, or an all-day `date` as YYYY-MM-DD.
fn when(time: &Value) -> Option<(Option<i64>, Option<String>)> {
    if let Some(instant) = time["dateTime"].as_str() {
        let parsed = chrono::DateTime::parse_from_rfc3339(instant).ok()?;
        return Some((Some(parsed.timestamp()), None));
    }
    let date = time["date"].as_str()?;
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    Some((None, Some(date.to_string())))
}

fn attendee(item: &Value) -> Option<Attendee> {
    Some(Attendee {
        address: item["email"].as_str()?.to_string(),
        name: item["displayName"].as_str().unwrap_or_default().to_string(),
        response: response(&item["responseStatus"]),
        organizer: item["organizer"].as_bool().unwrap_or(false),
    })
}

fn response(status: &Value) -> EventResponse {
    match status.as_str() {
        Some("accepted") => EventResponse::Accepted,
        Some("tentative") => EventResponse::Tentative,
        Some("declined") => EventResponse::Declined,
        _ => EventResponse::NeedsAction,
    }
}

/// The Meet link, or else the first video entry point; https only, as the interface opens it.
fn video(item: &Value) -> Option<String> {
    let entry_points = item["conferenceData"]["entryPoints"].as_array().into_iter().flatten();
    std::iter::once(&item["hangoutLink"])
        .chain(entry_points.filter(|e| e["entryPointType"] == "video").map(|e| &e["uri"]))
        .filter_map(Value::as_str)
        .find(|uri| call_link(uri))
        .map(String::from)
}

/// The event's own popup reminder, or the calendar's default when the event uses the defaults.
fn reminder(reminders: &Value, default_reminder: Option<i64>) -> Option<i64> {
    if reminders["useDefault"].as_bool() == Some(true) {
        return default_reminder;
    }
    reminders["overrides"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["method"] == "popup")
        .and_then(|r| r["minutes"].as_i64())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::remote::stand_in::{ok, serve, status, Reply};
    use crate::calendar::remote::{http, is_reconnect, DAY};
    use crate::calendar::model::EventResponse;

    const LIST: &str = include_str!("../../tests/fixtures/calendar/google/calendar_list.json");
    const PAGE_1: &str = include_str!("../../tests/fixtures/calendar/google/events_page_1.json");
    const PAGE_2: &str = include_str!("../../tests/fixtures/calendar/google/events_page_2.json");
    const PAGE_3: &str = include_str!("../../tests/fixtures/calendar/google/events_page_3.json");
    const TOKEN: &str = "made-up-access-token";
    const NOW: i64 = 1_797_263_232; // 2026-12-14 15:47:12 UTC

    fn api(base: &str) -> String {
        format!("{base}/calendar/v3")
    }

    fn first_page() -> Reply {
        Reply { status: "200 OK", headers: "ETag: \"list-etag-1\"\r\n".into(), body: PAGE_1.into() }
    }

    fn three_pages() -> Vec<Reply> {
        vec![first_page(), ok(PAGE_2), ok(PAGE_3)]
    }

    async fn fetch(base: &str, id: &str, default: Option<i64>, marker: Option<&str>) -> Result<Fetched> {
        let window = Window::around(NOW);
        instances(&http().unwrap(), &api(base), TOKEN, id, &window, default, marker).await
    }

    async fn rows_of(replies: Vec<Reply>, default: Option<i64>) -> (Vec<EventRow>, Option<String>) {
        let (base, _server) = serve(replies).await;
        match fetch(&base, "primary", default, None).await.unwrap() {
            Fetched::Rows { rows, marker } => (rows, marker),
            Fetched::Unchanged => panic!("nothing was cached"),
        }
    }

    fn row<'a>(rows: &'a [EventRow], id: &str) -> &'a EventRow {
        rows.iter().find(|r| r.remote_id == id).unwrap()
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

    #[test]
    fn the_app_reads_google_calendar_over_https() {
        let url = endpoint(API, &["calendars", "en.usa#holiday@group.v.calendar.google.com", "events"]).unwrap();
        assert_eq!(url.as_str(), "https://www.googleapis.com/calendar/v3/calendars/en.usa%23holiday@group.v.calendar.google.com/events");
    }

    #[tokio::test]
    async fn calendar_list_includes_holidays_read_only() {
        let (base, server) = serve(vec![ok(LIST)]).await;
        let list = calendars(&http().unwrap(), &api(&base), TOKEN).await.unwrap();
        let names: Vec<_> = list.iter().map(|(c, _)| c.name.as_str()).collect();
        assert_eq!(names, ["robin.example@gmail.com", "Rota", "Holidays in United States", "Sam Example"]);
        let (primary, reminder) = &list[0];
        assert!(!primary.read_only && primary.can_invite);
        assert_eq!((primary.color, *reminder), (0, Some(10)));
        let (rota, reminder) = &list[1];
        assert!(!rota.read_only && rota.can_invite);
        assert_eq!((rota.color, *reminder), (1, None));
        let (holidays, _) = &list[2];
        assert_eq!(holidays.remote_id, "en.usa#holiday@group.v.calendar.google.com");
        assert!(holidays.read_only && !holidays.can_invite);
        assert_eq!(holidays.color, 2);
        let (busy_only, _) = &list[3];
        assert!(busy_only.read_only && !busy_only.can_invite);
        assert_eq!(busy_only.color, colour_index(None, "sam.example@gmail.com"));
        let requests = server.await.unwrap();
        assert!(request_line(&requests[0]).starts_with("GET /calendar/v3/users/me/calendarList?"), "{}", requests[0]);
        assert_eq!(header(&requests[0], "authorization"), Some(format!("Bearer {TOKEN}").as_str()));
    }

    #[tokio::test]
    async fn the_calendar_list_pages_too() {
        let first = r#"{ "items": [{ "id": "one@example.com", "summary": "One", "accessRole": "owner" }], "nextPageToken": "made-up-list-2" }"#;
        let second = r#"{ "items": [{ "id": "two@example.com", "summary": "Two", "accessRole": "reader" }] }"#;
        let (base, server) = serve(vec![ok(first), ok(second)]).await;
        let list = calendars(&http().unwrap(), &api(&base), TOKEN).await.unwrap();
        assert_eq!(list.iter().map(|(c, _)| c.remote_id.as_str()).collect::<Vec<_>>(), ["one@example.com", "two@example.com"]);
        let requests = server.await.unwrap();
        assert!(request_line(&requests[1]).contains("pageToken=made-up-list-2"), "{}", requests[1]);
    }

    #[tokio::test]
    async fn instances_page_through_next_page_tokens() {
        let (base, server) = serve(three_pages()).await;
        let Fetched::Rows { rows, marker } = fetch(&base, "primary", Some(10), None).await.unwrap() else {
            panic!("expected rows");
        };
        let ids: Vec<_> = rows.iter().map(|r| r.remote_id.as_str()).collect();
        assert_eq!(ids, ["planning1a2b3c", "lisbontrip9z8y7x", "standup4d5e6f_20261210T080000Z", "hostile7g8h9i"]);
        assert_eq!(marker, Some(format!("{}|\"list-etag-1\"", Window::around(NOW).from)));
        let requests = server.await.unwrap();
        let first = request_line(&requests[0]);
        assert!(first.starts_with("GET /calendar/v3/calendars/primary/events?"), "{first}");
        for part in ["singleEvents=true", "timeMin=2026-10-15T00%3A00%3A00Z", "timeMax=2028-01-18T00%3A00%3A00Z", "maxResults=2500", "showDeleted=false"] {
            assert!(first.contains(part), "{part} in {first}");
        }
        assert!(!first.contains("pageToken"), "{first}");
        assert!(request_line(&requests[1]).contains("pageToken=made-up-page-2"));
        assert!(request_line(&requests[2]).contains("pageToken=made-up-page-3"));
        assert!(requests.iter().all(|r| header(r, "if-none-match").is_none()));
    }

    #[tokio::test]
    async fn an_unchanged_list_is_not_fetched_again() {
        let (_, marker) = rows_of(three_pages(), None).await;
        let marker = marker.unwrap();
        let (base, server) = serve(vec![status("304 Not Modified", "")]).await;
        assert!(matches!(fetch(&base, "primary", None, Some(&marker)).await.unwrap(), Fetched::Unchanged));
        let requests = server.await.unwrap();
        assert_eq!(header(&requests[0], "if-none-match"), Some("\"list-etag-1\""));
        // A marker from yesterday's window is not sent: the window has moved since.
        let yesterday = format!("{}|\"list-etag-1\"", Window::around(NOW - DAY).from);
        let (base, server) = serve(vec![ok(PAGE_3)]).await;
        assert!(matches!(fetch(&base, "primary", None, Some(&yesterday)).await.unwrap(), Fetched::Rows { .. }));
        assert_eq!(header(&server.await.unwrap()[0], "if-none-match"), None);
    }

    #[tokio::test]
    async fn an_expired_page_token_restarts_once() {
        let gone = || status("410 Gone", r#"{ "error": { "code": 410, "message": "Gone" } }"#);
        let (base, server) = serve(vec![first_page(), gone(), first_page(), ok(PAGE_2), ok(PAGE_3)]).await;
        let Fetched::Rows { rows, .. } = fetch(&base, "primary", None, None).await.unwrap() else {
            panic!("expected rows");
        };
        assert_eq!(rows.len(), 4, "the rows of the first try are not kept twice");
        let requests = server.await.unwrap();
        assert!(!request_line(&requests[2]).contains("pageToken"), "{}", requests[2]);
        let (base, _server) = serve(vec![first_page(), gone(), first_page(), gone()]).await;
        let error = fetch(&base, "primary", None, None).await.err().unwrap();
        assert!(error.0.contains("410"), "{}", error.0);
    }

    #[tokio::test]
    async fn a_missing_scope_asks_to_reconnect() {
        let insufficient = r#"{ "error": { "code": 403, "message": "Request had insufficient authentication scopes.", "errors": [{ "reason": "insufficientPermissions" }], "status": "PERMISSION_DENIED" } }"#;
        let scope = r#"{ "error": { "code": 403, "status": "PERMISSION_DENIED", "details": [{ "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "ACCESS_TOKEN_SCOPE_INSUFFICIENT" }] } }"#;
        let unauthorized = r#"{ "error": { "code": 401, "message": "Invalid Credentials" } }"#;
        for reply in [status("403 Forbidden", insufficient), status("403 Forbidden", scope), status("401 Unauthorized", unauthorized)] {
            let (base, _server) = serve(vec![reply]).await;
            let error = fetch(&base, "primary", None, None).await.err().unwrap();
            assert!(is_reconnect(&error), "{}", error.0);
            assert!(error.0.starts_with("Google Calendar"), "{}", error.0);
        }
        let rate = r#"{ "error": { "code": 403, "message": "Rate Limit Exceeded for robin.example@gmail.com", "errors": [{ "reason": "rateLimitExceeded" }] } }"#;
        for (reply, code) in [(status("403 Forbidden", rate), "403"), (status("429 Too Many Requests", "{}"), "429"), (status("503 Service Unavailable", "{}"), "503")] {
            let (base, _server) = serve(vec![reply]).await;
            let error = fetch(&base, "primary", None, None).await.err().unwrap();
            assert!(!is_reconnect(&error), "{}", error.0);
            assert!(error.0.contains(code), "{}", error.0);
            assert!(!error.0.contains("robin") && !error.0.contains(TOKEN), "{}", error.0);
        }
        let (base, _server) = serve(vec![status("403 Forbidden", insufficient)]).await;
        let error = calendars(&http().unwrap(), &api(&base), TOKEN).await.err().unwrap();
        assert!(is_reconnect(&error), "{}", error.0);
    }

    #[tokio::test]
    async fn a_calendar_api_switched_off_says_so() {
        let disabled = r#"{ "error": { "code": 403, "message": "Google Calendar API has not been used in project 123 before or it is disabled.", "errors": [{ "reason": "accessNotConfigured" }], "status": "PERMISSION_DENIED", "details": [{ "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "SERVICE_DISABLED" }] } }"#;
        let (base, _server) = serve(vec![status("403 Forbidden", disabled)]).await;
        let error = fetch(&base, "primary", None, None).await.err().unwrap();
        assert!(!is_reconnect(&error), "{}", error.0);
        assert!(error.0.contains("Google Calendar API is off"), "{}", error.0);
        assert!(!error.0.contains("123"), "{}", error.0);
    }

    #[tokio::test]
    async fn a_hostile_description_is_stored_as_is_and_marked_html() {
        let (rows, _) = rows_of(three_pages(), Some(10)).await;
        let vendor = row(&rows, "hostile7g8h9i");
        let page: serde_json::Value = serde_json::from_str(PAGE_3).unwrap();
        assert_eq!(vendor.description, page["items"][0]["description"].as_str().unwrap());
        assert!(vendor.description.contains("<script>") && vendor.description.contains("<img src="));
        assert!(vendor.description_is_html);
        assert!(vendor.private);
        assert_eq!(vendor.status, "tentative");
        assert_eq!(vendor.video_url, None, "a link that is not https is not offered");
        assert_eq!(vendor.zone, None);
        assert_eq!((vendor.start_utc, vendor.end_utc), (Some(1_796_990_400), Some(1_796_990_400 + 1800)));
        assert!(rows.iter().all(|r| r.status != "cancelled"));
        assert!(page["items"][1]["start"]["dateTime"].is_string(), "the cancelled instance has a time");
        assert!(rows.iter().all(|r| r.remote_id != "standup4d5e6f_20261211T080000Z"), "a cancelled instance is dropped");
        assert!(rows.iter().all(|r| r.description_is_html));
    }

    #[tokio::test]
    async fn calendar_ids_are_escaped_in_the_path() {
        let (base, server) = serve(vec![ok(PAGE_3), ok(PAGE_3)]).await;
        fetch(&base, "en.usa#holiday@group.v.calendar.google.com", None, None).await.unwrap();
        fetch(&base, "a/b?c d", None, None).await.unwrap();
        let requests = server.await.unwrap();
        assert!(request_line(&requests[0]).starts_with("GET /calendar/v3/calendars/en.usa%23holiday@group.v.calendar.google.com/events?"), "{}", requests[0]);
        assert!(request_line(&requests[1]).starts_with("GET /calendar/v3/calendars/a%2Fb%3Fc%20d/events?"), "{}", requests[1]);
    }

    #[tokio::test]
    async fn dot_calendar_ids_are_refused() {
        // Nothing listens: the request must not be made at all.
        for id in [".", ".."] {
            let error = fetch("http://127.0.0.1:9", id, None, None).await.err().unwrap();
            assert_eq!(error.0, "Google Calendar's address is not valid.", "{id}");
        }
        assert!(endpoint(API, &["calendars", "..x", "events"]).is_ok());
    }

    #[tokio::test]
    async fn all_day_and_timed_instances_map_with_zone_and_my_response() {
        let (rows, _) = rows_of(three_pages(), None).await;
        let planning = row(&rows, "planning1a2b3c");
        assert_eq!(planning.instance_key, "planning1a2b3c");
        assert_eq!(planning.series_id, None);
        assert_eq!((planning.title.as_str(), planning.location.as_str()), ("Planning with Kim", "Room 4"));
        assert_eq!((planning.start_utc, planning.end_utc), (Some(1_796_914_800), Some(1_796_914_800 + 3600)));
        assert_eq!((planning.start_date.as_deref(), planning.end_date.as_deref()), (None, None));
        assert_eq!(planning.zone.as_deref(), Some("Europe/Berlin"));
        assert_eq!(planning.my_response, Some(EventResponse::Tentative));
        assert_eq!(planning.organizer, "kim.example@gmail.com");
        assert!(planning.busy && !planning.private);
        assert_eq!(planning.status, "confirmed");
        assert_eq!(planning.etag, "\"3301000000000001\"");
        assert_eq!(planning.video_url.as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        let guests: Vec<_> = planning.attendees.iter().map(|a| (a.address.as_str(), a.name.as_str(), a.response, a.organizer)).collect();
        assert_eq!(guests, [
            ("kim.example@gmail.com", "Kim Example", EventResponse::Accepted, true),
            ("robin.example@gmail.com", "", EventResponse::Tentative, false),
            ("lee.example@gmail.com", "", EventResponse::NeedsAction, false),
        ]);
        let trip = row(&rows, "lisbontrip9z8y7x");
        assert_eq!((trip.start_date.as_deref(), trip.end_date.as_deref()), (Some("2026-12-12"), Some("2026-12-16")));
        assert_eq!((trip.start_utc, trip.end_utc, trip.zone.as_deref()), (None, None, None));
        assert!(!trip.busy, "a transparent event leaves the time free");
        assert_eq!(trip.my_response, None);
        assert!(trip.attendees.is_empty());
        let standup = row(&rows, "standup4d5e6f_20261210T080000Z");
        assert_eq!(standup.instance_key, "standup4d5e6f_20261210T080000Z");
        assert_eq!(standup.series_id.as_deref(), Some("standup4d5e6f"));
        assert_eq!(standup.start_utc, Some(1_796_889_600));
        assert_eq!(standup.video_url.as_deref(), Some("https://video.example.com/standup"));
    }

    #[tokio::test]
    async fn default_reminders_apply_when_the_event_uses_them() {
        let (rows, _) = rows_of(three_pages(), Some(10)).await;
        assert_eq!(row(&rows, "planning1a2b3c").reminder_minutes, Some(10));
        assert_eq!(row(&rows, "standup4d5e6f_20261210T080000Z").reminder_minutes, Some(5), "its own popup");
        assert_eq!(row(&rows, "lisbontrip9z8y7x").reminder_minutes, None, "no reminder");
        let (rows, _) = rows_of(three_pages(), None).await;
        assert_eq!(row(&rows, "planning1a2b3c").reminder_minutes, None, "the calendar has none");
    }

    #[tokio::test]
    async fn too_many_pages_keep_the_cache() {
        let endless = r#"{ "items": [], "nextPageToken": "made-up-more" }"#;
        let (base, server) = serve((0..MAX_PAGES).map(|_| ok(endless)).collect()).await;
        let error = fetch(&base, "primary", None, None).await.err().unwrap();
        assert!(error.0.contains("too many"), "{}", error.0);
        assert_eq!(server.await.unwrap().len(), MAX_PAGES, "it stops at the limit");
        let huge = format!(r#"{{ "items": [], "padding": "{}" }}"#, "x".repeat(MAX_PAGE_BYTES));
        let (base, _server) = serve(vec![ok(&huge)]).await;
        let error = fetch(&base, "primary", None, None).await.err().unwrap();
        assert!(error.0.contains("too large"), "{}", error.0);
    }

    #[test]
    fn a_video_link_is_offered_only_as_the_interface_would_open_it() {
        let item = |uri: &str| serde_json::json!({ "conferenceData": { "entryPoints": [{ "entryPointType": "video", "uri": uri }] } });
        assert_eq!(video(&item("https://meet.google.com/abc-defg-hij")).as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        assert_eq!(video(&item("https://example.zoom.us/j/123")).as_deref(), Some("https://example.zoom.us/j/123"));
        // A name before an @ hides where the link leads; the interface would not offer it.
        for hidden in ["https://meet.google.com@attacker.example/x", "https://user:pw@meet.example/x", "https://"] {
            assert_eq!(video(&item(hidden)), None, "{hidden}");
        }
        let both = serde_json::json!({ "hangoutLink": "https://meet.google.com@attacker.example/x", "conferenceData": { "entryPoints": [{ "entryPointType": "video", "uri": "https://meet.google.com/abc" }] } });
        assert_eq!(video(&both).as_deref(), Some("https://meet.google.com/abc"));
    }
}
