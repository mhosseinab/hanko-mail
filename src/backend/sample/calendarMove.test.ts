// R-40: an event keeps its calendar when it is changed; the sample refuses a move as the engine
// does (calendar/write.rs).
import { describe, expect, it } from "vitest";
import type { EventDraft } from "../../types";
import { sampleBackend as b } from "./index";

const MON = new Date(2026, 11, 7).getTime() / 1000;
const NEXT_MON = new Date(2026, 11, 14).getTime() / 1000;
const start = new Date(2026, 11, 9, 8, 0).getTime() / 1000;
const draft = (over: Partial<EventDraft> = {}): EventDraft => ({
  calendarId: 1, title: "Made-up move", startUtc: start, endUtc: start + 1800, startDate: null, endDate: null, zone: "Europe/Berlin", repeat: "none",
  guests: [], guestsCanInvite: false, videoUrl: "", location: "", reminderMinutes: 10, description: "", visibility: "default", busy: true, ...over,
});

describe("sample calendar: an edit stays in its calendar", () => {
  it("refuses another calendar of the same account with the engine's words, and keeps the event", async () => {
    await b.createEvent(draft());
    const [made] = (await b.listEvents(MON, NEXT_MON)).filter((e) => e.title === "Made-up move");
    await expect(b.updateEvent(made.id, draft({ calendarId: 2, title: "Moved" }), "this")).rejects.toThrow(
      "An event cannot move to another calendar here. Nothing was changed.",
    );
    await expect(b.updateEvent(made.id, draft({ calendarId: 4 }), "this")).rejects.toThrow("An event cannot move to another account's calendar.");
    expect((await b.getEvent(made.id)).calendarId).toBe(1);
    await b.updateEvent(made.id, draft({ title: "Made-up move, renamed" }), "this");
    expect((await b.getEvent(made.id)).title).toBe("Made-up move, renamed");
  });
});
