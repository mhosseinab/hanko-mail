//! Graph's `patternedRecurrence` for the writes: a preset from a start date, and a series'
//! pattern moved to another day.

use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};

use crate::calendar::model::Repeat;

const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// A preset as Graph's `patternedRecurrence` from `start` in `zone`; null for no repeat. A
/// series' own range (its end, its zone) is kept when there is one.
pub(super) fn recurrence(preset: Repeat, start: NaiveDate, zone: &str, range: &Value) -> Value {
    let weekly = |days: &[&str]| json!({ "type": "weekly", "interval": 1, "daysOfWeek": days, "firstDayOfWeek": "sunday" });
    let pattern = match preset {
        Repeat::None => return Value::Null,
        Repeat::Daily => json!({ "type": "daily", "interval": 1 }),
        Repeat::Weekdays => weekly(&DAYS[..5]),
        Repeat::Weekly => weekly(&[DAYS[start.weekday().num_days_from_monday() as usize]]),
        Repeat::Monthly => json!({ "type": "absoluteMonthly", "interval": 1, "dayOfMonth": start.day() }),
        Repeat::Yearly => json!({ "type": "absoluteYearly", "interval": 1, "dayOfMonth": start.day(), "month": start.month() }),
    };
    let mut range = if range.is_object() { range.clone() } else { json!({ "type": "noEnd" }) };
    range["startDate"] = start.format("%Y-%m-%d").to_string().into();
    if !range["recurrenceTimeZone"].is_string() {
        range["recurrenceTimeZone"] = zone.into();
    }
    json!({ "pattern": pattern, "range": range })
}

/// The series' pattern moved by `days`: its start, a single weekday, and the day of the month.
/// Several weekdays (Monday to Friday) stay as they are.
pub(super) fn shifted(recurrence: &Value, start: NaiveDate, days: i64) -> Value {
    let mut recurrence = recurrence.clone();
    recurrence["range"]["startDate"] = start.format("%Y-%m-%d").to_string().into();
    let pattern = &mut recurrence["pattern"];
    match pattern["type"].as_str() {
        Some("absoluteMonthly") => pattern["dayOfMonth"] = start.day().into(),
        Some("absoluteYearly") => {
            pattern["dayOfMonth"] = start.day().into();
            pattern["month"] = start.month().into();
        }
        _ => {}
    }
    if let Some([weekday]) = pattern["daysOfWeek"].as_array_mut().map(Vec::as_mut_slice) {
        if let Some(index) = weekday.as_str().and_then(|w| DAYS.iter().position(|d| d.eq_ignore_ascii_case(w))) {
            *weekday = DAYS[(index as i64 + days).rem_euclid(7) as usize].into();
        }
    }
    recurrence
}
