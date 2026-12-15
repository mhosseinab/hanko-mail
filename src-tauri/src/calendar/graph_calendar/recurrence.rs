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

/// The series' pattern moved by `days`: its start, a single weekday, the day of the month, and
/// which week of the month. Several weekdays (Monday to Friday) stay as they are.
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
        Some(kind @ ("relativeMonthly" | "relativeYearly")) => {
            if kind == "relativeYearly" {
                pattern["month"] = start.month().into();
            }
            pattern["index"] = week_of_month(start, pattern["index"] == "last").into();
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

/// Which of the month's weekdays like it `day` is: first to fourth, or the fifth as "last". One
/// in the month's last seven days stays "last" when it was.
fn week_of_month(day: NaiveDate, was_last: bool) -> &'static str {
    let in_last_week = day.checked_add_days(chrono::Days::new(7)).is_some_and(|next| next.month() != day.month());
    match (day.day() - 1) / 7 {
        _ if was_last && in_last_week => "last",
        0 => "first",
        1 => "second",
        2 => "third",
        3 => "fourth",
        _ => "last",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative(kind: &str, index: &str, day: &str, extra: Value) -> Value {
        let mut pattern = json!({ "type": kind, "interval": 1, "daysOfWeek": [day], "index": index, "firstDayOfWeek": "sunday" });
        pattern.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        json!({ "pattern": pattern, "range": { "type": "noEnd", "startDate": "2026-12-03", "recurrenceTimeZone": "Europe/Berlin" } })
    }

    #[test]
    fn a_relative_pattern_moved_to_another_week_names_its_new_week() {
        let date = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap();
        // The first Thursday of December 2026 (the 3rd), moved by 7, 8 and 22 days.
        let first = relative("relativeMonthly", "first", "thursday", json!({}));
        let cases = [("2026-12-10", 7, "second", "thursday"), ("2026-12-11", 8, "second", "friday"), ("2026-12-25", 22, "fourth", "friday")];
        for (to, days, index, day) in cases {
            let moved = shifted(&first, date(to), days);
            assert_eq!((&moved["pattern"]["index"], &moved["pattern"]["daysOfWeek"]), (&json!(index), &json!([day])), "{to}");
            assert_eq!(moved["range"]["startDate"], to);
        }
        // A day in the last seven of the month that was "last" stays "last"; else it is the fourth.
        let last = relative("relativeMonthly", "last", "thursday", json!({}));
        assert_eq!(shifted(&last, date("2026-12-30"), -1)["pattern"]["index"], "last");
        assert_eq!(shifted(&last, date("2026-12-24"), -7)["pattern"]["index"], "fourth");
        assert_eq!(shifted(&first, date("2026-12-24"), 21)["pattern"]["index"], "fourth");
        // Yearly: the month follows the move too.
        let yearly = relative("relativeYearly", "first", "thursday", json!({ "month": 12 }));
        let moved = shifted(&yearly, date("2027-01-07"), 35);
        assert_eq!((&moved["pattern"]["index"], &moved["pattern"]["month"]), (&json!("first"), &json!(1)));
    }
}
