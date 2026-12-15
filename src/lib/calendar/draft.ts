// The event dialog's form and the draft it sends (EventDraft): the times as a clock in the event's
// zone shows them, the end following the start, an all-day end inclusive here and exclusive on the
// wire, and the same checks the engine makes (commands/calendar.rs, check_draft).
import type { CalendarEvent, CalendarInfo, EventDraft, Repeat, Visibility } from "../../types";
import { addressOf, chipLabel, validAddress } from "../recipients";
import { addDays, daysBetween, wallClock, zonedInstant, type Day } from "./dates";

/** A day and minutes since its midnight, on a clock in the form's zone. */
export type Slot = { day: Day; minutes: number };

export interface EventForm {
  title: string;
  allDay: boolean;
  start: Slot;
  /** For an all-day event, its last day. */
  end: Slot;
  zone: string;
  /** null: a repeating event keeps its rule, which is not known here. */
  repeat: Repeat | null;
  calendarId: number;
  /** "Name <address>" or a bare address, as the composer's chips. */
  guests: string[];
  guestsCanInvite: boolean;
  videoUrl: string;
  location: string;
  reminderMinutes: number | null;
  /** Plain text; null keeps a formatted description, which the form cannot show, as it is. */
  description: string | null;
  visibility: Visibility;
  busy: boolean;
  /** An edit's starting values of these fields: one left as it was is sent as null, so the
   * provider keeps its own (a "public" event, guests who may invite others, the calendar's default
   * reminder), which the form cannot show. */
  kept?: Pick<EventForm, "guestsCanInvite" | "reminderMinutes" | "visibility">;
}

const MINUTE = 60_000;
const instant = (s: Slot, zone: string) => zonedInstant(s.day, s.minutes, zone);
const slotAt = (ms: number, zone: string): Slot => wallClock(ms, zone);
const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** A new event from `start`, `minutes` long, in `calendarId`. */
export function blankForm(start: Slot, minutes: number, zone: string, calendarId: number): EventForm {
  return {
    title: "", allDay: false, start, end: slotAt(instant(start, zone) + minutes * MINUTE, zone), zone, repeat: "none", calendarId,
    guests: [], guestsCanInvite: false, videoUrl: "", location: "", reminderMinutes: 10, description: "", visibility: "default", busy: true,
  };
}

/** An event as the form shows it, in its own zone or else `systemZone`. Its guests come from the details. */
export function formOf(e: CalendarEvent, systemZone: string): EventForm {
  const zone = e.zone ?? systemZone;
  const timed = e.startUtc !== null;
  const start = timed ? slotAt((e.startUtc as number) * 1000, zone) : { day: e.startDate as Day, minutes: 9 * 60 };
  const end = timed
    ? slotAt(Math.max(e.startUtc as number, e.endUtc ?? 0) * 1000, zone)
    : { day: e.endDate && e.endDate > (e.startDate as Day) ? addDays(e.endDate, -1) : start.day, minutes: 10 * 60 };
  return {
    title: e.title, allDay: !timed, start, end, zone, repeat: e.seriesId === null ? "none" : null, calendarId: e.calendarId,
    guests: e.attendees.map((a) => (a.name ? `${a.name} <${a.address}>` : a.address)), guestsCanInvite: false,
    videoUrl: e.videoUrl ?? "", location: e.location, reminderMinutes: e.reminderMinutes,
    description: e.descriptionIsHtml ? null : e.description, visibility: e.private ? "private" : "default", busy: e.busy,
    kept: { guestsCanInvite: false, reminderMinutes: e.reminderMinutes, visibility: e.private ? "private" : "default" },
  };
}

/** The form with a new start: the end follows and keeps the duration (an hour when the end was not after the start). */
export function moveStart(f: EventForm, start: Slot): EventForm {
  if (f.allDay) return { ...f, start, end: { ...f.end, day: addDays(start.day, Math.max(0, daysBetween(f.start.day, f.end.day))) } };
  const length = instant(f.end, f.zone) - instant(f.start, f.zone);
  return { ...f, start, end: slotAt(instant(start, f.zone) + (length > 0 ? length : 60 * MINUTE), f.zone) };
}

/** The end to suggest when the end is not after the start (an all-day event may end on its first
 * day): the start plus an hour, or the first day. Null when the end is fine. */
export function endProblem(f: EventForm): Slot | null {
  if (f.allDay) return f.end.day < f.start.day ? { day: f.start.day, minutes: 0 } : null;
  return instant(f.end, f.zone) > instant(f.start, f.zone) ? null : slotAt(instant(f.start, f.zone) + 60 * MINUTE, f.zone);
}

/** How long it lasts: "1 hour 30 minutes", "30 minutes", "4 days". */
export function durationText(f: EventForm): string {
  if (f.allDay) return plural(daysBetween(f.start.day, f.end.day) + 1, "day");
  const minutes = Math.round((instant(f.end, f.zone) - instant(f.start, f.zone)) / MINUTE);
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const parts = [days && plural(days, "day"), hours && plural(hours, "hour"), minutes % 60 && plural(minutes % 60, "minute")].filter(Boolean);
  return parts.join(" ") || "0 minutes";
}

