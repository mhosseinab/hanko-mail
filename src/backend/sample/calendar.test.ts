// The sample calendar: the week of frame 34, placed in the week of SAMPLE_NOW.
import { describe, expect, it } from "vitest";
import type { CalendarEvent } from "../../types";
import { sampleBackend as b } from "./index";
import { SAMPLE_NOW } from "./clock";

/** Monday 7 December 2026 00:00 local, and the Monday after. */
const MON = new Date(2026, 11, 7).getTime() / 1000;
const NEXT_MON = new Date(2026, 11, 14).getTime() / 1000;
const timed = (e: CalendarEvent) => e.startUtc !== null && e.endUtc !== null;
const minutes = (e: CalendarEvent) => (e.endUtc! - e.startUtc!) / 60;
const localDay = (seconds: number) => new Date(seconds * 1000).getDay();

describe("sample calendar", () => {
  it("lists Personal, Family and Holidays on Gmail, Work and Team absences on Outlook", async () => {
    const list = await b.listCalendars();
    const accounts = await b.listAccounts();
    const kind = (accountId: number) => accounts.find((a) => a.id === accountId)!.kind;
    expect(list.map((c) => [c.name, kind(c.accountId), c.shown, c.readOnly])).toEqual([
      ["Personal", "gmail", true, false],
      ["Family", "gmail", true, false],
      ["Holidays in Germany", "gmail", true, true],
      ["Work", "outlook", true, false],
      ["Team absences", "outlook", false, true],
    ]);
  });

  it("has the week's overlapping pair, all-day trip, short events and busy Friday", async () => {
    expect(SAMPLE_NOW.getDay()).toBe(4);
    const week = await b.listEvents(MON, NEXT_MON);
    const shown = new Set((await b.listCalendars()).filter((c) => c.shown).map((c) => c.id));
    expect(week.every((e) => shown.has(e.calendarId))).toBe(true);
    expect(week.every((e) => e.attendees.length === 0)).toBe(true);
    const inWeek = week.filter(timed);
    const overlapping = inWeek.some((a) => inWeek.some((c) => a !== c && a.startUtc! < c.endUtc! && c.startUtc! < a.endUtc!));
    expect(overlapping).toBe(true);
    const trip = week.find((e) => e.title === "Lisbon")!;
    expect([trip.startDate, trip.endDate]).toEqual(["2026-12-12", "2026-12-16"]);
    expect(inWeek.filter((e) => e.title === "Standup" && minutes(e) === 15)).toHaveLength(5);
    expect(inWeek.some((e) => e.title === "Team dinner" && minutes(e) === 120)).toBe(true);
    expect(inWeek.filter((e) => localDay(e.startUtc!) === 5).length).toBeGreaterThanOrEqual(5);
    const familyId = (await b.listCalendars()).find((c) => c.name === "Family")!.id;
    expect(week.some((e) => e.calendarId === familyId)).toBe(true);
    const holidaysId = (await b.listCalendars()).find((c) => c.name === "Holidays in Germany")!.id;
    expect(week.some((e) => e.calendarId === holidaysId && e.startDate! >= "2026-12-07" && e.startDate! <= "2026-12-13")).toBe(true);
  });

  it("lists events after the week for month view and Up next", async () => {
    const later = await b.listEvents(NEXT_MON, NEXT_MON + 28 * 86400);
    expect(later.map((e) => e.title)).toEqual(expect.arrayContaining(["Christmas Day", "Year-end review"]));
    expect(later.find((e) => e.title === "Year-end review")!.videoUrl).toMatch(/^https:\/\//);
  });

  it("widens all-day rows by a day on each side, as the engine does", async () => {
    // The trip runs Sat 12 to Wed 16, the end exclusive: a range on Wed 16 still
    // lists it, one on Fri 18 does not, in any time zone.
    const wed16 = new Date(2026, 11, 16, 6).getTime() / 1000;
    expect((await b.listEvents(wed16, wed16 + 3600)).some((e) => e.title === "Lisbon")).toBe(true);
    const fri18 = new Date(2026, 11, 18, 12).getTime() / 1000;
    expect((await b.listEvents(fri18, fri18 + 3600)).some((e) => e.title === "Lisbon")).toBe(false);
  });

  it("hides a calendar's events once it is switched off, and shows them again", async () => {
    const work = (await b.listCalendars()).find((c) => c.name === "Work")!;
    await b.setCalendarShown(work.id, false);
    expect((await b.listCalendars()).find((c) => c.id === work.id)!.shown).toBe(false);
    expect((await b.listEvents(MON, NEXT_MON)).some((e) => e.calendarId === work.id)).toBe(false);
    await b.setCalendarShown(work.id, true);
    expect((await b.listEvents(MON, NEXT_MON)).some((e) => e.title === "Standup")).toBe(true);
  });

  it("lists events without descriptions or guests, as the engine's list_events does; the details have them", async () => {
    const listed = await b.listEvents(MON, NEXT_MON);
    expect(listed.every((e) => e.description === "" && e.attendees.length === 0)).toBe(true);
    const review = listed.find((e) => e.title === "Design review")!;
    expect((await b.getEvent(review.id)).description).toContain("Agenda:");
  });
});
