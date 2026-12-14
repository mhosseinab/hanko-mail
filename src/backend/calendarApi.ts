// The interface to the engine's calendars: what is kept on this computer, answering invitations,
// creating, changing and deleting events, and switching Calendar on and off per account. Part of
// Backend (api.ts).
import type { CalendarEvent, CalendarInfo, EventDraft, WriteScope } from "../types";
import type { CalendarAccount, EventResponse } from "./generated";
import type { Unsubscribe } from "./api";

/** An answer to an invitation: Yes, Maybe or No. */
export type Rsvp = Exclude<EventResponse, "needs-action">;

/** Calendars and their events, as kept on this computer. */
export interface CalendarApi {
  listCalendars(): Promise<CalendarInfo[]>;
  /** Events of shown calendars overlapping [fromUtc, toUtc), by start; all-day ones come widened by a day on each side. */
  listEvents(fromUtc: number, toUtc: number): Promise<CalendarEvent[]>;
  setCalendarShown(calendarId: number, shown: boolean): Promise<void>;
  /** One event with its guests, organizer first; an HTML description comes sanitised as mail is. */
  getEvent(eventId: number): Promise<CalendarEvent>;
  /** Answers an invitation Yes, Maybe or No. Kept on this computer for now (S15B sends it to the provider). */
  respondToEvent(eventId: number, response: Rsvp): Promise<void>;
  /** Creates an event; the draft is checked as the engine checks it. Until S15B sends writes to the
   * provider, the engine answers "Calendar is not connected"; the sample backend applies it here. */
  createEvent(draft: EventDraft): Promise<void>;
  /** Changes this instance of an event, or its whole series, to the draft; answered as createEvent. */
  updateEvent(eventId: number, draft: EventDraft, scope: WriteScope): Promise<void>;
  /** Deletes this instance of an event, or its whole series; answered as createEvent. */
  deleteEvent(eventId: number, scope: WriteScope): Promise<void>;
  /** The accounts with Calendar switched on, and how each last synced. */
  calendarStatus(): Promise<CalendarAccount[]>;
  /** Switches Calendar on: Google and Microsoft ask for the calendar in the browser, cancelled with
   * oauthCancelSignIn(requestId); a password account finds its CalDAV server, at `server` when the
   * user typed one. */
  connectCalendar(accountId: number, server: string | null, requestId: string): Promise<CalendarAccount>;
  /** Switches Calendar off and removes the account's calendars from this computer; the server keeps them. */
  disconnectCalendar(accountId: number): Promise<void>;
  /** Switches desktop reminders on or off for an account whose Calendar is on. */
  setCalendarReminders(accountId: number, on: boolean): Promise<void>;
  /** Refreshes one account's calendars now, or every account's; how it went comes as onCalendarStatus. */
  refreshCalendars(accountId: number | null): Promise<void>;
  /** An account's calendars or their events changed ("calendar-changed"). */
  onCalendarChanged(listener: (accountId: number) => void): Unsubscribe;
  /** How an account's calendars last synced, after every refresh ("calendar-status"). */
  onCalendarStatus(listener: (account: CalendarAccount) => void): Unsubscribe;
}
