// The event dialog (frames 33 and 33b): a new event, or a change to the selected one, and deleting
// that one. The form's maths and checks are in src/lib/calendar/draft; the writes go to CalendarApi.
import { backend, errorText } from "../backend";
import { rangeWindow, wallClock, type Day } from "../lib/calendar/dates";
import { blankForm, draftProblem, formOf, toDraft, type EventForm, type Slot } from "../lib/calendar/draft";
import type { CalendarEvent, WriteScope } from "../types";
import type { Slice } from "./types";

/** A new event lasts an hour unless dragged longer. */
const NEW_MINUTES = 60;
const HOUR = 3_600_000;
const systemZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;

export interface EventDialogSlice {
  /** The open dialog: a new event (eventId null) or a change to `eventId`; null when closed. */
  eventDialog: { eventId: number | null; repeating: boolean; form: EventForm } | null;
  /** A new event: at `start` (to `end` when dragged), else at the next whole hour. */
  openNewEvent: (at?: { start: Slot; end?: Slot }) => void;
  /** Changes the selected event, once its details have arrived. */
  openEditEvent: () => void;
  closeEventDialog: () => void;
  /** Writes the form; `scope` says what a change to a repeating event reaches. Null when it was
   * saved (the dialog closes), else why not (the dialog stays). */
  saveEvent: (form: EventForm, scope: WriteScope) => Promise<string | null>;
  /** Deletes the selected event, or its whole series. */
  deleteEvent: (scope: WriteScope) => Promise<void>;
  /** The events of one day on a clock in `zone`, for the dialog's day panel; none when they cannot be listed. */
  listDayEvents: (day: Day, zone: string) => Promise<CalendarEvent[]>;
}

export const createEventDialog: Slice<EventDialogSlice> = (set, get) => {
  const refresh = () => void (get().loadEvents(), get().loadUpNext());
  return {
    eventDialog: null,

    openNewEvent: (at) => {
      const writable = get().calendars.filter((c) => !c.readOnly);
      const calendar = writable.find((c) => c.shown) ?? writable[0];
      if (!calendar) return get().showToast("None of your calendars can take new events.");
      const zone = systemZone();
      const start = at?.start ?? wallClock(Math.ceil(Date.now() / HOUR) * HOUR, zone);
      const form = blankForm(start, NEW_MINUTES, zone, calendar.id);
      set({ eventDialog: { eventId: null, repeating: false, form: at?.end ? { ...form, end: at.end } : form } });
    },

    openEditEvent: () => {
      // From the details only: the list's copy has no guests or description, and its title may be
      // the "(No title)" it is shown with.
      const { selectedEvent: id, eventDetails: event } = get();
      if (!event || id === null || event.id !== id) return;
      set({ eventDialog: { eventId: id, repeating: event.seriesId !== null, form: formOf(event, systemZone()) } });
    },

    closeEventDialog: () => set({ eventDialog: null }),

    saveEvent: async (form, scope) => {
      const open = get().eventDialog;
      const draft = toDraft(form);
      const problem = draftProblem(draft, get().calendars.find((c) => c.id === draft.calendarId));
      if (problem) return problem;
      try {
        if (open?.eventId == null) await backend.createEvent(draft);
        else await backend.updateEvent(open.eventId, draft, scope);
      } catch (e) {
        return errorText(e);
      }
      set({ eventDialog: null });
      get().showToast(open?.eventId == null ? "Event created" : "Event saved");
      if (open?.eventId != null && get().selectedEvent === open.eventId) get().selectEvent(open.eventId);
      refresh();
      return null;
    },

    deleteEvent: async (scope) => {
      const id = get().selectedEvent;
      if (id === null) return;
      try {
        await backend.deleteEvent(id, scope);
      } catch (e) {
        return get().showToast(errorText(e));
      }
      get().selectEvent(null);
      get().showToast("Event deleted");
      refresh();
    },

    listDayEvents: async (day, zone) => {
      const { fromUtc, toUtc } = rangeWindow([day], zone);
      const shown = new Set(get().calendars.filter((c) => c.shown).map((c) => c.id));
      return backend.listEvents(fromUtc, toUtc).then((all) => all.filter((e) => shown.has(e.calendarId)), () => []);
    },
  };
};
