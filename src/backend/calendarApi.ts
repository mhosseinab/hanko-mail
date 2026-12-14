// The interface to the engine's calendars: what is kept on this computer, answering invitations,
// and creating, changing and deleting events. Part of Backend (api.ts).
import type { CalendarEvent, CalendarInfo, EventDraft, WriteScope } from "../types";
import type { EventResponse } from "./generated";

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
}
