import { describe, expect, it } from "vitest";
import type { CalendarEvent, CalendarInfo, EventDraft } from "../../types";
import { blankForm, draftProblem, durationText, endProblem, formOf, moveStart, parseTime, repeatOptions, toDraft } from "./draft";

const BERLIN = "Europe/Berlin";
const LA = "America/Los_Angeles";
const at = (iso: string) => Date.parse(iso) / 1000;
const work: CalendarInfo = { id: 4, accountId: 2, name: "Work", color: 3, readOnly: false, shown: true, canInvite: true };

describe("event draft", () => {
  it("a new event starts at the slot and lasts the given minutes, in the given zone", () => {
    const f = blankForm({ day: "2026-12-16", minutes: 15 * 60 }, 60, BERLIN, 4);
    expect(f.end).toEqual({ day: "2026-12-16", minutes: 16 * 60 });
    const d = toDraft(f);
    expect([d.startUtc, d.endUtc, d.startDate, d.endDate, d.zone, d.repeat]).toEqual([at("2026-12-16T14:00:00Z"), at("2026-12-16T15:00:00Z"), null, null, BERLIN, "none"]);
    expect(d.title).toBe("");
  });

  it("the end follows the start and keeps the duration, also over midnight", () => {
    const f = blankForm({ day: "2026-12-16", minutes: 15 * 60 }, 90, BERLIN, 4);
    expect(moveStart(f, { day: "2026-12-16", minutes: 23 * 60 }).end).toEqual({ day: "2026-12-17", minutes: 30 });
    expect(durationText(f)).toBe("1 hour 30 minutes");
    expect(durationText(blankForm({ day: "2026-12-16", minutes: 600 }, 30, BERLIN, 4))).toBe("30 minutes");
  });

  it("an end before the start is a problem, with the start plus an hour as the suggestion", () => {
    const f = { ...blankForm({ day: "2026-12-16", minutes: 15 * 60 }, 60, LA, 4), end: { day: "2026-12-16", minutes: 14 * 60 } };
    expect(endProblem(f)).toEqual({ day: "2026-12-16", minutes: 16 * 60 });
    expect(endProblem({ ...f, end: { day: "2026-12-16", minutes: 15 * 60 } })).not.toBeNull();
    expect(endProblem(blankForm({ day: "2026-12-16", minutes: 15 * 60 }, 60, LA, 4))).toBeNull();
  });

  it("an all-day end is inclusive in the form and exclusive on the wire", () => {
    const f = { ...blankForm({ day: "2026-12-12", minutes: 600 }, 60, BERLIN, 1), allDay: true, end: { day: "2026-12-15", minutes: 660 } };
    const d = toDraft(f);
    expect([d.startUtc, d.endUtc, d.startDate, d.endDate]).toEqual([null, null, "2026-12-12", "2026-12-16"]);
    expect(durationText(f)).toBe("4 days");
    expect(moveStart(f, { day: "2026-12-14", minutes: 600 }).end.day).toBe("2026-12-17");
    expect(endProblem({ ...f, end: { day: "2026-12-11", minutes: 0 } })).toEqual({ day: "2026-12-12", minutes: 0 });
    expect(endProblem({ ...f, end: { day: "2026-12-12", minutes: 0 } })).toBeNull();
  });

  it("an event becomes a form in its own zone; an all-day one ends on its last day", () => {
    const base = { id: 9, calendarId: 4, seriesId: null, title: "Review", location: "Room 2", description: "Notes", descriptionIsHtml: false, zone: "Europe/Lisbon", status: "confirmed", busy: true, private: true,
      organizer: "nina@example.org", myResponse: null, videoUrl: "https://meet.example.com/x", reminderMinutes: 30, attendees: [{ name: "Nina Park", address: "nina@example.org", response: "accepted", organizer: true }] } as const;
    const timed: CalendarEvent = { ...base, attendees: [...base.attendees], startUtc: at("2026-12-16T14:00:00Z"), endUtc: at("2026-12-16T15:00:00Z"), startDate: null, endDate: null };
    const f = formOf(timed, BERLIN);
    expect([f.zone, f.start, f.end, f.guests, f.visibility, f.reminderMinutes, f.repeat]).toEqual(["Europe/Lisbon", { day: "2026-12-16", minutes: 14 * 60 }, { day: "2026-12-16", minutes: 15 * 60 }, ["Nina Park <nina@example.org>"], "private", 30, "none"]);
    expect(toDraft(f).guests).toEqual([{ name: "Nina Park", address: "nina@example.org" }]);
    const day = formOf({ ...timed, zone: null, seriesId: "s", startUtc: null, endUtc: null, startDate: "2026-12-12", endDate: "2026-12-16" }, BERLIN);
    expect([day.zone, day.allDay, day.start.day, day.end.day, day.repeat]).toEqual([BERLIN, true, "2026-12-12", "2026-12-15", null]);
    expect(toDraft(day).repeat).toBeNull();
  });

  it("a guest listed twice (in any case) is sent once, as first listed", () => {
    const f = { ...blankForm({ day: "2026-12-16", minutes: 900 }, 60, BERLIN, 4), guests: ["Kim <kim@example.org>", "lee@example.org", "KIM@Example.org", "Kim again <kim@example.org>"] };
    expect(toDraft(f).guests).toEqual([{ name: "Kim", address: "kim@example.org" }, { name: "", address: "lee@example.org" }]);
  });

  it("checks a guest's address as the engine does (src-tauri/src/commands/calendar.rs)", async () => {
    const fs = "node:fs";
    const { readFileSync } = (await import(/* @vite-ignore */ fs)) as { readFileSync(path: string, enc: string): string };
    const list = JSON.parse(readFileSync("src-tauri/tests/fixtures/calendar/guest_addresses.json", "utf8")) as Record<string, string[]>;
    const d = toDraft(blankForm({ day: "2026-12-16", minutes: 900 }, 60, BERLIN, 4));
    const problem = (address: string) => draftProblem({ ...d, guests: [{ name: "", address }] }, work);
    for (const address of list.valid) expect(problem(address), address).toBeNull();
    // The engine would take these; the dialog asks for an ordinary address.
    for (const address of [...list.engineOnly, ...list.invalid]) expect(problem(address), address).toBe("A guest's address is not valid.");
  });

  it("a formatted description is kept as it is (null) unless it is typed over", () => {
    const e: CalendarEvent = { id: 9, calendarId: 4, seriesId: null, title: "", location: "", description: "<p>Hi</p>", descriptionIsHtml: true, zone: null, status: "confirmed", busy: true, private: false,
      organizer: "", myResponse: null, videoUrl: null, reminderMinutes: null, attendees: [], startUtc: at("2026-12-16T14:00:00Z"), endUtc: at("2026-12-16T15:00:00Z"), startDate: null, endDate: null };
    const f = formOf(e, BERLIN);
    expect([f.title, f.description, toDraft(f).description]).toEqual(["", null, null]);
    expect(toDraft({ ...f, description: "Plain" }).description).toBe("Plain");
  });

  it("checks a draft as the engine does", () => {
    const d: EventDraft = toDraft({ ...blankForm({ day: "2026-12-16", minutes: 900 }, 60, BERLIN, 4), guests: ["Kim <kim@example.org>"] });
    expect(draftProblem(d, work)).toBeNull();
    expect(draftProblem({ ...d, title: "" }, work)).toBeNull();
    expect(draftProblem({ ...d, endUtc: d.startUtc }, work)).toBe("The end must be after the start.");
    expect(draftProblem({ ...d, guests: [{ name: "", address: "kim" }] }, work)).toBe("A guest's address is not valid.");
    expect(draftProblem(d, { ...work, canInvite: false })).toBe("Events in this calendar cannot have guests.");
    expect(draftProblem(d, { ...work, readOnly: true })).toBe("This calendar is read-only.");
    expect(draftProblem(d, undefined)).toBe("This calendar is no longer here.");
    expect(draftProblem({ ...d, videoUrl: "http://meet.example.com" }, work)).toBe("The video call link must be a secure https link.");
    expect(draftProblem({ ...d, videoUrl: "https://me@meet.example.com" }, work)).toBe("The video call link must be a secure https link.");
  });

  it("offers the repeat presets named from the start day", () => {
    expect(repeatOptions("2026-12-10", "en-GB").map((o) => o.label)).toEqual(["Does not repeat", "Daily", "Every weekday (Monday to Friday)", "Weekly on Thursday", "Monthly on day 10", "Yearly on 10 December"]);
  });

  it("reads a typed time", () => {
    expect(["9", "09:30", "930", "14.15", "2pm", "2:30 PM", "12am", "23:59"].map(parseTime)).toEqual([540, 570, 570, 855, 840, 870, 0, 1439]);
    expect(["", "25:00", "12:60", "13pm", "abc"].map(parseTime)).toEqual([null, null, null, null, null]);
  });
});

