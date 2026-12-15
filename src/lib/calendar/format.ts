// Labels for the calendar views, from Intl in the user's locale: "14 – 20 December 2026",
// "Monday, 14 December 2026" and "14:00 – 15:00". A spaced dash between a range's two ends reads
// " – " (an unspaced one Intl writes, as in German "14.–20. Dezember 2026", stays as it is), and the
// thin and narrow spaces some runtimes put in are plain spaces.
import { wallClock, type Day } from "./dates";

const utcDay = (day: Day) => Date.parse(`${day}T00:00:00Z`);
const plainSpaces = (s: string) => s.replace(/[\u2009\u202f]/g, " ");

/** A range from Intl, with the dash between its two ends written " – ". */
function range(f: Intl.DateTimeFormat, from: number, to: number): string {
  const parts = f.formatRangeToParts(from, to);
  const lastStart = parts.map((p) => p.source).lastIndexOf("startRange");
  return plainSpaces(
    parts
      .map((p, i) => (i === lastStart + 1 && p.source === "shared" && /^\s*[–-]\s*$/.test(p.value) ? " – " : p.value))
      .join(""),
  );
}

/** The days of a week or month view: "14 – 20 December 2026". */
export function rangeLabel(first: Day, last: Day, locale: string): string {
  const f = new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
  return range(f, utcDay(first), utcDay(last));
}

/** One day: "Monday, 14 December 2026". */
export function dayLabel(day: Day, locale: string): string {
  const f = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
  return plainSpaces(f.format(utcDay(day)));
}

/** An event's times in `zone`: "14:00 – 15:00"; `hour12` follows the "Time format" setting when given. */
export function timeRange(startMs: number, endMs: number, locale: string, zone: string, hour12?: boolean): string {
  const f = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit", timeZone: zone, hour12 });
  const end = Math.max(startMs, endMs);
  // Some locales write a range's times otherwise than one time (Japanese "14時00分～15時00分" against
  // "14:00"); there each end is written as one time, as across midnight.
  const between = (parts: Intl.DateTimeFormatPart[]) => parts.find((p, i) => p.type === "literal" && parts[i - 1]?.type === "hour")?.value;
  const own = between(f.formatRangeToParts(startMs, end)) === between(f.formatToParts(end));
  if (wallClock(startMs, zone).day === wallClock(end, zone).day) return own ? range(f, startMs, end) : plainSpaces(`${f.format(startMs)} – ${f.format(end)}`);
  // Across midnight Intl adds both dates; the days are shown elsewhere, so keep each end's time parts.
  const parts = f.formatRangeToParts(startMs, end);
  const time = (source: string) => {
    const at = parts.flatMap((p, i) => (p.source === source && /^(hour|minute|dayPeriod)$/.test(p.type) ? [i] : []));
    return parts.slice(at[0], at[at.length - 1] + 1).map((p) => p.value).join("");
  };
  return plainSpaces(`${time("startRange")} – ${time("endRange")}`);
}

/** A timed event's times: its time range within a day (one that ends at midnight too), else both
 * ends with their dates, "Thu 10 Dec, 23:00 – Fri 11 Dec, 01:00". */
export function eventTimes(startMs: number, endMs: number, locale: string, zone: string, hour12?: boolean): string {
  const end = Math.max(startMs, endMs);
  if (wallClock(startMs, zone).day === wallClock(Math.max(startMs, end - 1), zone).day) return timeRange(startMs, end, locale, zone, hour12);
  // The hour keeps the form it has in the time range ("01:00" in British English, "1:00" in Japanese).
  const one = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit", timeZone: "UTC", hour12 }).formatRangeToParts(Date.UTC(2026, 0, 1, 1), Date.UTC(2026, 0, 1, 2));
  const hour = one.find((p) => p.type === "hour")?.value.length === 2 ? "2-digit" : "numeric";
  const f = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short", hour, minute: "2-digit", timeZone: zone, hour12 });
  return plainSpaces(`${f.format(startMs)} – ${f.format(end)}`);
}

/** The last line of a full month cell: "+2 more". */
export function moreLabel(count: number): string {
  return `+${count} more`;
}

function zonePart(zone: string, atMs: number, locale: string, style: "long" | "longOffset"): string {
  const f = new Intl.DateTimeFormat(locale, { timeZone: zone, timeZoneName: style });
  return f.formatToParts(atMs).find((p) => p.type === "timeZoneName")?.value ?? zone;
}

/**
 * The event's zone, named, when its clock differs from the system zone's at `atMs`; null when the
 * event has no zone or keeps the same time. A zone Intl does not know is shown by its name.
 */
export function zoneLabel(zone: string | null, systemZone: string, atMs: number, locale: string): string | null {
  if (!zone || zone === systemZone) return null;
  try {
    if (zonePart(zone, atMs, "en-US", "longOffset") === zonePart(systemZone, atMs, "en-US", "longOffset")) return null;
    return zonePart(zone, atMs, locale, "long");
  } catch {
    return zone;
  }
}
