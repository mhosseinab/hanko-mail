//! The three ways a change reaches a CalDAV object: one instance of a series (an override),
//! the whole series (its master), or a single event.

use std::collections::HashSet;

use reqwest::Url;

use super::object::{spans, Component, Line};
use super::zone::{self, shifted, when, zone_of, When};
use super::{patch, unreadable, UNREADABLE_INSTANCE, UNREADABLE_ZONE};
use crate::calendar::model::{EventDraft, Guest};
use crate::calendar::remote::local_time;
use crate::error::{Error, Result};
use crate::ical::{Time, VEvent};

/// The series' master: the VEVENT without a RECURRENCE-ID.
pub(super) fn master<'a>(found: &'a [((usize, usize), Component, VEvent)], url: &Url) -> Result<&'a ((usize, usize), Component, VEvent)> {
    found.iter().find(|(_, _, e)| e.recurrence_id.is_none()).ok_or_else(|| unreadable(url))
}

/// The override of the instance at `id`, if the object has one. Refused when an override's
/// RECURRENCE-ID is in a zone HankoMail cannot read and could be this instance (R-38).
pub(super) fn override_of(found: &[((usize, usize), Component, VEvent)], id: When) -> Result<Option<&((usize, usize), Component, VEvent)>> {
    let unplaced = found.iter().filter_map(|(_, _, e)| e.recurrence_id.as_ref().filter(|r| !patch::placed(r)));
    if unplaced.map(when).any(|r| could_be(r, id)) {
        return Err(Error(UNREADABLE_INSTANCE.into()));
    }
    Ok(found.iter().find(|(_, _, e)| e.recurrence_id.as_ref().map(when) == Some(id)))
}

/// Whether a RECURRENCE-ID HankoMail cannot place, read as UTC, could name the instance at `id`:
/// a zone's offset is at most 14 hours, so it lies within 14 hours of a timed instance, or
/// within a day of an all-day one's date.
fn could_be(unplaced: When, id: When) -> bool {
    const LIMIT: i64 = 14 * 60 * 60;
    match (unplaced, id) {
        (When::At(at), When::At(instance)) => (at - instance).abs() <= LIMIT,
        (When::At(at), When::Day(day)) => {
            chrono::DateTime::from_timestamp(at, 0).is_some_and(|t| (t.date_naive() - day).num_days().abs() <= 1)
        }
        // A date is always placed; compared as it is.
        (When::Day(date), _) => id == When::Day(date),
    }
}

/// Puts `event` in the place of the lines at `span`.
fn replace(lines: &mut Vec<Line>, (b, e): (usize, usize), event: Component) {
    lines.splice(b..=e, event.lines);
}

/// A zone the change wrote times in that the object did not use before, and from when.
pub(super) type NewZone = Option<(String, i64)>;

/// The instance's start and end as the app showed them, and as the draft wants them.
#[derive(Clone, Copy)]
pub(super) struct Times {
    pub(super) seen: (When, When),
    pub(super) new: (When, When),
}

impl Times {
    /// The times seen and wanted. The form shows minutes of wall time in the draft's `zone`, so
    /// a time that differs only in its seconds, or only as the two instants of a wall time the
    /// clocks repeat when they go back, is no move: it counts as the time seen.
    pub(super) fn new(seen: (When, When), new: (When, When), zone: &str) -> Times {
        let minute = |at: i64| local_time(at, zone).map(|t| t.and_utc().timestamp().div_euclid(60));
        let same = |a: When, b: When| match (a, b) {
            (When::At(a), When::At(b)) => a.div_euclid(60) == b.div_euclid(60) || minute(a).is_some_and(|m| Some(m) == minute(b)),
            _ => a == b,
        };
        let pick = |seen: When, new: When| if same(seen, new) { new } else { seen };
        Times { seen: (pick(seen.0, new.0), pick(seen.1, new.1)), new }
    }

    /// Whether the draft changes the times. When it does not, DTSTART and DTEND stay as written,
    /// whatever zone they are in.
    fn moved(&self) -> bool {
        self.seen != self.new
    }
}

/// A time change needs times HankoMail can place: never a guess at a zone it cannot read.
fn placeable(event: &VEvent) -> Result<()> {
    if !patch::readable(event) {
        return Err(Error(UNREADABLE_ZONE.into()));
    }
    Ok(())
}

