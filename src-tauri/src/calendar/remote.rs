//! What every calendar provider shares: the HTTP client, capped reads, the window of instances
//! kept, colours, the result of a listing and the "reconnect" error.

use std::time::Duration;

use super::model::Repeat;
use crate::error::{Error, Result};

pub(crate) const DAY: i64 = 24 * 60 * 60;
/// The most one page of a listing may hold, and the most pages one listing may take.
pub(crate) const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;
pub(crate) const MAX_PAGES: usize = 40;

/// The client for calendar providers: certificates checked as for mail, no redirects, https
/// only outside the tests, 10 s to connect and 30 s per request.
pub(crate) fn http() -> Result<reqwest::Client> {
    // reqwest is built without a bundled crypto provider; use the same one as the mail connections.
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    Ok(reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .https_only(!cfg!(test))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()?)
}

/// A response body of at most `limit` bytes; a larger one is refused, not cut.
pub(crate) async fn read_capped(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| Error(e.without_url().to_string()))? {
        if body.len() + chunk.len() > limit {
            return Err(Error("The calendar server sent a reply too large to read.".into()));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// A request that got no answer. The error names no address: it can hold a calendar's id. One
/// that found no connection (no network, or the name not found) says so: nothing was sent.
pub(crate) fn send_failed(provider: &str, error: reqwest::Error) -> Error {
    match no_connection(&error) {
        true => Error(format!("{provider} could not be reached ({NO_CONNECTION}).")),
        false => Error(format!("{provider} could not be reached ({}).", error.without_url())),
    }
}

/// Whether the connection itself could not be opened: the name was not found (hyper's "dns
/// error"), the address refused or could not be reached, or connecting timed out. Never a
/// TLS error, such as a certificate that was not accepted.
fn no_connection(error: &reqwest::Error) -> bool {
    use std::io::ErrorKind::*;
    let tls = |e: &(dyn std::error::Error + 'static)| e.is::<tokio_rustls::rustls::Error>();
    let mut network = error.is_connect() && error.is_timeout();
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(e) = source {
        if tls(e) {
            return false;
        }
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            // An io::Error's source skips the error it wraps, where rustls puts its own.
            if io.get_ref().is_some_and(|inner| tls(inner)) {
                return false;
            }
            network |= matches!(io.kind(), ConnectionRefused | TimedOut | NetworkUnreachable | HostUnreachable | NetworkDown | AddrNotAvailable);
        }
        network |= e.to_string() == "dns error";
        source = e.source();
    }
    error.is_connect() && network
}

const NO_CONNECTION: &str = "no connection";

/// Whether a request failed before anything was sent: no connection could be opened.
pub(crate) fn is_offline(error: &Error) -> bool {
    error.0.ends_with(&format!("could not be reached ({NO_CONNECTION})."))
}

/// The instances kept: from UTC midnight 60 days back to UTC midnight 400 days ahead, in Unix
/// seconds. The same all day, so a refresh replaces the same window as the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Window {
    pub from: i64,
    pub to: i64,
}

impl Window {
    pub(crate) fn around(now: i64) -> Window {
        let midnight = now - now.rem_euclid(DAY);
        Window { from: midnight - 60 * DAY, to: midnight + 400 * DAY }
    }

    pub(crate) fn from_rfc3339(&self) -> String {
        rfc3339(self.from)
    }

    pub(crate) fn to_rfc3339(&self) -> String {
        rfc3339(self.to)
    }
}

/// Unix seconds as RFC 3339 in UTC (`2026-12-10T15:00:00Z`).
pub(crate) fn rfc3339(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

/// The hues of the interface's six calendar colours (`--color-cal-0` to `-5` in
/// src/design/tokens.css): blue, green, orange, purple, red, teal.
const HUES: [f64; 6] = [219.0, 153.0, 28.0, 260.0, 3.0, 180.0];

/// The calendar colour (0 to 5) nearest in hue to the provider's colour. A grey, missing or
/// unreadable colour gets one from the calendar's id, the same every time.
pub(crate) fn colour_index(hex: Option<&str>, remote_id: &str) -> u8 {
    let Some(hue) = hex.and_then(hue) else {
        // FNV-1a: stable across runs and builds, unlike the standard library's hasher.
        let hash = remote_id
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        return (hash % 6) as u8;
    };
    let distance = |anchor: f64| {
        let d = (hue - anchor).abs();
        d.min(360.0 - d)
    };
    (0..HUES.len())
        .min_by(|a, b| distance(HUES[*a]).total_cmp(&distance(HUES[*b])))
        .unwrap_or(0) as u8
}

/// The hue (0 to 360) of `#rrggbb`; none for a grey (too little colour to place) or bad text.
fn hue(hex: &str) -> Option<f64> {
    let digits = hex.strip_prefix('#').filter(|d| d.len() == 6)?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    let [r, g, b] = [value >> 16, value >> 8, value].map(|c| (c & 0xff) as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let chroma = max - min;
    if chroma < 0.12 {
        return None;
    }
    let hue = if max == r {
        60.0 * (((g - b) / chroma).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / chroma + 2.0)
    } else {
        60.0 * ((r - g) / chroma + 4.0)
    };
    Some(hue)
}

/// The result of reading a calendar's instances.
pub(crate) enum Fetched {
    /// The provider says nothing changed since `marker`: the cache stays as it is.
    Unchanged,
    /// Every instance in the window, and the change marker to send next time.
    Rows { rows: Vec<crate::db::EventRow>, marker: Option<String> },
}

/// How every "reconnect" error ends; the sidebar offers "Reconnect calendar" for it.
pub(crate) const RECONNECT: &str = "Reconnect calendar and allow it again.";

/// The provider no longer lets this app read or change the calendar.
pub(crate) fn reconnect(provider: &str) -> Error {
    Error(format!("{provider} no longer gives this app access to the calendar. {RECONNECT}"))
}

/// Whether the error asks the user to reconnect the calendar: from a provider (`reconnect`) or
/// from renewing the calendar's access token (`sessions::calendar_secret`).
pub(crate) fn is_reconnect(error: &Error) -> bool {
    error.0.ends_with(RECONNECT) || error.0 == crate::sessions::CALENDAR_RECONNECT
}

/// The cached event a write is about: its calendar and its own id at the provider, the series
/// it is an instance of, and the version the cache holds (none when not known).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Target {
    pub calendar_remote: String,
    pub remote_id: String,
    pub series_id: Option<String>,
    pub etag: Option<String>,
}

/// The repeat rule (RFC 5545) of a preset, counted from the start; none for no repeat. `day` is
/// the start's date where the event happens: an all-day event's own date. A timed start has
/// none here, as the engine has no time-zone database: its rule names no day, and the provider
/// takes the weekday or date from the start in the event's zone.
pub(crate) fn rrule(preset: Repeat, day: Option<chrono::NaiveDate>) -> Option<String> {
    use chrono::Datelike;
    const DAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let rule = match (preset, day) {
        (Repeat::None, _) => return None,
        (Repeat::Daily, _) => "FREQ=DAILY".to_string(),
        (Repeat::Weekdays, _) => "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR".to_string(),
        (Repeat::Weekly, Some(d)) => format!("FREQ=WEEKLY;BYDAY={}", DAYS[d.weekday().num_days_from_monday() as usize]),
        (Repeat::Monthly, Some(d)) => format!("FREQ=MONTHLY;BYMONTHDAY={}", d.day()),
        (Repeat::Yearly, Some(d)) => format!("FREQ=YEARLY;BYMONTH={};BYMONTHDAY={}", d.month(), d.day()),
        (Repeat::Weekly, None) => "FREQ=WEEKLY".to_string(),
        (Repeat::Monthly, None) => "FREQ=MONTHLY".to_string(),
        (Repeat::Yearly, None) => "FREQ=YEARLY".to_string(),
    };
    Some(format!("RRULE:{rule}"))
}

/// The location and description to write for a typed video link: the link goes in the location
/// when that is empty, and otherwise on the description's first line. A description of none is
/// kept as it is and never written, so the link is then left out. A link already in either is
/// not added again.
pub(crate) fn place_video_link(link: &str, location: &str, description: Option<&str>) -> (String, Option<String>) {
    let unchanged = (location.to_string(), description.map(String::from));
    if link.is_empty() || has_link(location, link) || description.is_some_and(|d| has_link(d, link)) {
        return unchanged;
    }
    match description {
        _ if location.is_empty() => (link.to_string(), unchanged.1),
        Some("") => (unchanged.0, Some(link.to_string())),
        Some(text) => (unchanged.0, Some(format!("{link}\n{text}"))),
        None => unchanged,
    }
}

/// Whether `text` holds `link` as a whole link: a match counts only when it ends where a link
/// ends (`link_ends`), so `…/abc-1234` does not hold `…/abc-123`.
pub(crate) fn has_link(text: &str, link: &str) -> bool {
    !link.is_empty() && text.match_indices(link).any(|(at, _)| link_ends(&text[at + link.len()..]))
}

/// Whether a link ends where `rest` begins: at the text's end, whitespace, `<`, `>` or a quote;
/// an HTML entity other than `&amp;` (such as `&nbsp;`); or `.`, `,` or `)` that end a sentence.
fn link_ends(rest: &str) -> bool {
    let mut chars = rest.chars();
    match chars.next() {
        None => true,
        Some('.' | ',' | ')') => link_ends(chars.as_str()),
        Some('&') => chars.as_str().split_once(';').is_some_and(|(name, _)| {
            !name.is_empty() && name != "amp" && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '#')
        }),
        Some(c) => c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\''),
    }
}