/** The draft the engine is sent. */
export function toDraft(f: EventForm): EventDraft {
  const same = (key: keyof NonNullable<EventForm["kept"]>) => f.kept !== undefined && f.kept[key] === f[key];
  const times = f.allDay
    ? { startUtc: null, endUtc: null, startDate: f.start.day, endDate: addDays(f.end.day, 1) }
    : { startUtc: instant(f.start, f.zone) / 1000, endUtc: instant(f.end, f.zone) / 1000, startDate: null, endDate: null };
  return {
    calendarId: f.calendarId, title: f.title.trim(), ...times, zone: f.zone, repeat: f.repeat,
    guests: uniqueGuests(f.guests.map((g) => {
      const address = addressOf(g);
      const name = chipLabel(g);
      return { address, name: name === address ? "" : name };
    })),
    guestsCanInvite: same("guestsCanInvite") ? null : f.guestsCanInvite, videoUrl: f.videoUrl.trim(), location: f.location.trim(),
    reminderMinutes: same("reminderMinutes") ? null : (f.reminderMinutes ?? "none"),
    description: f.description, visibility: same("visibility") ? null : f.visibility, busy: f.busy,
  };
}

/** Each address once (in any case), as first listed; as the engine invites them. */
export function uniqueGuests(guests: EventDraft["guests"]): EventDraft["guests"] {
  const seen = new Set<string>();
  return guests.filter((g) => !seen.has(g.address.toLowerCase()) && !!seen.add(g.address.toLowerCase()));
}

/** An https link with a host and no name or password before it. */
function httpsLink(value: string): boolean {
  try {
    const u = new URL(value);
    return u.protocol === "https:" && !!u.hostname && !u.username && !u.password;
  } catch {
    return false;
  }
}

/** A plain address the engine's check (lettre) also takes: no spaces around it, no brackets or
 * backslash, and no empty part between dots or a host name part that starts or ends with "-". */
function guestAddress(address: string): boolean {
  const [user, host = ""] = address.split("@");
  return address.trim() === address && validAddress(address) && !/[[\]\\]/.test(address)
    && user.split(".").every(Boolean) && host.split(".").every((part) => /^[^-].*[^-]$|^[^-]$/.test(part));
}

/** Why `d` cannot be written to `calendar`, in the engine's words; null when it can. */
export function draftProblem(d: EventDraft, calendar: CalendarInfo | undefined): string | null {
  if (!calendar) return "This calendar is no longer here.";
  if (calendar.readOnly) return "This calendar is read-only.";
  const timed = d.startUtc !== null && d.endUtc !== null && d.startDate === null && d.endDate === null;
  const allDay = d.startUtc === null && d.endUtc === null && !!d.startDate && !!d.endDate;
  if (!timed && !allDay) return "Choose when the event starts and ends.";
  if (timed ? (d.endUtc as number) <= (d.startUtc as number) : (d.endDate as Day) <= (d.startDate as Day)) return "The end must be after the start.";
  if (d.guests.some((g) => !guestAddress(g.address))) return "A guest's address is not valid.";
  if (d.guests.length > 0 && !calendar.canInvite) return "Events in this calendar cannot have guests.";
  if (d.videoUrl && !httpsLink(d.videoUrl)) return "The video call link must be a secure https link.";
  return null;
}

/** The repeat presets, named from the start day: "Weekly on Thursday", "Monthly on day 10". */
export function repeatOptions(day: Day, locale: string): { value: Repeat; label: string }[] {
  const ms = Date.parse(`${day}T00:00:00Z`);
  const weekday = new Intl.DateTimeFormat(locale, { weekday: "long", timeZone: "UTC" }).format(ms);
  const date = new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", timeZone: "UTC" }).format(ms);
  return [
    { value: "none", label: "Does not repeat" },
    { value: "daily", label: "Daily" },
    { value: "weekdays", label: "Every weekday (Monday to Friday)" },
    { value: "weekly", label: `Weekly on ${weekday}` },
    { value: "monthly", label: `Monthly on day ${Number(day.slice(8))}` },
    { value: "yearly", label: `Yearly on ${date}` },
  ];
}

/** Minutes since midnight from a typed time: "9", "09:30", "930", "14.15", "2pm", "2:30 PM"; null when it is none. */
export function parseTime(text: string): number | null {
  const m = /^\s*(\d{1,2})(?:[:.]?(\d{2}))?\s*(am|pm)?\s*$/i.exec(text);
  if (!m) return null;
  let hour = Number(m[1]);
  const minute = Number(m[2] ?? 0);
  const half = m[3]?.toLowerCase();
  if (minute > 59 || (half ? hour < 1 || hour > 12 : hour > 23)) return null;
  if (half) hour = (hour % 12) + (half === "pm" ? 12 : 0);
  return hour * 60 + minute;
}
