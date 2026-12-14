//! CalDAV against a real server: the local Radicale.
//!
//! Start it with `sh tests/caldav-server.sh` (from the repository root), then run
//! `HANKOMAIL_TEST_CALDAV=127.0.0.1:5232 cargo test --manifest-path src-tauri/Cargo.toml --test caldav_sync`.
//! Without that variable the test is skipped, so plain `cargo test` needs no server.

use chrono::{Duration, Utc};
use hankomail_lib::calendar::caldav::{discover, Login};

const USER: &str = "sam@example.com";
const PASSWORD: &str = "pass";
const DAY: i64 = 24 * 60 * 60;

fn server() -> Option<String> {
    std::env::var("HANKOMAIL_TEST_CALDAV").ok().filter(|s| !s.is_empty())
}

fn utc(time: chrono::DateTime<Utc>) -> String {
    time.format("%Y%m%dT%H%M%SZ").to_string()
}

fn event(uid: &str, summary: &str, start: chrono::DateTime<Utc>, rrule: Option<&str>) -> String {
    let rule = rrule.map(|r| format!("RRULE:{r}\r\n")).unwrap_or_default();
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//HankoMail//Test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:{}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{summary}\r\n{rule}END:VEVENT\r\nEND:VCALENDAR\r\n",
        utc(start),
        utc(start),
        utc(start + Duration::minutes(30)),
    )
}

/// Seeds the calendar with raw WebDAV requests, as another client would.
async fn seed(base: &str, calendar: &str, events: &[(&str, String)]) {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let made = client
        .request(reqwest::Method::from_bytes(b"MKCALENDAR").unwrap(), format!("{base}{calendar}"))
        .basic_auth(USER, Some(PASSWORD))
        .send()
        .await
        .unwrap();
    // 201 when new; a calendar left from an earlier run is reused.
    assert!(made.status().is_success() || made.status().as_u16() == 405 || made.status().as_u16() == 409, "{}", made.status());
    for (name, body) in events {
        let put = client
            .put(format!("{base}{calendar}{name}"))
            .basic_auth(USER, Some(PASSWORD))
            .header("Content-Type", "text/calendar; charset=utf-8")
            .body(body.clone())
            .send()
            .await
            .unwrap();
        assert!(put.status().is_success(), "{name}: {}", put.status());
    }
}

#[tokio::test]
async fn discovers_and_reads_a_real_calendar_server() {
    let Some(target) = server() else {
        eprintln!("HANKOMAIL_TEST_CALDAV not set; skipping");
        return;
    };
    let base = format!("http://{target}");
    // As the server writes hrefs: the address's `@` percent-encoded.
    let calendar = format!("/{}/hankomail-test/", USER.replace('@', "%40"));
    let midnight = Utc::now().date_naive().and_hms_opt(0, 0, 0).unwrap().and_utc();
    let single = event("hankomail-single", "Dentist", midnight + Duration::days(1) + Duration::hours(9), None);
    let weekly = event("hankomail-weekly", "Standup", midnight + Duration::hours(10), Some("FREQ=WEEKLY;COUNT=4"));
    seed(&base, &calendar, &[("single.ics", single), ("weekly.ics", weekly)]).await;

    // A wrong password is refused, and named without the password.
    let wrong = Login { user: USER.into(), password: "wrong".into() };
    let refused = discover(USER, Some(&format!("{base}/")), wrong, None).await.err().unwrap();
    assert!(refused.0.contains("did not accept"), "{}", refused.0);

    let login = Login { user: USER.into(), password: PASSWORD.into() };
    let dav = discover(USER, Some(&format!("{base}/")), login, None).await.unwrap();
    assert!(dav.home().starts_with(&base), "{}", dav.home());
    let calendars = dav.calendars().await.unwrap();
    let (row, ctag) = calendars.iter().find(|(c, _)| c.remote_id == calendar).expect("the seeded calendar is listed");
    assert!(!row.read_only);
    assert!(ctag.is_some(), "a change marker");

    let now = midnight.timestamp();
    let (from, to) = (now - 60 * DAY, now + 400 * DAY);
    let instances = dav.instances(&calendar, from, to, None, ctag.as_deref()).await.unwrap();
    assert!(!instances.not_expanded, "Radicale expands repeating events");
    assert_eq!(instances.skipped, 0);
    let rows = instances.rows();
    let dentist: Vec<_> = rows.iter().filter(|r| r.title == "Dentist").collect();
    assert_eq!(dentist.len(), 1);
    assert_eq!(dentist[0].start_utc, Some(now + DAY + 9 * 3600));
    assert_eq!(dentist[0].series_id, None);
    let mut standups: Vec<_> = rows.iter().filter(|r| r.title == "Standup").collect();
    standups.sort_by_key(|r| r.start_utc);
    let starts: Vec<Option<i64>> = standups.iter().map(|r| r.start_utc).collect();
    let weekly_starts: Vec<Option<i64>> = (0..4).map(|w| Some(now + 10 * 3600 + w * 7 * DAY)).collect();
    assert_eq!(starts, weekly_starts);
    assert!(standups.iter().all(|r| r.series_id.as_deref() == Some("hankomail-weekly")));
    assert!(standups.iter().all(|r| r.instance_key.starts_with(&format!("{calendar}weekly.ics#"))));
    let keys: std::collections::HashSet<&str> = standups.iter().map(|r| r.instance_key.as_str()).collect();
    assert_eq!(keys.len(), 4, "each instance has its own key");

    // Nothing changed since: not asked again.
    let marker = format!("{from}|{}", ctag.as_deref().unwrap());
    let again = dav.instances(&calendar, from, to, Some(&marker), ctag.as_deref()).await.unwrap();
    assert!(again.rows().is_empty());
}
