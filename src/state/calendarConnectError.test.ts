// Calendar switched on: an earlier failure does not outlive a success.
import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { CalendarAccount } from "../backend/generated";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

it("clears the error a refused Cancel left once switching Calendar on succeeds", async () => {
  const store = createAppStore();
  let answer: (a: CalendarAccount) => void = () => {};
  vi.spyOn(backend, "connectCalendar").mockReturnValue(new Promise((done) => (answer = done)));
  vi.spyOn(backend, "oauthCancelSignIn").mockRejectedValue("The consent is already being saved.");
  vi.spyOn(backend, "listCalendars").mockResolvedValue([]);
  const connecting = store.getState().connectCalendar(1, null);
  await store.getState().cancelCalendarConnect();
  expect(store.getState().calendarConnectError?.text).toBe("The consent is already being saved.");
  answer({ accountId: 1, source: "google", server: null, lastSynced: null, error: null, reconnect: false, reminders: true });
  expect(await connecting).toBe(true);
  expect(store.getState().calendarConnectError).toBeNull();
});
