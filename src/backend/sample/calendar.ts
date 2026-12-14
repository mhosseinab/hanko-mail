// Calendars and events in the sample backend: the week of frame 34 (Calendar · week), moved into
// the week of SAMPLE_NOW (Mon 7 to Sun 13 December 2026, today Thursday 10), and a few events in
// the weeks after it for the month view and "Up next".
//
// listEvents answers as the engine does (db/calendar.rs, events_between): only shown calendars,
// timed events overlapping [fromUtc, toUtc), all-day events matched by their dates with the range's
// UTC dates widened by a day on each side, without attendees or descriptions. All-day endDate is exclusive. The
// interface keeps only the local days it shows. getEvent gives one event with its guests; an answer
// to an invitation changes the event here, as the engine changes its cache.
import type { Backend, CalendarApi } from "../index";
import type { Attendee, CalendarEvent, CalendarInfo } from "../../types";
import { at, SAMPLE_NOW } from "./clock";
import { accounts, PERSONAL, WORK } from "./data";

const calendars: CalendarInfo[] = [
  { id: 1, accountId: PERSONAL, name: "Personal", color: 0, readOnly: false, shown: true, canInvite: true },
  { id: 2, accountId: PERSONAL, name: "Family", color: 1, readOnly: false, shown: true, canInvite: true },
  { id: 3, accountId: PERSONAL, name: "Holidays in Germany", color: 2, readOnly: true, shown: true, canInvite: false },
  { id: 4, accountId: WORK, name: "Work", color: 3, readOnly: false, shown: true, canInvite: true },
  { id: 5, accountId: WORK, name: "Team absences", color: 4, readOnly: true, shown: false, canInvite: false },
];
const [MINE, FAMILY, HOLIDAYS, WORK_CAL, ABSENCES] = calendars.map((c) => c.id);

