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
  if (wallClock(startMs, zone).day === wallClock(end, zone).day) return range(f, startMs, end);
  // Across midnight Intl adds both dates; the days are shown elsewhere, so keep each end's time parts.
  const parts = f.formatRangeToParts(startMs, end);
  const time = (source: string) => {
    const at = parts.flatMap((p, i) => (p.source === source && /^(hour|minute|dayPeriod)$/.test(p.type) ? [i] : []));
    return parts.slice(at[0], at[at.length - 1] + 1).map((p) => p.value).join("");
  };
  return plainSpaces(`${time("startRange")} – ${time("endRange")}`);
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
