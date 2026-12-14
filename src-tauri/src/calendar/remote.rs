//! What every calendar provider shares: the HTTP client, capped reads, the window of instances
//! kept, colours, the result of a listing and the "reconnect" error.
// The calendar task (S15) is the caller; until it lands only the tests use these.
#![cfg_attr(not(test), allow(dead_code))]

use std::time::Duration;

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

/// A request that got no answer. The error names no address: it can hold a calendar's id.
pub(crate) fn send_failed(provider: &str, error: reqwest::Error) -> Error {
    Error(format!("{provider} could not be reached ({}).", error.without_url()))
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

fn rfc3339(seconds: i64) -> String {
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
