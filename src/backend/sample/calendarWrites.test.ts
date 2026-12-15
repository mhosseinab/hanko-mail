// The sample calendar's writes: create, update and delete applied in memory, checked as the engine
// checks a draft.
import { describe, expect, it } from "vitest";
import type { EventDraft } from "../../types";
import { sampleBackend as b } from "./index";

const MON = new Date(2026, 11, 7).getTime() / 1000;
const NEXT_MON = new Date(2026, 11, 14).getTime() / 1000;
const AFTER = NEXT_MON + 56 * 86400;
const start = new Date(2026, 11, 9, 8, 0).getTime() / 1000;
const draft = (over: Partial<EventDraft> = {}): EventDraft => ({
  calendarId: 1, title: "Haircut again", startUtc: start, endUtc: start + 1800, startDate: null, endDate: null, zone: "Europe/Berlin", repeat: "none",
  guests: [], guestsCanInvite: false, videoUrl: "", location: "", reminderMinutes: 10, description: "", visibility: "default", busy: true, ...over,
});
const find = async (title: string, to = NEXT_MON) => (await b.listEvents(MON, to)).filter((e) => e.title === title);

describe("sample calendar writes", () => {
  it("creates an event, untitled ones included", async () => {
    await b.createEvent(draft({ guests: [{ name: "Kim", address: "kim@example.org" }], calendarId: 4 }));
    const [made] = await find("Haircut again");
    expect([made.startUtc, made.endUtc, made.calendarId, made.seriesId]).toEqual([start, start + 1800, 4, null]);
    expect((await b.getEvent(made.id)).attendees.map((a) => a.address)).toEqual(["kim@example.org"]);
    await b.createEvent(draft({ title: "" }));
    expect(await find("")).toHaveLength(1);
  });

  it("invites a guest listed twice (in any case) once", async () => {
    await b.createEvent(draft({ title: "Twice invited", guests: [{ name: "Kim", address: "kim@example.org" }, { name: "", address: "KIM@example.org" }, { name: "Lee", address: "lee@example.org" }] }));
    const [made] = await find("Twice invited");
    expect((await b.getEvent(made.id)).attendees.map((a) => [a.name, a.address])).toEqual([["Kim", "kim@example.org"], ["Lee", "lee@example.org"]]);
  });

  it("refuses what the engine refuses", async () => {
    await expect(b.createEvent(draft({ endUtc: start }))).rejects.toThrow("The end must be after the start.");
    await expect(b.createEvent(draft({ calendarId: 3 }))).rejects.toThrow("This calendar is read-only.");
    await expect(b.createEvent(draft({ guests: [{ name: "", address: "kim" }] }))).rejects.toThrow("A guest's address is not valid.");
  });

  it("a weekly event repeats in a series", async () => {
    await b.createEvent(draft({ title: "Weekly sketch", repeat: "weekly" }));
    const all = await find("Weekly sketch", AFTER);
    expect(all.length).toBeGreaterThan(5);
    expect(new Set(all.map((e) => e.seriesId)).size).toBe(1);
    expect(all[1].startUtc! - all[0].startUtc!).toBeGreaterThanOrEqual(7 * 86400 - 3600);
  });

  it("updates this instance or the whole series, moving the series by the same shift", async () => {
    const [first, second] = await find("Weekly sketch", AFTER);
    await b.updateEvent(second.id, draft({ title: "Moved sketch", startUtc: second.startUtc! + 3600, endUtc: second.endUtc! + 3600, repeat: null }), "this");
    expect((await find("Moved sketch", AFTER)).map((e) => e.id)).toEqual([second.id]);
    await b.updateEvent(first.id, draft({ title: "Renamed sketch", startUtc: first.startUtc! + 1800, endUtc: first.endUtc! + 1800, repeat: null }), "series");
    const renamed = await find("Renamed sketch", AFTER);
    expect(renamed.length).toBeGreaterThan(5);
    expect(renamed[0].startUtc).toBe(first.startUtc! + 1800);
    await expect(b.updateEvent((await find("Haircut again"))[0].id, draft(), "series")).rejects.toThrow("This event does not repeat.");
  });

  it("deletes this instance or the whole series", async () => {
    const before = await find("Renamed sketch", AFTER);
    await b.deleteEvent(before[0].id, "this");
    expect(await find("Renamed sketch", AFTER)).toHaveLength(before.length - 1);
    await b.deleteEvent(before[1].id, "series");
    expect(await find("Renamed sketch", AFTER)).toHaveLength(0);
    await expect(b.deleteEvent(before[1].id, "this")).rejects.toThrow("This event is no longer in the calendar.");
  });
});

describe("sample calendar writes: what an edit keeps", () => {
  it("null keeps the visibility and the reminder; \"none\" removes the reminder", async () => {
    await b.createEvent(draft({ title: "Kept fields", visibility: "private", reminderMinutes: 30 }));
    const [made] = await find("Kept fields");
    expect([made.private, made.reminderMinutes]).toEqual([true, 30]);
    await b.updateEvent(made.id, draft({ title: "Kept fields, renamed", guestsCanInvite: null, visibility: null, reminderMinutes: null }), "this");
    const [kept] = await find("Kept fields, renamed");
    expect([kept.private, kept.reminderMinutes]).toEqual([true, 30]);
    await b.updateEvent(made.id, draft({ title: "Kept fields, renamed", visibility: "default", reminderMinutes: "none" }), "this");
    const [changed] = await find("Kept fields, renamed");
    expect([changed.private, changed.reminderMinutes]).toEqual([false, null]);
  });
});
