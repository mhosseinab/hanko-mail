// Calendar reminders switched per account: the switch moves at once, and goes back when refused.
import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { CalendarAccount } from "../backend/generated";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

const entry = (accountId: number): CalendarAccount => ({ accountId, source: "google", server: null, lastSynced: null, error: null, reconnect: false, reminders: true });

it("switches one account's reminders and keeps the others", async () => {
  const store = createAppStore();
  store.setState({ calendarAccounts: [entry(1), entry(2)] });
  const set = vi.spyOn(backend, "setCalendarReminders").mockResolvedValue();
  await store.getState().setCalendarReminders(2, false);
  expect(set).toHaveBeenCalledWith(2, false);
  expect(store.getState().calendarAccounts?.map((a) => a.reminders)).toEqual([true, false]);
});

it("puts the switch back and says why when the engine refuses", async () => {
  const store = createAppStore();
  store.setState({ calendarAccounts: [entry(1)] });
  vi.spyOn(backend, "setCalendarReminders").mockRejectedValue("Calendar is not on for this account.");
  const toast = vi.spyOn(store.getState(), "showToast");
  await store.getState().setCalendarReminders(1, false);
  expect(store.getState().calendarAccounts?.[0].reminders).toBe(true);
  expect(toast).toHaveBeenCalledWith("Calendar is not on for this account.");
});