/// `text` with `link` on its first line; none when the link is already in it, as typed or
/// HTML-escaped. In HTML (`html`) the link is escaped and ended by `<br>`, inside `<body>` when
/// there is one; in plain text it is ended by a line break.
pub(crate) fn link_first(link: &str, text: &str, html: bool) -> Option<String> {
    let escaped = escape_html(link);
    if has_link(text, link) || has_link(text, &escaped) {
        return None;
    }
    let shown = if html { escaped } else { link.to_string() };
    Some(match (html, text) {
        (_, "") => shown,
        (false, text) => format!("{shown}\n{text}"),
        (true, text) => first_in_html(text, &format!("{shown}<br>")),
    })
}

/// `html` with `first` inserted after its opening `<body …>` tag (in any case) when there is
/// one, else first.
pub(crate) fn first_in_html(html: &str, first: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let at = lower.find("<body").and_then(|b| lower[b..].find('>').map(|e| b + e + 1)).unwrap_or(0);
    format!("{}{first}{}", &html[..at], &html[at..])
}

pub(crate) fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// The wall date and time in `zone` (an IANA name such as Europe/Berlin) of a UTC instant in
/// Unix seconds; none for a zone the time-zone database does not know.
pub(crate) fn local_time(seconds: i64, zone: &str) -> Option<chrono::NaiveDateTime> {
    let zone = jiff::tz::TimeZone::get(zone).ok()?;
    let wall = zone.to_datetime(jiff::Timestamp::from_second(seconds).ok()?);
    let date = chrono::NaiveDate::from_ymd_opt(wall.year().into(), wall.month() as u32, wall.day() as u32)?;
    date.and_hms_opt(wall.hour() as u32, wall.minute() as u32, wall.second() as u32)
}

