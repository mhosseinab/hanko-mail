// Calendar switched on per account: the status the engine sends, and its live updates.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { CalendarAccount } from "../backend/generated";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

const entry = (accountId: number, more: Partial<CalendarAccount> = {}): CalendarAccount => ({
  accountId, source: "google", server: null, lastSynced: 1_000, error: null, reconnect: false, reminders: true, ...more,
});

/** A store whose status and change listeners the test calls itself. */
async function listening(accounts: CalendarAccount[]) {
  let status: (a: CalendarAccount) => void = () => {};
  let changed: (id: number) => void = () => {};
  vi.spyOn(backend, "calendarStatus").mockResolvedValue(accounts);
  vi.spyOn(backend, "onCalendarStatus").mockImplementation((l) => ((status = l), () => {}));
  vi.spyOn(backend, "onCalendarChanged").mockImplementation((l) => ((changed = l), () => {}));
  const store = createAppStore();
  await store.getState().loadCalendarAccounts();
  return { store, status: (a: CalendarAccount) => status(a), changed: (id: number) => changed(id) };
}

describe("calendar connect slice", () => {
  it("replaces an account's status in place on calendar-status, and ignores an account that is off", async () => {
    const { store, status } = await listening([entry(1), entry(2, { source: "microsoft" })]);
    status(entry(1, { error: "The calendar server did not answer.", lastSynced: 2_000 }));
    expect(store.getState().calendarAccounts).toEqual([entry(1, { error: "The calendar server did not answer.", lastSynced: 2_000 }), entry(2, { source: "microsoft" })]);
    status(entry(7));
    expect(store.getState().calendarAccounts?.map((a) => a.accountId)).toEqual([1, 2]);
  });

  it("listens once however often the status is read", async () => {
    const { store } = await listening([entry(1)]);
    await store.getState().loadCalendarAccounts();
    expect(backend.onCalendarStatus).toHaveBeenCalledTimes(1);
    expect(backend.onCalendarChanged).toHaveBeenCalledTimes(1);
  });

  it("re-reads the calendars and the shown range on calendar-changed", async () => {
    const { store, changed } = await listening([entry(1)]);
    await store.getState().openCalendar();
    const calendars = vi.spyOn(backend, "listCalendars");
    const events = vi.spyOn(backend, "listEvents");
    changed(1);
    await vi.waitFor(() => expect(calendars).toHaveBeenCalledTimes(1));
    expect(events).toHaveBeenCalled();
  });

  it("reads the view once for the calendar-changed of several accounts in one round, and again for a later one", async () => {
    const { store, changed } = await listening([entry(1), entry(2, { source: "microsoft" })]);
    await store.getState().openCalendar();
    const calendars = vi.spyOn(backend, "listCalendars");
    const events = vi.spyOn(backend, "listEvents");
    changed(1);
    changed(2);
    changed(1);
    await vi.waitFor(() => expect(calendars).toHaveBeenCalledTimes(1));
    await vi.waitFor(() => expect(store.getState().calendarStatus).toBe("ready"));
    await new Promise((done) => setTimeout(done, 400));
    // Once: the calendars, the shown range and "Up next".
    expect(calendars).toHaveBeenCalledTimes(1);
    expect(events).toHaveBeenCalledTimes(2);
    // A change after that round is read too: the view never stays behind.
    changed(2);
    await vi.waitFor(() => expect(calendars).toHaveBeenCalledTimes(2));
    await vi.waitFor(() => expect(events).toHaveBeenCalledTimes(4));
  });

  it("drops an account's calendars and events when Calendar is switched off", async () => {
    const { store } = await listening([entry(1), entry(2, { source: "microsoft" })]);
    await store.getState().openCalendar();
    const off = vi.spyOn(backend, "disconnectCalendar").mockResolvedValue();
    vi.spyOn(backend, "listCalendars").mockResolvedValue(store.getState().calendars.filter((c) => c.accountId !== 2));
    vi.spyOn(backend, "calendarStatus").mockResolvedValue([entry(1)]);
    await store.getState().disconnectCalendar(2);
    expect(off).toHaveBeenCalledWith(2);
    expect(store.getState().calendarAccounts?.map((a) => a.accountId)).toEqual([1]);
    expect(store.getState().calendars.some((c) => c.accountId === 2)).toBe(false);
  });
});