describe("event draft: what an edit keeps", () => {
  const event: CalendarEvent = { id: 9, calendarId: 4, seriesId: null, title: "Review", location: "", description: "", descriptionIsHtml: false, zone: null, status: "confirmed", busy: true, private: false,
    organizer: "", myResponse: null, videoUrl: null, reminderMinutes: 30, attendees: [], startUtc: at("2026-12-16T14:00:00Z"), endUtc: at("2026-12-16T15:00:00Z"), startDate: null, endDate: null };

  it("an edit sends null for the guests' right, the visibility and the reminder the user left alone", () => {
    const f = formOf(event, BERLIN);
    const d = toDraft({ ...f, title: "Review, renamed" });
    expect([d.guestsCanInvite, d.visibility, d.reminderMinutes]).toEqual([null, null, null]);
    const changed = toDraft({ ...f, guestsCanInvite: true, visibility: "private", reminderMinutes: null });
    expect([changed.guestsCanInvite, changed.visibility, changed.reminderMinutes]).toEqual([true, "private", "none"]);
    expect(toDraft({ ...f, reminderMinutes: 10 }).reminderMinutes).toBe(10);
  });

  it("a new event sends what the form shows", () => {
    const f = blankForm({ day: "2026-12-16", minutes: 900 }, 60, BERLIN, 4);
    const d = toDraft(f);
    expect([d.guestsCanInvite, d.visibility, d.reminderMinutes]).toEqual([false, "default", 10]);
    expect(toDraft({ ...f, reminderMinutes: null }).reminderMinutes).toBe("none");
  });
});
