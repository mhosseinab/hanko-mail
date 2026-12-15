// S10: opening the event dialog, saving a new or changed event, and deleting one, on the sample backend.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { SAMPLE_NOW } from "../backend/sample/clock";
import { createAppStore } from "./index";

beforeEach(() => vi.useFakeTimers({ toFake: ["Date"], now: SAMPLE_NOW }));
afterEach(() => (vi.useRealTimers(), vi.restoreAllMocks()));

async function ready() {
  const store = createAppStore();
  await store.getState().openCalendar();
  return store;
}

describe("event dialog slice", () => {
  it("New event starts at the next whole hour, an hour long, in the first writable calendar", async () => {
    const store = await ready();
    store.getState().openNewEvent();
    const f = store.getState().eventDialog!.form;
    expect([f.start.day, f.start.minutes, f.end.minutes, f.allDay]).toEqual(["2026-12-10", 11 * 60, 12 * 60, false]);
    expect(store.getState().calendars.find((c) => c.id === f.calendarId)!.name).toBe("Personal");
  });

  it("a slot opens the dialog at that time; saving adds the event and closes the dialog", async () => {
    const store = await ready();
    store.getState().openNewEvent({ start: { day: "2026-12-10", minutes: 8 * 60 } });
    const form = { ...store.getState().eventDialog!.form, title: "Early call" };
    expect(form.end.minutes).toBe(9 * 60);
    expect(await store.getState().saveEvent(form, "this")).toBeNull();
    expect(store.getState().eventDialog).toBeNull();
    await vi.waitFor(() => expect(store.getState().calendarEvents.some((e) => e.title === "Early call")).toBe(true));
  });

  it("a refused draft keeps the dialog open and says why", async () => {
    const store = await ready();
    store.getState().openNewEvent();
    const form = store.getState().eventDialog!.form;
    expect(await store.getState().saveEvent({ ...form, end: form.start }, "this")).toBe("The end must be after the start.");
    expect(store.getState().eventDialog).not.toBeNull();
  });

  it("Edit opens the selected event; saving changes it; Delete removes it", async () => {
    const store = await ready();
    const id = (await backend.listEvents(0, 2 ** 31)).find((e) => e.title === "Gym")!.id;
    store.getState().selectEvent(id);
    await vi.waitFor(() => expect(store.getState().eventDetails).not.toBeNull());
    store.getState().openEditEvent();
    const dialog = store.getState().eventDialog!;
    expect([dialog.eventId, dialog.form.title, dialog.repeating]).toEqual([id, "Gym", false]);
    expect(await store.getState().saveEvent({ ...dialog.form, title: "Gym and swim" }, "this")).toBeNull();
    expect((await backend.getEvent(id)).title).toBe("Gym and swim");
    await store.getState().deleteEvent("this");
    expect(store.getState().selectedEvent).toBeNull();
    await expect(backend.getEvent(id)).rejects.toThrow();
  });

  it("Edit does nothing before the selected event's details arrive, or while they are another event's", async () => {
    const store = await ready();
    const events = await backend.listEvents(0, 2 ** 31);
    const [first, other] = [events[0].id, events[1].id];
    store.getState().selectEvent(first);
    expect(store.getState().eventDetails).toBeNull();
    store.getState().openEditEvent();
    expect(store.getState().eventDialog).toBeNull();
    await vi.waitFor(() => expect(store.getState().eventDetails?.id).toBe(first));
    store.setState({ selectedEvent: other });
    store.getState().openEditEvent();
    expect(store.getState().eventDialog).toBeNull();
  });
});