/// One instance changes: its override is patched, or made from the master (without its rule
/// and excluded days) and added.
pub(super) fn this_instance(lines: &mut Vec<Line>, found: &[((usize, usize), Component, VEvent)], (id, times): (When, Times), draft: &EventDraft, organizer: &str, url: &Url) -> Result<NewZone> {
    if let Some((span, component, event)) = override_of(found, id)? {
        let mut component = component.clone();
        if times.moved() {
            placeable(event)?;
            if patch::set_times(&mut component, event, times.new, zone_of(&event.start)) {
                patch::bump_sequence(&mut component);
            }
        }
        patch::apply(&mut component, event, draft, organizer);
        replace(lines, *span, component);
        return Ok(None);
    }
    let (_, master_lines, master) = master(found, url)?;
    let zone = zone_of(&master.start);
    let end = shifted(when(&master.end), when(&master.start), id, zone).ok_or_else(|| unreadable(url))?;
    let mut copy = master_lines.clone();
    for name in ["RRULE", "RDATE", "EXDATE", "EXRULE"] {
        copy.set(name, vec![]);
    }
    copy.set("DTSTART", vec![zone::line("DTSTART", id, zone)]);
    copy.set("DTEND", vec![zone::line("DTEND", end, zone)]);
    copy.set("DURATION", vec![]);
    copy.set("RECURRENCE-ID", vec![zone::line("RECURRENCE-ID", id, zone)]);
    let event = patch::read(&copy).ok_or_else(|| unreadable(url))?;
    // The copy is in UTC or a known zone, so a new time can always be placed.
    if times.moved() && patch::set_times(&mut copy, &event, times.new, zone) {
        patch::bump_sequence(&mut copy);
    }
    patch::apply(&mut copy, &event, draft, organizer);
    let after = found.iter().map(|((_, e), ..)| *e).max().unwrap_or(0) + 1;
    lines.splice(after..after, copy.lines);
    Ok(None)
}

/// The whole series changes: the master's times move by as much as the instance's did (in
/// the master's own zone), its excluded and extra days and overrides' RECURRENCE-IDs with them,
/// and a new preset replaces its rule. The overrides' own times stay. The override the edit
/// was made from (`id`) takes each change the edit made to the master's other properties.
pub(super) fn series(lines: &mut Vec<Line>, found: &[((usize, usize), Component, VEvent)], (id, times): (When, Times), draft: &EventDraft, organizer: &str, url: &Url) -> Result<NewZone> {
    let (span, component, master) = master(found, url)?;
    let zone = zone_of(&master.start);
    let mut component = component.clone();
    let mut changed = false;
    let mut edits = Vec::new();
    if times.moved() {
        placeable(master)?;
        let mixed = || Error("All events of a series cannot change between all-day and timed. Change this event only.".into());
        let ((from, to), (new_start, new_end)) = (times.seen, times.new);
        let old = when(&master.start);
        let start = shifted(old, from, new_start, zone).ok_or_else(mixed)?;
        let end = shifted(when(&master.end), to, new_end, zone).ok_or_else(mixed)?;
        changed = patch::set_times(&mut component, master, (start, end), zone);
        // The excluded days and the overrides name instances by the master's start: they move
        // with it (R-37). A rule change alone leaves them.
        if start != old {
            let moved = |c: &mut Component, name: &str| {
                let values = c.all(name).iter().map(|l| patch::shifted_line(l, old, start, zone)).collect();
                c.set(name, values);
            };
            moved(&mut component, "EXDATE");
            moved(&mut component, "RDATE");
            for (span, own, _) in found.iter().filter(|(_, _, e)| e.recurrence_id.is_some()) {
                let mut own = own.clone();
                moved(&mut own, "RECURRENCE-ID");
                edits.push((*span, own));
            }
        }
    }
    if let Some(preset) = draft.repeat {
        changed |= patch::set_rule(&mut component, preset);
    }
    if changed {
        patch::bump_sequence(&mut component);
    }
    let before = component.clone();
    let day = found.iter().find(|(_, _, e)| e.recurrence_id.as_ref().map(when) == Some(id));
    master_edit(&mut component, master, day.map(|(_, own, e)| (own, e)), draft, organizer);
    if let Some((day_span, own, day)) = day {
        let at = edits.iter().position(|(span, _)| span == day_span).unwrap_or_else(|| {
            edits.push((*day_span, own.clone()));
            edits.len() - 1
        });
        patch::follow(&mut edits[at].1, day, (&before, &component), draft, organizer);
        // What the user changed on the day, as the form showed it, applies to the day too.
        // A day that gains guests names the series' organizer, not the account.
        let lead = component.get("ORGANIZER").map(patch::address);
        let lead = lead.as_deref().unwrap_or(organizer);
        let mut drafted = own.clone();
        patch::apply(&mut drafted, day, draft, lead);
        patch::follow(&mut edits[at].1, day, (own, &drafted), draft, lead);
    }
    edits.push((*span, component));
    edits.sort_by_key(|(span, _)| std::cmp::Reverse(*span));
    for (span, component) in edits {
        replace(lines, span, component);
    }
    Ok(None)
}

