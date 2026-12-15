//! Calendar shapes shared with the interface, and with the cache (`Target`). Field names are
//! camelCase in JSON.

use serde::{Deserialize, Serialize};

/// A calendar of an account, as the calendar list shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct CalendarInfo {
    pub id: i64,
    pub account_id: i64,
    pub name: String,
    /// An index (0 to 5) into the interface's six calendar colour tokens.
    pub color: u8,
    pub read_only: bool,
    /// Its events appear in the views.
    pub shown: bool,
    /// Events in it can have attendees.
    pub can_invite: bool,
}

/// An answer to an invitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "kebab-case")]
pub enum EventResponse {
    Accepted,
    Tentative,
    Declined,
    NeedsAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Attendee {
    pub address: String,
    pub name: String,
    pub response: EventResponse,
    pub organizer: bool,
}

/// One instance of an event. A timed instance has `start_utc` and `end_utc` (Unix seconds);
/// an all-day one has `start_date` and `end_date` (YYYY-MM-DD, the end exclusive).
/// All-day rows from list ranges come widened by one day on each side, and the interface must drop those outside its local days; all-day `end_date` is exclusive.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub id: i64,
    pub calendar_id: i64,
    /// The same for every instance of a repeating event.
    pub series_id: Option<String>,
    pub title: String,
    pub location: String,
    pub description: String,
    pub description_is_html: bool,
    pub start_utc: Option<i64>,
    pub end_utc: Option<i64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    /// The event's IANA time zone, when the provider gives one.
    pub zone: Option<String>,
    #[cfg_attr(test, ts(type = "\"confirmed\" | \"tentative\" | \"cancelled\""))]
    pub status: String,
    pub busy: bool,
    pub private: bool,
    pub organizer: String,
    /// The user's answer, when the event is an invitation.
    pub my_response: Option<EventResponse>,
    pub video_url: Option<String>,
    pub reminder_minutes: Option<i64>,
    /// Filled when one event is read; empty in a list of events.
    pub attendees: Vec<Attendee>,
}

/// Where an account's calendar comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "lowercase")]
pub enum CalendarSource {
    Google,
    Microsoft,
    Caldav,
}

/// An account with Calendar switched on, and how its calendar last synced.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct CalendarAccount {
    pub account_id: i64,
    pub source: CalendarSource,
    /// The CalDAV calendar home URL; none for Google and Microsoft.
    pub server: Option<String>,
    /// Unix seconds of the last complete refresh.
    pub last_synced: Option<i64>,
    pub error: Option<String>,
    /// The provider no longer accepts the calendar's sign-in: the user reconnects it.
    pub reconnect: bool,
    pub reminders: bool,
}

/// How a new or changed event repeats, counted from its start: every day, every weekday (Monday to
/// Friday), every week on the start's weekday, every month on the start's date, or every year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    None,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    Yearly,
}

/// Who sees an event's details: as the calendar's default, everyone who sees the calendar, or
/// only its owners (others see only that the time is taken).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Default,
    Public,
    Private,
}

/// What a change to a repeating event reaches: this instance only, or the whole series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "lowercase")]
pub enum WriteScope {
    This,
    Series,
}

/// Someone invited to a new or changed event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Guest {
    pub address: String,
    pub name: String,
}

/// A new event, or the new state of one, as the event dialog sends it. A timed event has
/// `start_utc` and `end_utc` (Unix seconds); an all-day one has `start_date` and `end_date`
/// (YYYY-MM-DD, the end exclusive, as on the wire: the interface shows it inclusive).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct EventDraft {
    pub calendar_id: i64,
    /// May be empty: the event is then shown as "(No title)", as Google does.
    pub title: String,
    pub start_utc: Option<i64>,
    pub end_utc: Option<i64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    /// The IANA time zone the times were chosen in.
    pub zone: String,
    /// None keeps the rule a repeating event has (its edit, where the rule is not known); a new
    /// event with none does not repeat.
    pub repeat: Option<Repeat>,
    pub guests: Vec<Guest>,
    /// None keeps what the event has (an edit that leaves it alone); a new event: false.
    pub guests_can_invite: Option<bool>,
    /// An https link to a video call, or empty.
    pub video_url: String,
    pub location: String,
    /// None keeps the event's reminder (a new event: the calendar's default); otherwise none or
    /// minutes before the start. On the wire "none", a number or null.
    #[cfg_attr(test, ts(type = "number | \"none\" | null"))]
    pub reminder_minutes: Option<Reminder>,
    /// Plain text; none keeps the event's description as it is (an edit that leaves a formatted
    /// description alone, which the dialog cannot show).
    pub description: Option<String>,
    /// None keeps what the event has; a new event: the calendar's default.
    pub visibility: Option<Visibility>,
    pub busy: bool,
}

/// A new or changed event's reminder: none, or minutes before the start. On the wire, the
/// string "none" or a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "ReminderWire", into = "ReminderWire")]
pub enum Reminder {
    None,
    Minutes(i64),
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum ReminderWire {
    Minutes(i64),
    Word(NoReminder),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum NoReminder {
    None,
}

impl From<ReminderWire> for Reminder {
    fn from(wire: ReminderWire) -> Reminder {
        match wire {
            ReminderWire::Minutes(minutes) => Reminder::Minutes(minutes),
            ReminderWire::Word(NoReminder::None) => Reminder::None,
        }
    }
}

impl From<Reminder> for ReminderWire {
    fn from(reminder: Reminder) -> ReminderWire {
        match reminder {
            Reminder::Minutes(minutes) => ReminderWire::Minutes(minutes),
            Reminder::None => ReminderWire::Word(NoReminder::None),
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reminder_is_none_a_number_or_null_on_the_wire() {
        let read = |json: &str| serde_json::from_str::<Option<Reminder>>(json).unwrap();
        assert_eq!(read("\"none\""), Some(Reminder::None));
        assert_eq!(read("10"), Some(Reminder::Minutes(10)));
        assert_eq!(read("0"), Some(Reminder::Minutes(0)));
        assert_eq!(read("null"), None);
        for value in [Some(Reminder::None), Some(Reminder::Minutes(10)), None] {
            assert_eq!(read(&serde_json::to_string(&value).unwrap()), value);
        }
        assert_eq!(serde_json::to_string(&Some(Reminder::None)).unwrap(), "\"none\"");
        assert_eq!(serde_json::to_string(&Some(Reminder::Minutes(10))).unwrap(), "10");
        assert!(serde_json::from_str::<Option<Reminder>>("\"soon\"").is_err());
        // In a draft: null keeps what the event has, as for the guests' right and the visibility.
        let draft = r#"{ "calendarId": 1, "title": "", "startUtc": 0, "endUtc": 60, "startDate": null, "endDate": null,
            "zone": "Europe/Berlin", "repeat": null, "guests": [], "guestsCanInvite": null, "videoUrl": "", "location": "",
            "reminderMinutes": null, "description": null, "visibility": null, "busy": true }"#;
        let draft: EventDraft = serde_json::from_str(draft).unwrap();
        assert_eq!((draft.guests_can_invite, draft.visibility, draft.reminder_minutes), (None, None, None));
    }
}