/// Whether the wall time in `zone` of a UTC instant comes twice, in the hour repeated when
/// summer time ends; false for a zone the time-zone database does not know.
pub(crate) fn wall_time_repeats(seconds: i64, zone: &str) -> bool {
    let (Ok(zone), Ok(at)) = (jiff::tz::TimeZone::get(zone), jiff::Timestamp::from_second(seconds)) else {
        return false;
    };
    zone.to_ambiguous_timestamp(zone.to_datetime(at)).is_ambiguous()
}

#[cfg(test)]
pub(crate) mod stand_in {
    //! A stand-in HTTP server on 127.0.0.1 for the provider tests: it answers each connection
    //! with the next scripted reply and records the requests it got.
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    pub(crate) struct Reply {
        pub status: &'static str,
        pub headers: String,
        pub body: String,
    }

    pub(crate) fn ok(body: &str) -> Reply {
        Reply { status: "200 OK", headers: String::new(), body: body.to_string() }
    }

    pub(crate) fn status(status: &'static str, body: &str) -> Reply {
        Reply { status, headers: String::new(), body: body.to_string() }
    }

    /// The server's base address (`http://127.0.0.1:<port>`) and the requests it received.
    pub(crate) async fn serve(replies: Vec<Reply>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let task = tokio::spawn(async move {
            let mut requests = Vec::new();
            for reply in replies {
                let (mut stream, _) = listener.accept().await.unwrap();
                requests.push(read_request(&mut stream).await);
                let _ = stream
                    .write_all(format!("HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n{}", reply.status, reply.body.len(), reply.headers, reply.body).as_bytes())
                    .await;
            }
            requests
        });
        (base, task)
    }

