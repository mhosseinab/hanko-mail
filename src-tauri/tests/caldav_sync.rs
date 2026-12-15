//! CalDAV against a real server: the local Radicale. Reads, and the writes (create, edit,
//! delete, answer).
//!
//! Start it with `sh tests/caldav-server.sh` (from the repository root), then run
//! `HANKOMAIL_TEST_CALDAV=127.0.0.1:5232 cargo test --manifest-path src-tauri/Cargo.toml --test caldav_sync`.
//! Without that variable the test is skipped, so plain `cargo test` needs no server.

use chrono::{Duration, Utc};
use hankomail_lib::calendar::caldav::{discover, Login};
use hankomail_lib::calendar::caldav_write::{self, Cached};
use hankomail_lib::calendar::model::{EventDraft, EventResponse, Guest, Reminder, Repeat, WriteScope};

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

fn draft(title: &str, start: i64, minutes: i64, repeat: Option<Repeat>) -> EventDraft {
    EventDraft {
        calendar_id: 1,
        title: title.into(),
        start_utc: Some(start),
        end_utc: Some(start + minutes * 60),
        start_date: None,
        end_date: None,
        zone: "Europe/Berlin".into(),
        repeat,
        guests: vec![],
        guests_can_invite: None,
        video_url: String::new(),
        location: String::new(),
        reminder_minutes: Some(Reminder::Minutes(10)),
        description: Some(String::new()),
        visibility: None,
        busy: true,
    }
}

/// The hour in Berlin of an instant.
fn berlin_hour(seconds: i64) -> i8 {
    let zone = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    zone.to_datetime(jiff::Timestamp::from_second(seconds).unwrap()).hour()
}

