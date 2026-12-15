// Calendar switched on and off per account, how each account's calendars last synced, and the
// engine's live updates: "calendar-status" replaces the account's entry, "calendar-changed" reads
// the calendars and the shown range again.
import { backend, errorText } from "../backend";
import type { CalendarAccount } from "../backend/generated";
import { calendarLocale } from "./calendar";
import type { Slice } from "./types";

/** When a sync finished, for the status lines: "10:25" today, "9 Dec, 10:25" on another day. */
export function syncedAt(seconds: number, locale = calendarLocale()): string {
  const when = new Date(seconds * 1000);
  const today = when.toDateString() === new Date().toDateString();
  const time = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit" }).format(when);
  return today ? time : `${new Intl.DateTimeFormat(locale, { day: "numeric", month: "short" }).format(when)}, ${time}`;
}

export interface CalendarConnectSlice {
  /** The accounts with Calendar on, and how each last synced; null until first read. */
  calendarAccounts: CalendarAccount[] | null;
  /** Calendar being switched on: for a browser account, the consent the browser is asked for. */
  calendarConnecting: { accountId: number; requestId: string; browser: boolean; cancelling: boolean } | null;
  /** Why switching Calendar on failed last, for that account. */
  calendarConnectError: { accountId: number; text: string } | null;
  /** Reads the status, and from the first time on listens for the engine's updates. */
  loadCalendarAccounts: () => Promise<void>;
  /** Switches Calendar on; `server` is exactly what the user typed, or null. True once it is on. */
  connectCalendar: (accountId: number, server: string | null) => Promise<boolean>;
  /** Stops waiting for the browser; Calendar stays off. */
  cancelCalendarConnect: () => Promise<void>;
  /** Switches Calendar off: the account's calendars leave HankoMail; the server keeps them. */
  disconnectCalendar: (accountId: number) => Promise<void>;
  /** Switches desktop reminders on or off for an account whose Calendar is on. */
  setCalendarReminders: (accountId: number, on: boolean) => Promise<void>;
  /** Asks the engine for new events now: one account's, or every account's. */
  refreshCalendars: (accountId: number | null) => Promise<void>;
  /** The error banners' Retry: new events from the servers, and the shown range read again. */
  retryCalendar: () => void;
}

/** "calendar-changed" this close together, such as from each account's task in one refresh, reads the view once. */
const CHANGES_MS = 250;

// Older WebKit has getRandomValues but not randomUUID (as state/setup.ts).
const newRequestId = () => Array.from(crypto.getRandomValues(new Uint8Array(24)), (b) => b.toString(16).padStart(2, "0")).join("");

export const createCalendarConnect: Slice<CalendarConnectSlice> = (set, get) => {
  let listening = false;
  /** The calendars, and the shown range once the calendar has been opened. */
  const reread = () => {
    if (get().calendarAnchor !== null) return void get().openCalendar();
    void backend.listCalendars().then((calendars) => set({ calendars }), (e) => console.error("list_calendars", errorText(e)));
  };
  /** `reread` once for the changes of one round; a change after it has started reads again. */
  let soon: ReturnType<typeof setTimeout> | null = null;
  const rereadSoon = () => void (soon ??= setTimeout(() => ((soon = null), reread()), CHANGES_MS));
  const listen = () => {
    if (listening) return;
    listening = true;
    // Sent after every round: only an account whose Calendar is on has an entry to replace.
    backend.onCalendarStatus((account) =>
      set((s) => ({ calendarAccounts: s.calendarAccounts?.map((a) => (a.accountId === account.accountId ? account : a)) ?? null })),
    );
    backend.onCalendarChanged(rereadSoon);
  };
  return {
    calendarAccounts: null,
    calendarConnecting: null,
    calendarConnectError: null,

    loadCalendarAccounts: async () => {
      listen();
      try {
        set({ calendarAccounts: await backend.calendarStatus() });
      } catch (e) {
        console.error("calendar_status", errorText(e));
      }
    },

    connectCalendar: async (accountId, server) => {
      if (get().calendarConnecting) return false;
      const requestId = newRequestId();
      const browser = !!get().accounts.find((a) => a.id === accountId)?.oauth;
      set({ calendarConnecting: { accountId, requestId, browser, cancelling: false }, calendarConnectError: null });
      const mine = () => get().calendarConnecting?.requestId === requestId;
      try {
        const account = await backend.connectCalendar(accountId, server, requestId);
        const others = (get().calendarAccounts ?? []).filter((a) => a.accountId !== accountId);
        set({ calendarAccounts: [...others, account].sort((a, b) => a.accountId - b.accountId) });
        if (mine()) set({ calendarConnecting: null });
        // A refused Cancel may have left an error meanwhile; Calendar is on now.
        if (get().calendarConnectError?.accountId === accountId) set({ calendarConnectError: null });
        reread();
        return true;
      } catch (e) {
        // A wait abandoned with Cancel fails on its own; that is not an error to show.
        const abandoned = !mine() || !!get().calendarConnecting?.cancelling;
        if (mine()) set({ calendarConnecting: null });
        if (!abandoned) set({ calendarConnectError: { accountId, text: errorText(e) } });
        return false;
      }
    },

    cancelCalendarConnect: async () => {
      const waiting = get().calendarConnecting;
      if (!waiting || waiting.cancelling) return;
      set({ calendarConnecting: { ...waiting, cancelling: true } });
      const still = () => get().calendarConnecting?.requestId === waiting.requestId;
      try {
        await backend.oauthCancelSignIn(waiting.requestId);
        if (still()) set({ calendarConnecting: null });
      } catch (e) {
        // The engine is already saving the consent: keep waiting for it.
        if (still()) set({ calendarConnecting: { ...waiting, cancelling: false }, calendarConnectError: { accountId: waiting.accountId, text: errorText(e) } });
      }
    },

    disconnectCalendar: async (accountId) => {
      try {
        await backend.disconnectCalendar(accountId);
      } catch (e) {
        return get().showToast(errorText(e));
      }
      set((s) => {
        const gone = new Set(s.calendars.filter((c) => c.accountId === accountId).map((c) => c.id));
        const kept = <T extends { calendarId: number }>(events: T[]) => events.filter((e) => !gone.has(e.calendarId));
        return {
          calendarAccounts: (s.calendarAccounts ?? []).filter((a) => a.accountId !== accountId),
          calendars: s.calendars.filter((c) => !gone.has(c.id)),
          calendarEvents: kept(s.calendarEvents),
          upNext: kept(s.upNext),
          ...(s.eventDetails && gone.has(s.eventDetails.calendarId) ? { selectedEvent: null, eventDetails: null, relatedMail: [] } : {}),
        };
      });
      reread();
    },

    setCalendarReminders: async (accountId, on) => {
      const switched = (value: boolean) => (s: { calendarAccounts: CalendarAccount[] | null }) => ({
        calendarAccounts: s.calendarAccounts?.map((a) => (a.accountId === accountId ? { ...a, reminders: value } : a)) ?? null,
      });
      // The switch moves at once and goes back if the engine refuses.
      set(switched(on));
      try {
        await backend.setCalendarReminders(accountId, on);
      } catch (e) {
        set(switched(!on));
        get().showToast(errorText(e));
      }
    },

    refreshCalendars: async (accountId) => {
      try {
        await backend.refreshCalendars(accountId);
      } catch (e) {
        get().showToast(errorText(e));
      }
    },

    retryCalendar: () => {
      void get().refreshCalendars(null);
      void get().openCalendar();
    },
  };
};
