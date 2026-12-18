//! Calendars and the instances of their events, kept for a window of time.

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::calendar::model::Target;
use crate::error::{Error, Result};
use crate::model::*;

/// A calendar as the provider lists it.
#[derive(Debug, Clone)]
pub struct CalendarRow {
    pub remote_id: String,
    pub name: String,
    /// An index (0 to 5) into the interface's calendar colour tokens.
    pub color: u8,
    pub read_only: bool,
    pub can_invite: bool,
}

/// One instance of an event as the provider gives it, ready to store.
#[derive(Debug, Clone)]
pub struct EventRow {
    pub remote_id: String,
    /// Tells the instances of one repeating event apart; unique in its calendar.
    pub instance_key: String,
    pub series_id: Option<String>,
    pub title: String,
    pub location: String,
    pub description: String,
    pub description_is_html: bool,
    pub start_utc: Option<i64>,
    pub end_utc: Option<i64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub zone: Option<String>,
    /// "confirmed", "tentative" or "cancelled".
    pub status: String,
    pub busy: bool,
    pub private: bool,
    pub organizer: String,
    pub my_response: Option<EventResponse>,
    pub video_url: Option<String>,
    pub reminder_minutes: Option<i64>,
    pub etag: String,
    pub attendees: Vec<Attendee>,
}

fn response_text(response: EventResponse) -> &'static str {
    match response {
        EventResponse::Accepted => "accepted",
        EventResponse::Tentative => "tentative",
        EventResponse::Declined => "declined",
        EventResponse::NeedsAction => "needs-action",
    }
}

fn response_from(text: &str) -> EventResponse {
    match text {
        "accepted" => EventResponse::Accepted,
        "tentative" => EventResponse::Tentative,
        "declined" => EventResponse::Declined,
        _ => EventResponse::NeedsAction,
    }
}

/// Store an account's calendars, keeping whether each is shown, and remove those no longer
/// listed. Returns their ids, in the order given.
pub fn upsert_calendars(conn: &mut Connection, account_id: i64, list: &[CalendarRow]) -> Result<Vec<i64>> {
    let tx = conn.transaction()?;
    let mut ids = Vec::with_capacity(list.len());
    for c in list {
        tx.execute(
            "INSERT INTO calendars (account_id, remote_id, name, color, read_only, can_invite)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (account_id, remote_id) DO UPDATE SET
               name = excluded.name, color = excluded.color, read_only = excluded.read_only,
               can_invite = excluded.can_invite",
            params![account_id, c.remote_id, c.name, c.color, c.read_only, c.can_invite],
        )?;
        ids.push(tx.query_row(
            "SELECT id FROM calendars WHERE account_id = ?1 AND remote_id = ?2",
            params![account_id, c.remote_id],
            |r| r.get(0),
        )?);
    }
    let keep = serde_json::to_string(&ids)?;
    tx.execute(
        "DELETE FROM calendars WHERE account_id = ?1 AND id NOT IN (SELECT value FROM json_each(?2))",
        params![account_id, keep],
    )?;
    tx.commit()?;
    Ok(ids)
}