/** The local date `days` days before SAMPLE_NOW, as YYYY-MM-DD (the same count as at()). */
function day(days: number): string {
  const d = new Date(SAMPLE_NOW.getFullYear(), SAMPLE_NOW.getMonth(), SAMPLE_NOW.getDate() - days);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** The UTC date of a Unix time, moved by `shift` days, as SQLite's date(t, 'unixepoch') gives it. */
const utcDate = (seconds: number, shift: number) => new Date((seconds + shift * 86400) * 1000).toISOString().slice(0, 10);

const base = {
  seriesId: null, location: "", description: "", descriptionIsHtml: false, zone: null, status: "confirmed" as const,
  busy: true, private: false, organizer: "alex.morgan@gmail.com", myResponse: null, videoUrl: null, reminderMinutes: 10,
  attendees: [] as Attendee[],
};
let nextId = 1;
type Extra = Partial<Omit<CalendarEvent, "id" | "calendarId" | "title">>;

/** A timed event `days` days before SAMPLE_NOW, from h:m for `minutes` minutes. */
function timed(calendarId: number, title: string, days: number, h: number, m: number, minutes: number, extra: Extra = {}): CalendarEvent {
  const start = at(days, h, m);
  return { ...base, id: nextId++, calendarId, title, startUtc: start, endUtc: start + minutes * 60, startDate: null, endDate: null, ...extra };
}

/** An all-day event from the day `days` days before SAMPLE_NOW, lasting `length` days. */
function allDay(calendarId: number, title: string, days: number, length: number, extra: Extra = {}): CalendarEvent {
  return { ...base, id: nextId++, calendarId, title, startUtc: null, endUtc: null, startDate: day(days), endDate: day(days - length), busy: false, reminderMinutes: null, ...extra };
}

const work = { organizer: "alex@northstar.example" };
const standup = (days: number) => timed(WORK_CAL, "Standup", days, 9, 30, 15, { ...work, seriesId: "standup", videoUrl: "https://meet.example.com/standup" });
const guest = (name: string, address: string, response: Attendee["response"], organizer = false): Attendee => ({ name, address, response, organizer });

// Days before SAMPLE_NOW: Mon 7 = 3, Tue 8 = 2, Wed 9 = 1, Thu 10 = 0, Fri 11 = -1, Sat 12 = -2, Sun 13 = -3.
const events: CalendarEvent[] = [
  standup(3),
  timed(MINE, "Lunch with Priya", 3, 12, 30, 45),
  // Frame 35's selected event: a weekly review with four guests, the call link and its notes.
  timed(WORK_CAL, "Design review", 3, 14, 0, 60, {
    organizer: "nina.park@northstar.example", seriesId: "design-review", myResponse: "accepted", videoUrl: "https://meet.example.com/design-review",
    description: "Agenda:\n1. Calendar panel\n2. Settings polish\n\nBring your open questions.",
    attendees: [guest("Nina Park", "nina.park@northstar.example", "accepted", true), guest("Theo Grant", "theo.grant@northstar.example", "accepted"),
      guest("Alex Morgan", "alex@northstar.example", "accepted"), guest("Sam Okafor", "sam.okafor@northstar.example", "needs-action")],
  }),
  timed(WORK_CAL, "Focus: Q1 plan", 3, 16, 0, 30, { ...work, busy: false }),
  timed(MINE, "Gym", 3, 18, 30, 60),
  allDay(HOLIDAYS, "Lantern Day", 2, 1, { organizer: "" }),
  timed(MINE, "Coffee · Marcus", 2, 9, 0, 30),
  standup(2),
  standup(1),
  timed(WORK_CAL, "Launch sync", 1, 11, 0, 30, work),
  timed(WORK_CAL, "Design alignment", 1, 15, 0, 60, work),
  timed(FAMILY, "Piano lesson", 1, 17, 30, 45),
  standup(0),
  timed(WORK_CAL, "Roadmap review", 0, 10, 0, 60, work),
  timed(WORK_CAL, "Studio North call", 0, 16, 0, 60, work),
  timed(MINE, "Dentist", 0, 16, 30, 45, { location: "Elm Street Dental" }),
  standup(-1),
  timed(WORK_CAL, "Launch rehearsal", -1, 10, 0, 60, work),
  timed(WORK_CAL, "1:1 with Nina", -1, 11, 30, 30, work),
  timed(WORK_CAL, "Customer call", -1, 13, 0, 60, work),
  timed(WORK_CAL, "Checklist sign-off", -1, 15, 0, 30, work),
  timed(MINE, "Team dinner", -1, 18, 0, 120, { location: "Harbour Kitchen" }),
  allDay(MINE, "Lisbon", -2, 4),
  timed(MINE, "Flight to Lisbon", -2, 7, 15, 170, { location: "XY 541" }),
  // The weeks after.
  allDay(ABSENCES, "Nina out of office", -4, 5, work),
  standup(-4),
  timed(WORK_CAL, "Year-end review", -5, 14, 0, 60, {
    organizer: "nina.park@northstar.example", myResponse: "needs-action", videoUrl: "https://meet.example.com/year-end-review",
    attendees: [guest("Nina Park", "nina.park@northstar.example", "accepted", true), guest("Alex Morgan", "alex@northstar.example", "needs-action"), guest("Theo Grant", "theo.grant@northstar.example", "tentative")],
  }),
  timed(FAMILY, "School concert", -6, 18, 0, 90, { location: "Riverside School" }),
  timed(FAMILY, "Family dinner", -14, 19, 0, 150),
  allDay(HOLIDAYS, "Christmas Day", -15, 1, { organizer: "" }),
  allDay(HOLIDAYS, "Second day of Christmas", -16, 1, { organizer: "" }),
  timed(MINE, "Haircut", -19, 11, 0, 30),
  allDay(HOLIDAYS, "New Year's Day", -22, 1, { organizer: "" }),
];

function overlaps(e: CalendarEvent, fromUtc: number, toUtc: number): boolean {
  if (e.startUtc !== null && e.endUtc !== null) return e.startUtc < toUtc && (e.endUtc > fromUtc || (e.endUtc === e.startUtc && e.startUtc >= fromUtc));
  return e.startDate! < utcDate(toUtc, 1) && e.endDate! > utcDate(fromUtc, -1);
}

const sortKey = (e: CalendarEvent) => e.startUtc ?? Date.parse(`${e.startDate}T00:00:00Z`) / 1000;

export const calendar: Pick<Backend, keyof CalendarApi> = {
  listCalendars: async () => calendars.map((c) => ({ ...c })),
  listEvents: async (fromUtc, toUtc) => {
    const shown = new Set(calendars.filter((c) => c.shown).map((c) => c.id));
    return events
      .filter((e) => shown.has(e.calendarId) && overlaps(e, fromUtc, toUtc))
      .sort((a, b) => sortKey(a) - sortKey(b) || Number(a.startUtc !== null) - Number(b.startUtc !== null) || a.id - b.id)
      .map((e) => ({ ...e, description: "", attendees: [] }));
  },
  setCalendarShown: async (calendarId, shown) => {
    const found = calendars.find((c) => c.id === calendarId);
    if (found) found.shown = shown;
  },
  getEvent: async (eventId) => {
    const found = events.find((e) => e.id === eventId);
    if (!found) throw new Error("This event is no longer in the calendar.");
    return { ...found, attendees: found.attendees.map((a) => ({ ...a })) };
  },
  respondToEvent: async (eventId, response) => {
    const found = events.find((e) => e.id === eventId);
    const cal = calendars.find((c) => c.id === found?.calendarId);
    if (!found || !cal) throw new Error("This event is no longer in the calendar.");
    if (cal.readOnly) throw new Error("This calendar is read-only.");
    if (found.myResponse === null) throw new Error("You are not a guest of this event.");
    const me = accounts.find((a) => a.id === cal.accountId)?.address.toLowerCase();
    found.myResponse = response;
    found.attendees = found.attendees.map((a) => (a.address.toLowerCase() === me ? { ...a, response } : a));
  },
};