    async fn read_request(stream: &mut tokio::net::TcpStream) -> String {
        let mut buffer = vec![0u8; 8192];
        let mut request = String::new();
        loop {
            let n = stream.read(&mut buffer).await.unwrap();
            assert_ne!(n, 0, "client closed before sending its request");
            request.push_str(&String::from_utf8_lossy(&buffer[..n]));
            if let Some((head, body)) = request.split_once("\r\n\r\n") {
                let length: usize = head
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap()))
                    .unwrap_or(0);
                if body.len() >= length {
                    return request;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::stand_in::{ok, serve, Reply};
    use super::*;
    use crate::calendar::model::Repeat;

    #[test]
    fn the_window_is_midnight_aligned() {
        // 2026-12-14 15:47:12 UTC
        let window = Window::around(1_797_263_232);
        let midnight = 1_797_206_400; // 2026-12-14 00:00:00 UTC
        assert_eq!(window.from, midnight - 60 * DAY);
        assert_eq!(window.to, midnight + 400 * DAY);
        assert_eq!(Window::around(midnight), window);
        assert_eq!(Window::around(midnight + DAY - 1), window);
        assert_eq!(window.from_rfc3339(), "2026-10-15T00:00:00Z");
        assert_eq!(window.to_rfc3339(), "2028-01-18T00:00:00Z");
    }

    #[test]
    fn colours_map_to_the_nearest_calendar_token() {
        // The interface's own tokens (src/design/tokens.css, light and dark) map to themselves.
        let light = ["#2563d9", "#1d8556", "#c2600a", "#7c4dda", "#d23f37", "#0f8585"];
        let dark = ["#6f9dff", "#4cc48d", "#f0a150", "#a98bff", "#f07a72", "#3cc6c2"];
        for (index, (l, d)) in light.iter().zip(dark).enumerate() {
            assert_eq!(colour_index(Some(l), "x"), index as u8, "{l}");
            assert_eq!(colour_index(Some(d), "x"), index as u8, "{d}");
        }
        // Google's calendar colours.
        assert_eq!(colour_index(Some("#4986e7"), "x"), 0);
        assert_eq!(colour_index(Some("#16a765"), "x"), 1);
        assert_eq!(colour_index(Some("#ffad46"), "x"), 2);
        assert_eq!(colour_index(Some("#a47ae2"), "x"), 3);
        assert_eq!(colour_index(Some("#f83a22"), "x"), 4);
        assert_eq!(colour_index(Some("#9fe1e7"), "x"), 5);
        assert_eq!(colour_index(Some("#FA573C"), "x"), 4, "upper case");
        // Grey, missing or unreadable: the same index for the same calendar every time.
        for id in ["a@example.com", "b@example.com", "en.usa#holiday@group.v.calendar.google.com"] {
            let fallback = colour_index(None, id);
            assert!(fallback < 6);
            assert_eq!(colour_index(Some("#cabdbf"), id), fallback);
            assert_eq!(colour_index(Some("#ffffff"), id), fallback);
            assert_eq!(colour_index(Some("blue"), id), fallback);
            assert_eq!(colour_index(Some("#12345"), id), fallback);
        }
        let spread: std::collections::HashSet<u8> =
            (0..60).map(|n| colour_index(None, &format!("calendar-{n}"))).collect();
        assert_eq!(spread.len(), 6, "the fallback uses every colour");
    }

    #[tokio::test]
    async fn an_oversized_body_is_refused() {
        let (base, server) = serve(vec![ok(&"x".repeat(2048)), ok(&"y".repeat(1024))]).await;
        let client = http().unwrap();
        let response = client.get(format!("{base}/big")).send().await.unwrap();
        let error = read_capped(response, 1024).await.unwrap_err();
        assert!(error.0.contains("too large"), "{}", error.0);
        let response = client.get(format!("{base}/fits")).send().await.unwrap();
        assert_eq!(read_capped(response, 1024).await.unwrap(), vec![b'y'; 1024]);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let elsewhere = Reply {
            status: "302 Found",
            headers: "Location: http://127.0.0.1:9/elsewhere\r\n".into(),
            body: String::new(),
        };
        let (base, server) = serve(vec![elsewhere]).await;
        let response = http().unwrap().get(format!("{base}/list")).send().await.unwrap();
        assert_eq!(response.status(), 302);
        assert_eq!(server.await.unwrap().len(), 1);
    }

    #[test]
    fn a_lost_grant_asks_to_reconnect() {
        let error = reconnect("Google Calendar");
        assert!(is_reconnect(&error));
        assert!(error.0.starts_with("Google Calendar "), "{}", error.0);
        assert!(error.0.ends_with(RECONNECT), "{}", error.0);
        // The renewal's own wording (sessions::calendar_secret) counts as well.
        assert!(is_reconnect(&Error(crate::sessions::CALENDAR_RECONNECT.into())));
        assert!(!is_reconnect(&Error("Google Calendar refused the request (500 Internal Server Error).".into())));
        assert!(!is_reconnect(&Error("Calendar was switched off for this account. Nothing was changed.".into())));
    }

    #[test]
    fn presets_become_rrules() {
        let thursday = chrono::NaiveDate::from_ymd_opt(2026, 12, 10);
        assert_eq!(rrule(Repeat::None, thursday), None);
        assert_eq!(rrule(Repeat::Daily, thursday).as_deref(), Some("RRULE:FREQ=DAILY"));
        assert_eq!(rrule(Repeat::Weekdays, thursday).as_deref(), Some("RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"));
        assert_eq!(rrule(Repeat::Weekly, thursday).as_deref(), Some("RRULE:FREQ=WEEKLY;BYDAY=TH"));
        assert_eq!(rrule(Repeat::Monthly, thursday).as_deref(), Some("RRULE:FREQ=MONTHLY;BYMONTHDAY=10"));
        assert_eq!(rrule(Repeat::Yearly, thursday).as_deref(), Some("RRULE:FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=10"));
        let days = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
        for (offset, day) in days.iter().enumerate() {
            let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 7 + offset as u32);
            assert_eq!(rrule(Repeat::Weekly, date), Some(format!("RRULE:FREQ=WEEKLY;BYDAY={day}")));
        }
        let leap = chrono::NaiveDate::from_ymd_opt(2028, 2, 29);
        assert_eq!(rrule(Repeat::Yearly, leap).as_deref(), Some("RRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29"));
        assert_eq!(rrule(Repeat::Monthly, chrono::NaiveDate::from_ymd_opt(2027, 1, 31)).as_deref(), Some("RRULE:FREQ=MONTHLY;BYMONTHDAY=31"));
        // A timed start's own day is not known here: the provider counts from the start in the
        // event's zone, so the rule names no day.
        assert_eq!(rrule(Repeat::None, None), None);
        assert_eq!(rrule(Repeat::Daily, None).as_deref(), Some("RRULE:FREQ=DAILY"));
        assert_eq!(rrule(Repeat::Weekdays, None).as_deref(), Some("RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"));
        assert_eq!(rrule(Repeat::Weekly, None).as_deref(), Some("RRULE:FREQ=WEEKLY"));
        assert_eq!(rrule(Repeat::Monthly, None).as_deref(), Some("RRULE:FREQ=MONTHLY"));
        assert_eq!(rrule(Repeat::Yearly, None).as_deref(), Some("RRULE:FREQ=YEARLY"));
    }

    #[test]
    fn a_video_link_goes_to_the_location_or_the_description() {
        let link = "https://meet.example.com/abc-defg";
        let placed = |location: &str, description: Option<&str>| place_video_link(link, location, description);
        let owned = |location: &str, description: Option<&str>| (location.to_string(), description.map(String::from));
        // No link: nothing changes.
        assert_eq!(place_video_link("", "Room 4", Some("Agenda")), owned("Room 4", Some("Agenda")));
        assert_eq!(place_video_link("", "", None), owned("", None));
        // An empty location takes it; the description stays as it is.
        assert_eq!(placed("", Some("Agenda")), owned(link, Some("Agenda")));
        assert_eq!(placed("", None), owned(link, None));
        // Otherwise it is the description's first line.
        assert_eq!(placed("Room 4", Some("Agenda\nBring notes")), owned("Room 4", Some(&format!("{link}\nAgenda\nBring notes"))));
        assert_eq!(placed("Room 4", Some("")), owned("Room 4", Some(link)));
        // A description kept as it is (formatted, which the dialog cannot show) is never written.
        assert_eq!(placed("Room 4", None), owned("Room 4", None));
        // A link already there is not added again.
        assert_eq!(placed(link, Some("Agenda")), owned(link, Some("Agenda")));
        assert_eq!(placed("Room 4", Some(&format!("{link}\nAgenda"))), owned("Room 4", Some(&format!("{link}\nAgenda"))));
    }

    #[test]
    fn a_longer_link_that_starts_with_the_typed_one_does_not_count_as_present() {
        let typed = "https://meet.example.com/abc-123";
        let longer = "https://meet.example.com/abc-1234";
        let owned = |location: &str, description: Option<&str>| (location.to_string(), description.map(String::from));
        // The longer link in the location: the typed one goes on the description's first line.
        assert_eq!(place_video_link(typed, longer, Some("Agenda")), owned(longer, Some(&format!("{typed}\nAgenda"))));
        // The longer link in the description: the typed one is still added.
        let notes = format!("Old call: {longer}\nAgenda");
        assert_eq!(place_video_link(typed, "Room 4", Some(&notes)), owned("Room 4", Some(&format!("{typed}\n{notes}"))));
        assert_eq!(place_video_link(typed, "Room 4", Some(&format!("{longer}/x"))), owned("Room 4", Some(&format!("{typed}\n{longer}/x"))));
        // The typed link itself, ended by the text's end, a space, a line break, `<` or a quote: present.
        for ending in ["", " and more", "\nmore", "<br>", "\"", "'"] {
            let notes = format!("Join: {typed}{ending}");
            assert_eq!(place_video_link(typed, "Room 4", Some(&notes)), owned("Room 4", Some(&notes)), "{ending:?}");
        }
        // Found later in the text after a longer one: present.
        let both = format!("{longer} or {typed}");
        assert_eq!(place_video_link(typed, "Room 4", Some(&both)), owned("Room 4", Some(&both)));
        assert!(has_link(&format!("<a href=\"{typed}\">join</a>"), typed));
        assert!(!has_link(&format!("{typed}?pwd=1"), typed));
        assert!(!has_link("", typed));
    }

    #[test]
    fn a_link_ends_at_punctuation_a_closing_bracket_or_an_html_entity() {
        let typed = "https://meet.example.com/abc-123";
        for ending in [".", ",", ")", ").", "> more", "&nbsp;", "&#160;", ".<br>", ", or"] {
            assert!(has_link(&format!("Join: {typed}{ending}"), typed), "{ending:?}");
        }
        // A longer link is still not the typed one.
        for ending in [".html", ",x", ")x", "&amp;pwd=1", "&pwd=1", "&", "&;"] {
            assert!(!has_link(&format!("Join: {typed}{ending}"), typed), "{ending:?}");
        }
    }

    #[test]
    fn a_link_goes_first_escaped_in_html_and_on_its_own_line_in_text() {
        let link = "https://meet.example.com/j/1?pwd=made-up&from=app";
        let escaped = "https://meet.example.com/j/1?pwd=made-up&amp;from=app";
        assert_eq!(link_first(link, "<p>Agenda</p>", true).as_deref(), Some(format!("{escaped}<br><p>Agenda</p>").as_str()));
        assert_eq!(link_first(link, "Agenda", false).as_deref(), Some(format!("{link}\nAgenda").as_str()));
        assert_eq!(link_first(link, "", true).as_deref(), Some(escaped));
        assert_eq!(link_first(link, "", false).as_deref(), Some(link));
        // Inside the body of a whole document, in any case.
        let page = "<HTML><BODY class=\"x\"><p>Agenda</p></BODY></HTML>";
        assert_eq!(link_first(link, page, true), Some(format!("<HTML><BODY class=\"x\">{escaped}<br><p>Agenda</p></BODY></HTML>")));
        // Already there, as typed or escaped: none, so a second save adds nothing.
        for present in [format!("{escaped}<br><p>Agenda</p>"), format!("<a href=\"{escaped}\">Join</a>"), format!("{link}\nAgenda")] {
            assert_eq!(link_first(link, &present, true), None, "{present}");
            assert_eq!(link_first(link, &present, false), None, "{present}");
        }
    }

    #[test]
    fn local_time_follows_the_zone_and_its_changes() {
        let utc = |y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32| {
            chrono::NaiveDate::from_ymd_opt(y, mo, d).unwrap().and_hms_opt(h, mi, s).unwrap().and_utc().timestamp()
        };
        let wall = |text: &str| chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S").unwrap();
        let berlin = |seconds: i64| local_time(seconds, "Europe/Berlin");
        // Summer time starts on 29 March 2026 at 01:00 UTC (02:00 becomes 03:00).
        assert_eq!(berlin(utc(2026, 3, 29, 0, 59, 59)), Some(wall("2026-03-29T01:59:59")));
        assert_eq!(berlin(utc(2026, 3, 29, 1, 0, 0)), Some(wall("2026-03-29T03:00:00")));
        // It ends on 25 October 2026 at 01:00 UTC (03:00 becomes 02:00).
        assert_eq!(berlin(utc(2026, 10, 25, 0, 59, 59)), Some(wall("2026-10-25T02:59:59")));
        assert_eq!(berlin(utc(2026, 10, 25, 1, 0, 0)), Some(wall("2026-10-25T02:00:00")));
        assert_eq!(berlin(utc(2026, 12, 10, 8, 0, 0)), Some(wall("2026-12-10T09:00:00")));
        // Los Angeles: eight hours behind in winter, seven in summer, and on the day before.
        assert_eq!(local_time(utc(2026, 12, 9, 7, 30, 0), "America/Los_Angeles"), Some(wall("2026-12-08T23:30:00")));
        assert_eq!(local_time(utc(2026, 7, 1, 15, 0, 0), "America/Los_Angeles"), Some(wall("2026-07-01T08:00:00")));
        // An unknown zone has no wall time.
        for zone in ["Mars/Olympus_Mons", "W. Europe Standard Time", ""] {
            assert_eq!(local_time(utc(2026, 12, 10, 8, 0, 0), zone), None, "{zone:?}");
        }
    }

    #[tokio::test]
    async fn only_a_connection_that_could_not_open_counts_as_offline() {
        let refused = http().unwrap().get("http://127.0.0.1:9/calendars").send().await.unwrap_err();
        assert!(is_offline(&send_failed("Google Calendar", refused)));
        // A server that answers in plain text where TLS was asked for: a TLS error, not offline.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;
            let (mut stream, _) = listener.accept().await.unwrap();
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await;
        });
        let tls = http().unwrap().get(format!("https://127.0.0.1:{port}/calendars")).send().await.unwrap_err();
        assert!(tls.is_connect(), "reqwest counts a failed handshake as a connect error");
        let shown = send_failed("Google Calendar", tls);
        assert!(!is_offline(&shown), "{}", shown.0);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_failed_request_does_not_name_the_address() {
        // Nothing listens on the discard port; the address names a calendar.
        let url = "http://127.0.0.1:9/calendars/robin.example@gmail.com/events";
        let error = http().unwrap().get(url).send().await.unwrap_err();
        let shown = send_failed("Google Calendar", error);
        assert!(shown.0.starts_with("Google Calendar could not be reached"), "{}", shown.0);
        assert!(!shown.0.contains("robin"), "{}", shown.0);
    }
}