#[tokio::test]
async fn radicale_create_edit_delete_and_rsvp() {
    let Some(target) = server() else {
        eprintln!("HANKOMAIL_TEST_CALDAV not set; skipping");
        return;
    };
    let base = format!("http://{target}");
    let calendar = format!("/{}/hankomail-writes-{}/", USER.replace('@', "%40"), Utc::now().timestamp_millis());
    let midnight = Utc::now().date_naive().and_hms_opt(0, 0, 0).unwrap().and_utc();
    let tomorrow = (midnight + Duration::days(1)).timestamp();
    let invitation = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Example//Made-up//EN\r\nBEGIN:VEVENT\r\nUID:hankomail-invite\r\nDTSTAMP:{0}\r\nDTSTART:{0}\r\nDTEND:{1}\r\nSUMMARY:Invitation\r\nX-MADEUP:keep\r\nORGANIZER:mailto:lee@example.com\r\nATTENDEE;CN=Lee;PARTSTAT=ACCEPTED:mailto:lee@example.com\r\nATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:Sam@Example.com\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        utc(midnight + Duration::days(2) + Duration::hours(14)),
        utc(midnight + Duration::days(2) + Duration::hours(15)),
    );
    seed(&base, &calendar, &[("invite.ics", invitation)]).await;
    let login = Login { user: USER.into(), password: PASSWORD.into() };
    let dav = discover(USER, Some(&format!("{base}/")), login, None).await.unwrap();
    let (row, _) = dav.calendars().await.unwrap().into_iter().find(|(c, _)| c.remote_id == calendar).unwrap();
    assert!(!row.can_invite, "Radicale sends no invitations");
    let (from, to) = (midnight.timestamp() - 60 * DAY, midnight.timestamp() + 400 * DAY);
    let rows = async || dav.instances(&calendar, from, to, None, None).await.unwrap().rows().to_vec();

    // Guests are refused; a single event and a weekly series in Berlin are created.
    let mut invited = draft("Party", tomorrow + 18 * 3600, 60, None);
    invited.guests = vec![Guest { address: "kim@example.com".into(), name: "Kim".into() }];
    assert_eq!(caldav_write::create(&dav, &calendar, false, &invited).await.err().unwrap().0, caldav_write::NO_INVITATIONS);
    let single = caldav_write::create(&dav, &calendar, false, &draft("Dentist", tomorrow + 9 * 3600, 30, None)).await.unwrap();
    assert!(single.starts_with(&calendar) && single.ends_with(".ics"), "{single}");
    let berlin_nine = tomorrow + 8 * 3600 - if berlin_hour(tomorrow + 8 * 3600) == 10 { 3600 } else { 0 };
    caldav_write::create(&dav, &calendar, false, &draft("Standup", berlin_nine, 15, Some(Repeat::Weekly))).await.unwrap();
    let all = rows().await;
    let standups: Vec<_> = all.iter().filter(|r| r.title == "Standup").collect();
    assert!(standups.len() > 50, "a year of weeks: {}", standups.len());
    assert!(standups.iter().all(|r| berlin_hour(r.start_utc.unwrap()) == 9), "09:00 in Berlin across the change of offset");
    let dentist = all.iter().find(|r| r.title == "Dentist").unwrap();
    assert_eq!((dentist.start_utc, dentist.reminder_minutes), (Some(tomorrow + 9 * 3600), None));

    // Edit the single event, then one instance of the series.
    caldav_write::update(&dav, &Cached::of(dentist), &draft("Dentist (moved)", tomorrow + 10 * 3600, 30, None), WriteScope::This, false).await.unwrap();
    let mut by_start = standups.iter().map(|r| (*r).clone()).collect::<Vec<_>>();
    by_start.sort_by_key(|r| r.start_utc);
    let second = &by_start[1];
    let start = second.start_utc.unwrap();
    caldav_write::update(&dav, &Cached::of(second), &draft("Standup (late)", start + 3600, 15, None), WriteScope::This, false).await.unwrap();
    let all = rows().await;
    let moved = all.iter().find(|r| r.title == "Dentist (moved)").unwrap();
    assert_eq!(moved.start_utc, Some(tomorrow + 10 * 3600));
    let late = all.iter().find(|r| r.title == "Standup (late)").unwrap();
    assert_eq!((late.start_utc, late.instance_key.as_str()), (Some(start + 3600), second.instance_key.as_str()));
    assert_eq!(all.iter().filter(|r| r.title == "Standup").count(), standups.len() - 1);
    // A stale version is refused and nothing is written.
    let stale = caldav_write::update(&dav, &Cached { etag: Some("\"stale\""), ..Cached::of(moved) }, &draft("Never", tomorrow, 30, None), WriteScope::This, false).await;
    assert_eq!(stale.err().unwrap().0, caldav_write::CHANGED);

    // Delete the third instance, answer the invitation, then delete the series and the event.
    let third = &by_start[2];
    let current = all.iter().find(|r| r.instance_key == third.instance_key).unwrap();
    caldav_write::delete(&dav, &third.instance_key, Some(&current.etag), WriteScope::This).await.unwrap();
    let invite = all.iter().find(|r| r.title == "Invitation").unwrap();
    caldav_write::respond(&dav, &invite.instance_key, EventResponse::Accepted).await.unwrap();
    let all = rows().await;
    assert!(all.iter().all(|r| r.instance_key != third.instance_key), "the instance is gone");
    assert_eq!(all.iter().filter(|r| r.title == "Standup").count(), standups.len() - 2);
    let invite = all.iter().find(|r| r.title == "Invitation").unwrap();
    assert_eq!(invite.my_response, Some(EventResponse::Accepted));
    let lee = invite.attendees.iter().find(|a| a.address == "lee@example.com").unwrap();
    assert_eq!(lee.response, EventResponse::Accepted);
    // The series moves an hour later: the deleted week stays deleted and the late one stays
    // its own instance (R-37).
    let fourth = all.iter().find(|r| r.instance_key == by_start[3].instance_key).unwrap();
    let at = fourth.start_utc.unwrap();
    caldav_write::update(&dav, &Cached::of(fourth), &draft("Standup", at + 3600, 15, None), WriteScope::Series, false).await.unwrap();
    let all = rows().await;
    let standups: Vec<_> = all.iter().filter(|r| r.title == "Standup").collect();
    assert_eq!(standups.len(), by_start.len() - 2, "no week came back, no extra week");
    assert!(standups.iter().all(|r| berlin_hour(r.start_utc.unwrap()) == 10));
    let third_start = by_start[2].start_utc.unwrap();
    assert!(all.iter().all(|r| r.start_utc != Some(third_start + 3600)), "the deleted week stays deleted");
    let late: Vec<_> = all.iter().filter(|r| r.title == "Standup (late)").collect();
    assert_eq!(late.len(), 1);
    assert_eq!(late[0].start_utc, Some(start + 3600), "the override keeps its own time");
    let master = all.iter().find(|r| r.title == "Standup").unwrap();
    caldav_write::delete(&dav, &master.instance_key, Some(&master.etag), WriteScope::Series).await.unwrap();
    let moved = all.iter().find(|r| r.title == "Dentist (moved)").unwrap();
    caldav_write::delete(&dav, &moved.instance_key, Some(&moved.etag), WriteScope::This).await.unwrap();
    let left: Vec<String> = rows().await.into_iter().map(|r| r.title).collect();
    assert_eq!(left, ["Invitation"]);
}
