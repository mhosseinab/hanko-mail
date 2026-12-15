// Calendar switched on and off per account in the sample backend. Personal (Gmail) and Work
// (Outlook) start with Calendar on, last synced at 10:25. Switching it on for a browser account
// waits a moment for "the browser", which oauthCancelSignIn cancels, as the engine's consent does;
// a password account's CalDAV server is only reached by the desktop app. Switching it off takes the
// account's calendars out of the list (sample/calendar.ts). A refresh sends "calendar-status" and
// "calendar-changed" for each account, as the engine's calendar task does after every round.
// Reminders switch per account, only where Calendar is on.
import type { Backend } from "../index";
import type { CalendarAccount } from "../generated";
import { accountCalendars } from "./calendar";
import { at } from "./clock";
import { accounts, PERSONAL, WORK } from "./data";
import { desktopOnly } from "./state";

type ConnectApi = Pick<Backend, "calendarStatus" | "connectCalendar" | "disconnectCalendar" | "refreshCalendars" | "setCalendarReminders" | "onCalendarChanged" | "onCalendarStatus" | "oauthCancelSignIn">;

/** How long the sample's browser takes to allow calendar access. */
const BROWSER_MS = 1500;
/** What the engine says once an account's calendar access has ended (src-tauri/src/sessions.rs). */
const RECONNECT = "The calendar's access for this account has ended. Reconnect calendar and allow it again.";

const entry = (accountId: number, source: CalendarAccount["source"], lastSynced: number | null): CalendarAccount => ({
  accountId, source, server: null, lastSynced, error: null, reconnect: false, reminders: true,
});
const status: CalendarAccount[] = [entry(PERSONAL, "google", at(0, 10, 25)), entry(WORK, "microsoft", at(0, 10, 25))];

const changedListeners = new Set<(accountId: number) => void>();
const statusListeners = new Set<(account: CalendarAccount) => void>();
const changed = (accountId: number) => changedListeners.forEach((l) => l(accountId));
/** Browser waits by request id; calling one cancels it. */
const waiting = new Map<string, () => void>();

function browser(requestId: string): Promise<void> {
  return new Promise((done, fail) => {
    const timer = setTimeout(() => (waiting.delete(requestId), done()), BROWSER_MS);
    waiting.set(requestId, () => (clearTimeout(timer), waiting.delete(requestId), fail(new Error("Sign-in was cancelled."))));
  });
}

export const calendarConnect: ConnectApi = {
  calendarStatus: async () => status.map((a) => ({ ...a })),
  connectCalendar: async (accountId, _server, requestId) => {
    const account = accounts.find((a) => a.id === accountId);
    if (!account) throw new Error("This account was removed.");
    if (!account.oauth) throw desktopOnly("Calendar over CalDAV");
    await browser(requestId);
    const on = entry(accountId, account.kind === "gmail" ? "google" : "microsoft", Math.floor(Date.now() / 1000));
    status.splice(0, status.length, ...[...status.filter((a) => a.accountId !== accountId), on].sort((a, b) => a.accountId - b.accountId));
    accountCalendars(accountId, true);
    changed(accountId);
    return { ...on };
  },
  disconnectCalendar: async (accountId) => {
    status.splice(0, status.length, ...status.filter((a) => a.accountId !== accountId));
    accountCalendars(accountId, false);
  },
  refreshCalendars: async (accountId) => {
    for (const a of status.filter((s) => accountId === null || s.accountId === accountId)) {
      // A lost grant stays lost until the account is reconnected.
      if (!a.reconnect) Object.assign(a, { lastSynced: Math.floor(Date.now() / 1000), error: null });
      statusListeners.forEach((l) => l({ ...a }));
      changed(a.accountId);
    }
  },
  setCalendarReminders: async (accountId, on) => {
    const found = status.find((a) => a.accountId === accountId);
    if (!found) throw new Error("Calendar is not on for this account.");
    found.reminders = on;
  },
  onCalendarChanged: (listener) => (changedListeners.add(listener), () => void changedListeners.delete(listener)),
  onCalendarStatus: (listener) => (statusListeners.add(listener), () => void statusListeners.delete(listener)),
  oauthCancelSignIn: async (requestId) => waiting.get(requestId)?.(),
};

/** For the screens: the account's calendar access has ended, and it says so. */
export function sampleLostGrant(accountId: number): void {
  const found = status.find((a) => a.accountId === accountId);
  if (found) Object.assign(found, { reconnect: true, error: RECONNECT });
}

/** For the screens: a third account, on IMAP, with Calendar off. */
export function sampleImapAccount(): void {
  if (accounts.some((a) => a.id === 3)) return;
  const server = (host: string, port: number) => ({ host, port, security: "tls" as const, username: "alex@fastmail.example" });
  accounts.push({ id: 3, address: "alex@fastmail.example", name: "Home", displayName: "Alex Morgan", kind: "imap", authServer: null, oauth: false, imap: server("imap.fastmail.example", 993), smtp: server("smtp.fastmail.example", 465) });
}