/// Every calendar, by account order and then name.
pub fn calendars(conn: &Connection) -> Result<Vec<CalendarInfo>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.account_id, c.name, c.color, c.read_only, c.shown, c.can_invite
         FROM calendars c JOIN accounts a ON a.id = c.account_id
         ORDER BY a.position, a.id, c.name COLLATE NOCASE, c.id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CalendarInfo {
            id: r.get(0)?,
            account_id: r.get(1)?,
            name: r.get(2)?,
            color: r.get(3)?,
            read_only: r.get(4)?,
            shown: r.get(5)?,
            can_invite: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// An account's calendars as stored, hidden ones too: id, the provider's id and the change
/// marker of the last listing.
pub fn account_calendars(conn: &Connection, account_id: i64) -> Result<Vec<(i64, String, Option<String>)>> {
    let mut stmt = conn.prepare("SELECT id, remote_id, change_marker FROM calendars WHERE account_id = ?1 ORDER BY id")?;
    let rows = stmt.query_map([account_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Whether `calendar_id` is still the account's calendar `remote_id`: ids are reused once a
/// calendar is removed.
pub fn calendar_of(conn: &Connection, calendar_id: i64, account_id: i64, remote_id: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM calendars WHERE id = ?1 AND account_id = ?2 AND remote_id = ?3",
            params![calendar_id, account_id, remote_id],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Keep the marker the provider gave with a calendar's listing; none makes the next refresh
/// read the calendar in full.
pub fn set_change_marker(conn: &Connection, calendar_id: i64, marker: Option<&str>) -> Result<()> {
    conn.execute("UPDATE calendars SET change_marker = ?2 WHERE id = ?1", params![calendar_id, marker])?;
    Ok(())
}

/// Remove the account's instances that ended before `from_utc` (a UTC midnight): timed ones by
/// their end, all-day ones by their exclusive end date. Returns how many went.
pub fn prune_before(conn: &Connection, account_id: i64, from_utc: i64) -> Result<usize> {
    Ok(conn.execute(
        "DELETE FROM events AS e WHERE e.calendar_id IN (SELECT id FROM calendars WHERE account_id = ?1)
         AND ((e.end_utc <= ?2 AND e.start_utc < ?2) OR e.end_date <= date(?2, 'unixepoch'))",
        params![account_id, from_utc],
    )?)
}

pub fn set_shown(conn: &Connection, calendar_id: i64, shown: bool) -> Result<()> {
    conn.execute("UPDATE calendars SET shown = ?2 WHERE id = ?1", params![calendar_id, shown])?;
    Ok(())
}

/// Instances overlapping [?2, ?3): timed ones by instant, all-day ones by their UTC dates.
/// An instance that lasts no time overlaps when its start falls inside.
const IN_WINDOW: &str = "((e.start_utc < ?3 AND (e.end_utc > ?2 OR (e.end_utc = e.start_utc AND e.start_utc >= ?2)))
    OR (e.start_date < date(?3, 'unixepoch') AND e.end_date > date(?2, 'unixepoch')))";

/// Replace a calendar's instances that overlap [from_utc, to_utc) with `rows`, in one
/// transaction. Instances outside the window stay; an instance that is kept keeps its id. One
/// that cannot be stored (`storable`) is left out, as if the provider had not listed it.
pub fn replace_window(conn: &mut Connection, calendar_id: i64, from_utc: i64, to_utc: i64, rows: &[EventRow]) -> Result<()> {
    let tx = conn.transaction()?;
    let rows: Vec<&EventRow> = rows.iter().filter(|e| storable(e)).collect();
    let keys = serde_json::to_string(&rows.iter().map(|e| &e.instance_key).collect::<Vec<_>>())?;
    tx.execute(
        &format!(
            "DELETE FROM events AS e WHERE e.calendar_id = ?1 AND {IN_WINDOW}
             AND e.instance_key NOT IN (SELECT value FROM json_each(?4))"
        ),
        params![calendar_id, from_utc, to_utc, keys],
    )?;
    for e in rows {
        let id = upsert_event(&tx, calendar_id, e)?;
        tx.execute("DELETE FROM attendees WHERE event_id = ?1", [id])?;
        for a in &e.attendees {
            tx.execute(
                "INSERT INTO attendees (event_id, address, name, response, organizer) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, a.address, a.name, response_text(a.response), a.organizer],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Whether an instance ends no earlier than it starts, its dates (all-day) written YYYY-MM-DD.
/// The schema does not check this (its migrations are not changed); the window's queries need it.
fn storable(e: &EventRow) -> bool {
    let date = |d: &str| d.len() == 10 && chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok();
    match (e.start_utc, e.end_utc, e.start_date.as_deref(), e.end_date.as_deref()) {
        (Some(start), Some(end), None, None) => end >= start,
        (None, None, Some(start), Some(end)) => date(start) && date(end) && end >= start,
        // Both forms or neither: the schema refuses it.
        _ => true,
    }
}

fn upsert_event(conn: &Connection, calendar_id: i64, e: &EventRow) -> Result<i64> {
    conn.execute(
        "INSERT INTO events (calendar_id, remote_id, instance_key, series_id, title, location,
           description, description_is_html, start_utc, end_utc, start_date, end_date, zone, status,
           busy, private, organizer, my_response, video_url, reminder_minutes, etag)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
         ON CONFLICT (calendar_id, instance_key) DO UPDATE SET
           remote_id = excluded.remote_id, series_id = excluded.series_id, title = excluded.title,
           location = excluded.location, description = excluded.description,
           description_is_html = excluded.description_is_html, start_utc = excluded.start_utc,
           end_utc = excluded.end_utc, start_date = excluded.start_date, end_date = excluded.end_date,
           zone = excluded.zone, status = excluded.status, busy = excluded.busy,
           private = excluded.private, organizer = excluded.organizer,
           my_response = excluded.my_response, video_url = excluded.video_url,
           reminder_minutes = excluded.reminder_minutes, etag = excluded.etag",
        params![
            calendar_id, e.remote_id, e.instance_key, e.series_id, e.title, e.location,
            e.description, e.description_is_html, e.start_utc, e.end_utc, e.start_date, e.end_date,
            e.zone, e.status, e.busy, e.private, e.organizer, e.my_response.map(response_text),
            e.video_url, e.reminder_minutes, e.etag
        ],
    )?;
    Ok(conn.query_row(
        "SELECT id FROM events WHERE calendar_id = ?1 AND instance_key = ?2",
        params![calendar_id, e.instance_key],
        |r| r.get(0),
    )?)
}

const EVENT: &str = "SELECT e.id, e.calendar_id, e.series_id, e.title, e.location, e.description,
    e.description_is_html, e.start_utc, e.end_utc, e.start_date, e.end_date, e.zone, e.status,
    e.busy, e.private, e.organizer, e.my_response, e.video_url, e.reminder_minutes
    FROM events e";

fn event_row(r: &Row) -> rusqlite::Result<CalendarEvent> {
    Ok(CalendarEvent {
        id: r.get(0)?,
        calendar_id: r.get(1)?,
        series_id: r.get(2)?,
        title: r.get(3)?,
        location: r.get(4)?,
        description: r.get(5)?,
        description_is_html: r.get(6)?,
        start_utc: r.get(7)?,
        end_utc: r.get(8)?,
        start_date: r.get(9)?,
        end_date: r.get(10)?,
        zone: r.get(11)?,
        status: r.get(12)?,
        busy: r.get(13)?,
        private: r.get(14)?,
        organizer: r.get(15)?,
        my_response: r.get::<_, Option<String>>(16)?.map(|t| response_from(&t)),
        video_url: r.get(17)?,
        reminder_minutes: r.get(18)?,
        attendees: Vec::new(),
    })
}

/// The instances of shown calendars that overlap [from_utc, to_utc), by start, without
/// attendees. All-day instances match by date: the engine does not know the viewer's time
/// zone, so the range's UTC dates are widened by a day on each side, and the interface keeps
/// the days it shows.
pub fn events_between(conn: &Connection, from_utc: i64, to_utc: i64) -> Result<Vec<CalendarEvent>> {
    let sql = format!(
        "{EVENT} JOIN calendars c ON c.id = e.calendar_id
         WHERE c.shown = 1 AND ((e.start_utc < ?2 AND (e.end_utc > ?1 OR (e.end_utc = e.start_utc AND e.start_utc >= ?1)))
           OR (e.start_date < date(?2, 'unixepoch', '+1 day') AND e.end_date > date(?1, 'unixepoch', '-1 day')))
         ORDER BY coalesce(e.start_utc, CAST(strftime('%s', e.start_date) AS INTEGER)), e.start_date IS NULL, e.id"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![from_utc, to_utc], event_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// One instance with its attendees, organizer first.
pub fn event(conn: &Connection, id: i64) -> Result<Option<CalendarEvent>> {
    let found = conn.query_row(&format!("{EVENT} WHERE e.id = ?1"), [id], event_row).optional()?;
    let Some(mut event) = found else { return Ok(None) };
    let mut stmt = conn.prepare(
        "SELECT address, name, response, organizer FROM attendees WHERE event_id = ?1
         ORDER BY organizer DESC, rowid",
    )?;
    let rows = stmt.query_map([id], |r| {
        Ok(Attendee {
            address: r.get(0)?,
            name: r.get(1)?,
            response: response_from(&r.get::<_, String>(2)?),
            organizer: r.get(3)?,
        })
    })?;
    event.attendees = rows.collect::<rusqlite::Result<_>>()?;
    Ok(Some(event))
}

/// Record the account's answer to an invitation in the cache: the event's own answer and the
/// account's row among its guests. Refused for a read-only calendar, an event the account was
/// not invited to, an event no longer cached, and anything but Yes, Maybe or No.
pub fn respond(conn: &mut Connection, event_id: i64, response: EventResponse) -> Result<()> {
    if response == EventResponse::NeedsAction {
        return Err(Error("Answer Yes, Maybe or No.".into()));
    }
    let found = conn
        .query_row(
            "SELECT c.read_only, e.my_response IS NOT NULL, a.address FROM events e
             JOIN calendars c ON c.id = e.calendar_id JOIN accounts a ON a.id = c.account_id
             WHERE e.id = ?1",
            [event_id],
            |r| Ok((r.get::<_, bool>(0)?, r.get::<_, bool>(1)?, r.get::<_, String>(2)?)),
        )
        .optional()?;
    let Some((read_only, invited, address)) = found else {
        return Err(Error("This event is no longer in the calendar.".into()));
    };
    if read_only {
        return Err(Error("This calendar is read-only.".into()));
    }
    if !invited {
        return Err(Error("You are not a guest of this event.".into()));
    }
    let tx = conn.transaction()?;
    tx.execute("UPDATE events SET my_response = ?2 WHERE id = ?1", params![event_id, response_text(response)])?;
    tx.execute(
        "UPDATE attendees SET response = ?2 WHERE event_id = ?1 AND lower(address) = lower(?3)",
        params![event_id, response_text(response), address],
    )?;
    tx.commit()?;
    Ok(())
}

/// A cached instance as a write to its provider needs it: its account, where the account's
/// calendars come from (none while Calendar is off for it), the provider's ids and version, its
/// calendar's rights, and its cache key and times as cached (CalDAV names the object and the
/// instance by the key, and tells a move by the times).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EventTarget {
    pub account_id: i64,
    pub calendar_id: i64,
    pub source: Option<CalendarSource>,
    pub target: Target,
    pub read_only: bool,
    pub can_invite: bool,
    pub key: String,
    pub start_utc: Option<i64>,
    pub end_utc: Option<i64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// The write target of the cached instance `id`; none when it is no longer cached.
pub(crate) fn event_target(conn: &Connection, id: i64) -> Result<Option<EventTarget>> {
    let found = conn
        .query_row(
            "SELECT c.account_id, c.id, c.remote_id, e.remote_id, e.series_id, e.etag, c.read_only, c.can_invite,
               e.instance_key, e.start_utc, e.end_utc, e.start_date, e.end_date
             FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE e.id = ?1",
            [id],
            |r| {
                let target = Target {
                    calendar_remote: r.get(2)?,
                    remote_id: r.get(3)?,
                    series_id: r.get(4)?,
                    etag: r.get::<_, String>(5).map(|e| Some(e).filter(|e| !e.is_empty()))?,
                };
                Ok(EventTarget {
                    account_id: r.get(0)?,
                    calendar_id: r.get(1)?,
                    source: None,
                    target,
                    read_only: r.get(6)?,
                    can_invite: r.get(7)?,
                    key: r.get(8)?,
                    start_utc: r.get(9)?,
                    end_utc: r.get(10)?,
                    start_date: r.get(11)?,
                    end_date: r.get(12)?,
                })
            },
        )
        .optional()?;
    let Some(mut found) = found else { return Ok(None) };
    found.source = super::calendar_account(conn, found.account_id)?.map(|a| a.source);
    Ok(Some(found))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;

    const DAY: i64 = 86_400;
    /// 2027-02-01 00:00 UTC.
    const FEB: i64 = 1_801_440_000;

    fn calendar(remote_id: &str, name: &str) -> CalendarRow {
        CalendarRow {
            remote_id: remote_id.into(),
            name: name.into(),
            color: 2,
            read_only: false,
            can_invite: true,
        }
    }

    fn timed(key: &str, title: &str, start: i64) -> EventRow {
        EventRow {
            remote_id: format!("r-{key}"),
            instance_key: key.into(),
            series_id: None,
            title: title.into(),
            location: String::new(),
            description: String::new(),
            description_is_html: false,
            start_utc: Some(start),
            end_utc: Some(start + 3600),
            start_date: None,
            end_date: None,
            zone: Some("Europe/Berlin".into()),
            status: "confirmed".into(),
            busy: true,
            private: false,
            organizer: "pat@example.com".into(),
            my_response: None,
            video_url: None,
            reminder_minutes: Some(10),
            etag: "e1".into(),
            attendees: vec![],
        }
    }

    fn all_day(key: &str, title: &str, start: &str, end: &str) -> EventRow {
        EventRow {
            start_utc: None,
            end_utc: None,
            start_date: Some(start.into()),
            end_date: Some(end.into()),
            zone: None,
            ..timed(key, title, 0)
        }
    }

    /// One account with one calendar; returns the connection and the calendar's id.
    fn one_calendar() -> (Connection, i64) {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'pat@example.com', 'imap')", []).unwrap();
        let ids = upsert_calendars(&mut conn, 1, &[calendar("cal-1", "Work")]).unwrap();
        (conn, ids[0])
    }

    fn titles(list: &[CalendarEvent]) -> Vec<String> {
        list.iter().map(|e| e.title.clone()).collect()
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn a_fresh_store_has_the_calendar_tables() {
        let conn = crate::store::open_in_memory().unwrap();
        assert_eq!(crate::store::schema_version(&conn).unwrap(), 20);
        for table in ["calendars", "events", "attendees"] {
            assert_eq!(count(&conn, table), 0);
        }
    }

    #[test]
    fn a_store_at_version_5_gains_the_calendar_tables_and_keeps_its_mail() {
        let path = std::env::temp_dir().join(format!("hankomail-calendar-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let key = "ab".repeat(32);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(&format!("PRAGMA key = \"x'{key}'\";")).unwrap();
            for sql in [
                include_str!("../../migrations/0001_initial.sql"),
                include_str!("../../migrations/0002_send_local_categories.sql"),
                include_str!("../../migrations/0003_index_labelled_messages.sql"),
                include_str!("../../migrations/0004_pop3.sql"),
                include_str!("../../migrations/0005_pop3_keep.sql"),
            ] {
                conn.execute_batch(sql).unwrap();
            }
            conn.execute_batch(
                "INSERT INTO accounts (id, address, kind) VALUES (1, 'pat@example.com', 'imap');
                 INSERT INTO messages (id, account_id, subject, date) VALUES (1, 1, 'Hello', 0);
                 PRAGMA user_version = 5;",
            )
            .unwrap();
        }
        let conn = crate::store::open(&path, &key).unwrap();
        assert_eq!(crate::store::schema_version(&conn).unwrap(), 20);
        assert_eq!(count(&conn, "messages"), 1);
        assert_eq!(count(&conn, "calendars"), 0);
        drop(conn);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn upserting_calendars_keeps_shown_and_drops_missing_ones() {
        let (mut conn, work) = one_calendar();
        set_shown(&conn, work, false).unwrap();
        let ids = upsert_calendars(&mut conn, 1, &[calendar("cal-1", "Office"), calendar("cal-2", "Home")]).unwrap();
        assert_eq!(ids[0], work);
        let list = calendars(&conn).unwrap();
        assert_eq!(list.len(), 2);
        let office = list.iter().find(|c| c.id == work).unwrap();
        assert_eq!((office.name.as_str(), office.shown, office.color), ("Office", false, 2));
        upsert_calendars(&mut conn, 1, &[calendar("cal-2", "Home")]).unwrap();
        let names: Vec<_> = calendars(&conn).unwrap().into_iter().map(|c| c.name).collect();
        assert_eq!(names, vec!["Home"]);
    }

    #[test]
    fn replacing_a_window_keeps_instances_outside_it() {
        let (mut conn, cal) = one_calendar();
        let rows = [
            timed("jan", "January review", FEB - 10 * DAY),
            timed("feb-old", "Old February", FEB + 3 * DAY),
            timed("feb-kept", "Standup", FEB + 4 * DAY),
            all_day("feb-day", "Offsite", "2027-02-10", "2027-02-11"),
            timed("mar", "March review", FEB + 40 * DAY),
        ];
        replace_window(&mut conn, cal, FEB - 30 * DAY, FEB + 60 * DAY, &rows).unwrap();
        let standup = events_between(&conn, FEB, FEB + 28 * DAY).unwrap();
        let standup_id = standup.iter().find(|e| e.title == "Standup").unwrap().id;

        let mut renamed = timed("feb-kept", "Daily standup", FEB + 4 * DAY);
        renamed.attendees = vec![Attendee {
            address: "sam@example.com".into(),
            name: "Sam".into(),
            response: EventResponse::Tentative,
            organizer: false,
        }];
        let new = timed("feb-new", "Planning", FEB + 5 * DAY);
        replace_window(&mut conn, cal, FEB, FEB + 28 * DAY, &[renamed, new]).unwrap();

        let all = events_between(&conn, FEB - 30 * DAY, FEB + 60 * DAY).unwrap();
        assert_eq!(titles(&all), vec!["January review", "Daily standup", "Planning", "March review"]);
        let kept = all.iter().find(|e| e.title == "Daily standup").unwrap();
        assert_eq!(kept.id, standup_id, "an instance that stays keeps its id");
        assert!(kept.attendees.is_empty(), "a list carries no attendees");
        let detail = event(&conn, standup_id).unwrap().unwrap();
        assert_eq!(detail.attendees.len(), 1);
        assert_eq!(detail.attendees[0].response, EventResponse::Tentative);
        assert_eq!(detail.zone.as_deref(), Some("Europe/Berlin"));
    }

    #[test]
    fn a_timed_and_an_all_day_instance_both_appear_in_a_range() {
        let (mut conn, cal) = one_calendar();
        let mut lunch = timed("lunch", "Lunch", FEB + 12 * 3600);
        lunch.my_response = Some(EventResponse::NeedsAction);
        let rows = [
            lunch,
            all_day("holiday", "Holiday", "2027-02-01", "2027-02-02"),
            all_day("later", "Later trip", "2027-03-10", "2027-03-12"),
        ];
        replace_window(&mut conn, cal, FEB - 30 * DAY, FEB + 60 * DAY, &rows).unwrap();
        let day = events_between(&conn, FEB, FEB + DAY).unwrap();
        assert_eq!(titles(&day), vec!["Holiday", "Lunch"]);
        assert_eq!(day[0].start_date.as_deref(), Some("2027-02-01"));
        assert_eq!(day[1].my_response, Some(EventResponse::NeedsAction));
    }

    #[test]
    fn an_instance_that_lasts_no_time_appears_and_is_removed() {
        let (mut conn, cal) = one_calendar();
        let mut reminder = timed("zero", "Deadline", FEB + 9 * 3600);
        reminder.end_utc = reminder.start_utc;
        replace_window(&mut conn, cal, FEB, FEB + DAY, &[reminder]).unwrap();
        assert_eq!(titles(&events_between(&conn, FEB, FEB + DAY).unwrap()), vec!["Deadline"]);
        assert_eq!(titles(&events_between(&conn, FEB + 9 * 3600, FEB + 10 * 3600).unwrap()), vec!["Deadline"]);
        assert!(events_between(&conn, FEB, FEB + 9 * 3600).unwrap().is_empty());
        replace_window(&mut conn, cal, FEB, FEB + DAY, &[]).unwrap();
        assert_eq!(count(&conn, "events"), 0);
    }

    #[test]
    fn a_hidden_calendars_events_are_left_out() {
        let (mut conn, cal) = one_calendar();
        replace_window(&mut conn, cal, FEB, FEB + DAY, &[timed("a", "Lunch", FEB + 3600)]).unwrap();
        set_shown(&conn, cal, false).unwrap();
        assert!(events_between(&conn, FEB, FEB + DAY).unwrap().is_empty());
        set_shown(&conn, cal, true).unwrap();
        assert_eq!(events_between(&conn, FEB, FEB + DAY).unwrap().len(), 1);
    }

    #[test]
    fn removing_the_account_removes_its_calendar_data() {
        let (mut conn, cal) = one_calendar();
        let mut lunch = timed("a", "Lunch", FEB + 3600);
        lunch.attendees = vec![Attendee {
            address: "sam@example.com".into(),
            name: String::new(),
            response: EventResponse::Accepted,
            organizer: true,
        }];
        replace_window(&mut conn, cal, FEB, FEB + DAY, &[lunch]).unwrap();
        assert_eq!(count(&conn, "attendees"), 1);
        super::super::delete_account(&conn, 1).unwrap();
        for table in ["calendars", "events", "attendees"] {
            assert_eq!(count(&conn, table), 0, "{table}");
        }
    }

    #[test]
    fn an_instance_that_ends_before_it_starts_or_has_a_malformed_date_is_not_stored() {
        let (mut conn, cal) = one_calendar();
        let backwards = EventRow { end_utc: Some(FEB + 3600), ..timed("b", "Backwards", FEB + 7200) };
        let rows = [
            timed("a", "Lunch", FEB + 3600),
            backwards,
            EventRow { end_utc: Some(FEB + 600), ..timed("z", "No length", FEB + 600) },
            all_day("d1", "Ends a day early", "2027-02-02", "2027-02-01"),
            all_day("d2", "Not a date", "2027-2-1", "2027-02-03"),
            all_day("d3", "Not a date either", "2027-02-01", "next week"),
            all_day("d4", "Holiday", "2027-02-01", "2027-02-02"),
        ];
        replace_window(&mut conn, cal, FEB - DAY, FEB + DAY, &rows).unwrap();
        let mut stored = titles(&events_between(&conn, FEB - DAY, FEB + DAY).unwrap());
        stored.sort();
        assert_eq!(stored, ["Holiday", "Lunch", "No length"]);
        // A copy stored before goes, as if the provider no longer listed it.
        replace_window(&mut conn, cal, FEB - DAY, FEB + DAY, &[EventRow { end_utc: Some(FEB), ..timed("a", "Lunch", FEB + 3600) }]).unwrap();
        assert!(events_between(&conn, FEB - DAY, FEB + DAY).unwrap().is_empty());
    }

    #[test]
    fn an_event_with_both_time_forms_or_neither_is_refused() {
        let (conn, cal) = one_calendar();
        let insert = |start_utc: Option<i64>, start_date: Option<&str>| {
            conn.execute(
                "INSERT INTO events (calendar_id, remote_id, instance_key, start_utc, end_utc, start_date, end_date)
                 VALUES (?1, 'r', ?2, ?3, ?3, ?4, ?4)",
                params![cal, format!("{start_utc:?}{start_date:?}"), start_utc, start_date],
            )
        };
        assert!(insert(Some(FEB), Some("2027-02-01")).is_err());
        assert!(insert(None, None).is_err());
        assert!(insert(Some(FEB), None).is_ok());
        assert!(insert(None, Some("2027-02-01")).is_ok());
    }

    #[test]
    fn calendar_of_needs_the_same_account() {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, address, kind) VALUES (1, 'pat@example.com', 'imap');
             INSERT INTO accounts (id, address, kind) VALUES (2, 'kim@example.com', 'imap');",
        )
        .unwrap();
        let id = upsert_calendars(&mut conn, 2, &[calendar("shared-id", "Kim's")]).unwrap()[0];
        assert!(calendar_of(&conn, id, 2, "shared-id").unwrap());
        assert!(!calendar_of(&conn, id, 1, "shared-id").unwrap(), "the same provider id under another account");
        assert!(!calendar_of(&conn, id, 2, "other-id").unwrap());
    }

    #[test]
    fn event_target_names_the_instance_at_its_provider() {
        let mut conn = crate::store::open_in_memory().unwrap();
        conn.execute("INSERT INTO accounts (id, address, kind) VALUES (1, 'pat@example.com', 'gmail')", []).unwrap();
        let mut row = timed("k1", "Standup", FEB);
        row.series_id = Some("series-1".into());
        let cal = upsert_calendars(&mut conn, 1, &[CalendarRow { read_only: true, can_invite: false, ..calendar("cal-1", "Home") }]).unwrap()[0];
        replace_window(&mut conn, cal, FEB - DAY, FEB + DAY, &[row, EventRow { etag: String::new(), ..timed("k2", "Lunch", FEB + 3600) }]).unwrap();
        let ids: Vec<i64> = conn.prepare("SELECT id FROM events ORDER BY instance_key").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        let found = event_target(&conn, ids[0]).unwrap().unwrap();
        let target = Target { calendar_remote: "cal-1".into(), remote_id: "r-k1".into(), series_id: Some("series-1".into()), etag: Some("e1".into()) };
        assert_eq!((found.account_id, found.calendar_id, found.source, &found.target), (1, cal, None, &target));
        assert_eq!((found.read_only, found.can_invite, found.key.as_str(), found.start_utc, found.end_utc), (true, false, "k1", Some(FEB), Some(FEB + 3600)));
        assert_eq!(event_target(&conn, ids[1]).unwrap().unwrap().target.etag, None, "no version known");
        super::super::enable_calendar(&conn, 1, CalendarSource::Google, None).unwrap();
        assert_eq!(event_target(&conn, ids[0]).unwrap().unwrap().source, Some(CalendarSource::Google));
        assert!(event_target(&conn, ids[1] + 100).unwrap().is_none());
    }

    fn stored_keys(conn: &Connection) -> Vec<String> {
        let mut stmt = conn.prepare("SELECT instance_key FROM events ORDER BY instance_key").unwrap();
        stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
    }

    #[test]
    fn a_refresh_replaces_instances_that_overlap_its_edges_and_keeps_those_that_only_touch_them() {
        let (mut conn, cal) = one_calendar();
        let (from, to) = (FEB, FEB + DAY);
        let rows = [
            EventRow { end_utc: Some(from + 3600), ..timed("starts-before", "Overnight", from - 3600) },
            EventRow { end_utc: Some(to + 3600), ..timed("crosses-end", "Late", to - 3600) },
            EventRow { end_utc: Some(to + DAY), ..timed("spans", "Conference", from - DAY) },
            all_day("day-before-to", "Trip", "2027-01-31", "2027-02-02"),
            EventRow { end_utc: Some(from), ..timed("ends-at-from", "Evening", from - 3600) },
            timed("starts-at-to", "Breakfast", to),
            all_day("day-ends-at-from", "Holiday", "2027-01-31", "2027-02-01"),
            all_day("day-starts-at-to", "Day off", "2027-02-02", "2027-02-03"),
        ];
        replace_window(&mut conn, cal, from - 2 * DAY, to + 2 * DAY, &rows).unwrap();
        assert_eq!(stored_keys(&conn).len(), rows.len());
        replace_window(&mut conn, cal, from, to, &[]).unwrap();
        assert_eq!(stored_keys(&conn), ["day-ends-at-from", "day-starts-at-to", "ends-at-from", "starts-at-to"]);
    }

    #[test]
    fn a_second_refresh_replaces_an_instances_attendees() {
        let (mut conn, cal) = one_calendar();
        let guest = |address: &str, response| Attendee { address: address.into(), name: String::new(), response, organizer: false };
        let mut lunch = timed("a", "Lunch", FEB + 3600);
        lunch.attendees = vec![guest("sam@example.com", EventResponse::NeedsAction), guest("kim@example.com", EventResponse::Accepted)];
        replace_window(&mut conn, cal, FEB, FEB + DAY, &[lunch.clone()]).unwrap();
        lunch.attendees = vec![guest("sam@example.com", EventResponse::Declined)];
        replace_window(&mut conn, cal, FEB, FEB + DAY, &[lunch]).unwrap();
        let id: i64 = conn.query_row("SELECT id FROM events", [], |r| r.get(0)).unwrap();
        let attendees = event(&conn, id).unwrap().unwrap().attendees;
        assert_eq!(attendees.len(), 1);
        assert_eq!((attendees[0].address.as_str(), attendees[0].response), ("sam@example.com", EventResponse::Declined));
        assert_eq!(count(&conn, "attendees"), 1);
    }
}