/// The draft written over the series' master. Made from a changed day (`day`, its override as
/// the form showed it), the master takes only what the user changed relative to that day: what
/// was left as the day had it stays the master's, and its guests gain those added and lose those
/// removed, the others kept.
fn master_edit(component: &mut Component, master: &VEvent, day: Option<(&Component, &VEvent)>, draft: &EventDraft, organizer: &str) {
    let Some((own, day)) = day else { return patch::apply(component, master, draft, organizer) };
    let mut drafted = own.clone();
    patch::apply(&mut drafted, day, draft, organizer);
    let lower = |a: &str| a.trim().to_lowercase();
    let had: HashSet<String> = day.attendees.iter().map(|a| lower(&a.address)).collect();
    let wanted: HashSet<String> = draft.guests.iter().map(|g| lower(&g.address)).collect();
    let stays = master.attendees.iter().filter(|a| !had.contains(&lower(&a.address)) || wanted.contains(&lower(&a.address)));
    let stays = stays.map(|a| Guest { address: a.address.clone(), name: a.name.clone().unwrap_or_default() });
    let added = draft.guests.iter().filter(|g| !had.contains(&lower(&g.address))).cloned();
    let for_master = EventDraft { guests: stays.chain(added).collect(), ..draft.clone() };
    patch::follow(component, master, (own, &drafted), &for_master, organizer);
}

/// A single event changes. One made to repeat moves from UTC into the draft's zone, at the
/// same instant, so it repeats on the local weekday.
pub(super) fn single(lines: &mut Vec<Line>, found: &[((usize, usize), Component, VEvent)], times: Times, draft: &EventDraft, organizer: &str, url: &Url) -> Result<NewZone> {
    let (span, component, event) = master(found, url)?;
    let mut component = component.clone();
    let mut changed = false;
    if let Some(preset) = draft.repeat {
        changed |= patch::set_rule(&mut component, preset);
    }
    let repeating = patch::repeats(&component);
    let draft_zone = Some(draft.zone.as_str()).filter(|z| repeating && zone::known(z));
    let zone = zone_of(&event.start).or(draft_zone);
    let into_zone = matches!(event.start, Time::Utc(_)) && draft_zone.is_some();
    let rewrite = times.moved() || into_zone;
    if rewrite {
        placeable(event)?;
        changed |= patch::set_times(&mut component, event, times.new, zone);
    }
    if changed {
        patch::bump_sequence(&mut component);
    }
    patch::apply(&mut component, event, draft, organizer);
    replace(lines, *span, component);
    let new_zone = zone.filter(|z| rewrite && zone_of(&event.start) != Some(*z));
    Ok(match (new_zone, times.new.0) {
        (Some(zone), When::At(at)) => Some((zone.to_string(), at)),
        _ => None,
    })
}

/// Adds `zone`'s VTIMEZONE before the first VEVENT, unless the object has one by that name.
pub(super) fn add_timezone(lines: &mut Vec<Line>, zone: &str, from: i64) {
    let has = spans(lines, "VTIMEZONE").iter().any(|(b, e)| lines[*b..=*e].iter().any(|l| l.name() == "TZID" && l.value().trim() == zone));
    let (Some(timezone), Some((first, _))) = (zone::vtimezone(zone, from), spans(lines, "VEVENT").first().copied()) else { return };
    if !has {
        lines.splice(first..first, timezone.into_iter().map(Line::new));
    }
}
