// The Today page's data: whose move it is, the day's meetings, and opening what it shows.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { CalendarEvent, MessageSummary } from "../types";
import { createAppStore } from "./index";

const row = (id: number, focused: boolean): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: `Sender ${id}`, fromAddress: `s${id}@x`, to: "me", subject: `Subject ${id}`, preview: "",
  date: 1_000_000 - id, unread: true, flagged: false, pinned: false, focused, hasAttachment: false, categories: [], snoozedUntil: null, auth: null,
});
const midnight = () => Math.floor(new Date(new Date().setHours(0, 0, 0, 0)).getTime() / 1000);
const event = (id: number, startUtc: number, status: CalendarEvent["status"] = "confirmed") => ({ id, title: `Event ${id}`, startUtc, status }) as CalendarEvent;

afterEach(() => vi.restoreAllMocks());

beforeEach(() => {
  // Four newer newsletters, then a person's message: the inbox as the engine lists it.
  const inbox = [row(1, false), row(2, false), row(3, false), row(4, false), row(5, true)];
  vi.spyOn(backend, "listMessages").mockImplementation(async (folder, focused, limit) =>
    folder === -1 ? inbox.filter((m) => focused === null || m.focused === focused).slice(0, limit) : []);
  vi.spyOn(backend, "listMessageIds").mockResolvedValue([]);
  vi.spyOn(backend, "messageKinds").mockResolvedValue([]);
  vi.spyOn(backend, "listEvents").mockResolvedValue([event(1, midnight() + 10 * 3600), event(2, midnight() + 11 * 3600, "cancelled"), event(3, midnight() + 30 * 3600)]);
});

describe("today", () => {
  it("finds the person waiting on you behind newer newsletters with Focused Inbox off", async () => {
    const store = createAppStore();
    store.setState({ settings: { ...store.getState().settings, focused_inbox: "off" } });
    await store.getState().loadToday();
    expect(store.getState().today?.yourMove.map((m) => m.id)).toEqual([5]);
  });

  it("counts everyone waiting, not only the four it shows", async () => {
    const store = createAppStore();
    const ids = (n: number) => Array.from({ length: n }, (_, i) => i + 1);
    vi.spyOn(backend, "listMessageIds").mockImplementation(async (folder, focused, only) =>
      folder === -1 && focused === true && only === "your_move" ? ids(6) : folder === -10 ? ids(5) : []);
    await store.getState().loadToday();
    expect(backend.listMessages).toHaveBeenCalledWith(-1, true, 4, 0, "your_move");
    expect(store.getState().today?.counts).toEqual({ yourMove: 6, theirMove: 5 });
  });

  it("puts today's meetings on the line from the calendar, leaving out cancelled ones", async () => {
    const store = createAppStore();
    await store.getState().loadToday();
    expect(store.getState().today?.meetings.map((e) => e.id)).toEqual([1]);
  });

  it("opens a meeting in the calendar", async () => {
    const store = createAppStore();
    vi.spyOn(backend, "getEvent").mockReturnValue(new Promise(() => {}));
    store.getState().openEventFromToday(1);
    expect(store.getState().view).toBe("calendar");
    expect(store.getState().selectedEvent).toBe(1);
  });

  it("opens a message on the Focused tab, whatever tab was left open", async () => {
    const store = createAppStore();
    vi.spyOn(backend, "getMessage").mockReturnValue(new Promise(() => {}));
    store.setState({ settings: { ...store.getState().settings, focused_inbox: "on" } });
    store.getState().setTab("other");
    void store.getState().openFromToday(5);
    expect(store.getState().tab).toBe("focused");
  });
});
