// The calendar: the days shown and how (day, week, month or agenda), the calendars with their shown
// flags, the events of those days, the selected event and how loading went. Date maths comes from
// src/lib/calendar; the data from CalendarApi. Nothing here is saved in the settings.
import { backend, errorText, type Rsvp } from "../backend";
import { addDays, firstDayOfWeek, monthWeeks, rangeWindow, today, weekDays, type Day } from "../lib/calendar/dates";
import { dayLabel, rangeLabel } from "../lib/calendar/format";
import { authProblem } from "../lib/privacy";
import type { CalendarEvent, CalendarInfo, MessageSummary } from "../types";
import type { Slice } from "./types";

export type CalendarMode = "day" | "week" | "month" | "agenda";
export type { Rsvp };
/** Agenda lists this many days from its first one. */
const AGENDA_DAYS = 30;
/** "Up next" shows this many events, looked for this many days ahead. */
const UP_NEXT = 4;
const UP_NEXT_DAYS = 60;
/** Related mail: from the organizer, naming the event in its subject, in the last this many days. */
const RELATED_DAYS = 30;

/** The computer's time zone and language, which the views are drawn in. */
const calendarZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;
export const calendarLocale = () => (typeof navigator === "undefined" ? "en-US" : navigator.language);
/** The day it is now, in the computer's time zone. */
export const currentDay = () => today(Date.now(), calendarZone());

/** The same day of the month `by` months on, or the month's last day when it is shorter. */
function addMonths(day: Day, by: number): Day {
  const [y, m, d] = day.split("-").map(Number);
  const first = new Date(Date.UTC(y, m - 1 + by, 1));
  const last = new Date(Date.UTC(first.getUTCFullYear(), first.getUTCMonth() + 1, 0)).getUTCDate();
  return addDays(first.toISOString().slice(0, 10), Math.min(d, last) - 1);
}

/** The days a mode shows around `anchor`, and the toolbar's title for them; the agenda shows `agendaDays`. */
export function calendarRange(mode: CalendarMode, anchor: Day, locale = calendarLocale(), agendaDays = AGENDA_DAYS): { days: Day[]; title: string } {
  const firstDay = firstDayOfWeek(locale);
  if (mode === "day") return { days: [anchor], title: dayLabel(anchor, locale) };
  if (mode === "week") {
    const days = weekDays(anchor, firstDay);
    return { days, title: rangeLabel(days[0], days[6], locale) };
  }
  if (mode === "month") {
    const title = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric", timeZone: "UTC" }).format(Date.parse(`${anchor}T00:00:00Z`));
    return { days: monthWeeks(anchor, firstDay).flat(), title };
  }
  const days = Array.from({ length: agendaDays }, (_, i) => addDays(anchor, i));
  return { days, title: rangeLabel(days[0], days[agendaDays - 1], locale) };
}

/** The mode the calendar shows: the chosen one, or the agenda in a narrow window, which keeps the
 * chosen one for when the window is wide again. */
export const shownCalendarMode = (s: { narrow: boolean; calendarMode: CalendarMode }): CalendarMode => (s.narrow ? "agenda" : s.calendarMode);

/** The anchor one period later (`by` 1) or earlier (-1). */
function stepped(mode: CalendarMode, anchor: Day, by: 1 | -1): Day {
  if (mode === "month") return addMonths(anchor, by);
  return addDays(anchor, by * (mode === "day" ? 1 : mode === "week" ? 7 : AGENDA_DAYS));
}

export interface CalendarSlice {
  /** The mode chosen; a narrow window shows the agenda whatever it is (shownCalendarMode). */
  calendarMode: CalendarMode;
  /** The day the shown range is built around; null until the calendar first opens on today. */
  calendarAnchor: Day | null;
  /** How many days the agenda lists from its anchor: 30, and 30 more for each "Load more". */
  agendaDays: number;
  /** Every calendar of every account, shown or not. */
  calendars: CalendarInfo[];
  /** The events of the shown range, from the shown calendars. */
  calendarEvents: CalendarEvent[];
  selectedEvent: number | null;
  /** The selected event with its guests; null until it has arrived. */
  eventDetails: CalendarEvent | null;
  /** Mail about the selected event: from its organizer, with its title in the subject, newest first. */
  relatedMail: MessageSummary[];
  calendarStatus: "idle" | "loading" | "ready" | "error";
  /** The next timed events that start from now, whatever range is shown. */
  upNext: CalendarEvent[];
  /** The last listing for "Up next" failed. */
  upNextFailed: boolean;
  /** Loads the calendars, the shown range's events, "Up next" and each account's sync status; opens on today the first time. */
  openCalendar: () => Promise<void>;
  loadEvents: () => Promise<void>;
  loadUpNext: () => Promise<void>;
  /** For the mail's Up next bar: the calendars (their colours, and where a new event goes) and Up next. */
  openUpNext: () => Promise<void>;
  setCalendarMode: (mode: CalendarMode) => void;
  /** One period later (1) or earlier (-1). */
  stepCalendar: (by: 1 | -1) => void;
  calendarToday: () => void;
  /** Moves the range to the one holding `day`, in the same mode. */
  showDay: (day: Day) => void;
  setCalendarShown: (calendarId: number, shown: boolean) => Promise<void>;
  /** The agenda's "Load more": 30 days more after the last one listed. */
  loadMoreAgenda: () => Promise<void>;
  /** Selects an event (null: none) and loads its details and related mail. */
  selectEvent: (id: number | null) => void;
  /** Answers the selected event's invitation; the details and the views follow. */
  respondToEvent: (response: Rsvp) => Promise<void>;
}

/** An event without a title is shown as "(No title)", as Google shows it. */
const named = (events: CalendarEvent[]) => events.map((e) => (e.title.trim() ? e : { ...e, title: "(No title)" }));

/** Answers to an older request are dropped when a newer one was made meanwhile. */
let loads = 0;
/** The same for "Up next". */
let upNextLoads = 0;

/** Mail from the organizer, in the event's account, from the last 30 days, whose subject holds the
 * title, outside Junk and Trash, and not from a sender the account's mail server could not confirm
 * (`authServer`). The title is searched as plain words: its colons and quotes are dropped, so
 * "in:trash" or "from:" in it are text, not search operators. */
async function relatedMail(e: CalendarEvent, accountId: number | null, authServer: (accountId: number) => string | null | undefined): Promise<MessageSummary[]> {
  const title = e.title.trim().toLowerCase();
  const from = e.organizer.toLowerCase();
  const words = e.title.replace(/[:"]/g, " ").trim();
  if (!title || !from || !words) return [];
  const after = Math.floor(Date.now() / 1000) - RELATED_DAYS * 86400;
  const [found, folders] = await Promise.all([backend.search(words, { accountId, hasAttachment: false, date: "custom", after, before: null }), backend.listFolders()]);
  const away = new Set(folders.filter((f) => f.role === "junk" || f.role === "trash").map((f) => f.id));
  return found.filter((m) => !away.has(m.folderId) && m.fromAddress.toLowerCase() === from && m.subject.toLowerCase().includes(title) && !authProblem(m.auth, authServer(m.accountId)));
}

export const createCalendar: Slice<CalendarSlice> = (set, get) => {
  /** This store's last listing of the calendars failed: the events arriving later do not hide it. */
  let listFailed = false;
  const moveTo = (calendarAnchor: Day, calendarMode = get().calendarMode) => {
    set({ calendarAnchor, calendarMode, agendaDays: AGENDA_DAYS, selectedEvent: null, eventDetails: null, relatedMail: [] });
    void get().loadEvents();
  };
  return {
    calendarMode: "month",
    calendarAnchor: null,
    agendaDays: AGENDA_DAYS,
    calendars: [],
    calendarEvents: [],
    selectedEvent: null,
    eventDetails: null,
    relatedMail: [],
    calendarStatus: "idle",
    upNext: [],
    upNextFailed: false,

    openCalendar: async () => {
      if (get().calendarAnchor === null) set({ calendarAnchor: currentDay() });
      listFailed = false;
      const list = backend.listCalendars().then((calendars) => set({ calendars }), () => ((listFailed = true), set({ calendarStatus: "error" })));
      await Promise.all([list, get().loadEvents(), get().loadUpNext(), get().loadCalendarAccounts()]);
    },

    loadEvents: async () => {
      const anchor = get().calendarAnchor ?? currentDay();
      const { fromUtc, toUtc } = rangeWindow(calendarRange(shownCalendarMode(get()), anchor, undefined, get().agendaDays).days, calendarZone());
      const load = ++loads;
      set({ calendarStatus: listFailed ? "error" : "loading" });
      try {
        const calendarEvents = named(await backend.listEvents(fromUtc, toUtc));
        if (load === loads) set({ calendarEvents, calendarStatus: listFailed ? "error" : "ready" });
      } catch (e) {
        console.error("list_events", errorText(e));
        if (load === loads) set({ calendarStatus: "error" });
      }
    },

    loadUpNext: async () => {
      const now = Math.floor(Date.now() / 1000);
      const load = ++upNextLoads;
      try {
        const events = named(await backend.listEvents(now, now + UP_NEXT_DAYS * 86400));
        if (load !== upNextLoads) return;
        const upNext = events
          .filter((e) => e.startUtc !== null && e.startUtc >= now && e.status !== "cancelled")
          .sort((a, b) => (a.startUtc as number) - (b.startUtc as number))
          .slice(0, UP_NEXT);
        set({ upNext, upNextFailed: false });
      } catch (e) {
        console.error("list_events", errorText(e));
        if (load === upNextLoads) set({ upNext: [], upNextFailed: true });
      }
    },

    openUpNext: async () => {
      const list = backend.listCalendars().then((calendars) => set({ calendars }), () => undefined);
      await Promise.all([list, get().loadUpNext()]);
    },

    // A narrow window has no view switch: it shows the agenda only.
    setCalendarMode: (mode) => void (!get().narrow && moveTo(get().calendarAnchor ?? currentDay(), mode)),
    stepCalendar: (by) => moveTo(stepped(shownCalendarMode(get()), get().calendarAnchor ?? currentDay(), by)),
    calendarToday: () => moveTo(currentDay()),
    showDay: (day) => moveTo(day),

    setCalendarShown: async (calendarId, shown) => {
      const flip = (to: boolean) => set((s) => ({ calendars: s.calendars.map((c) => (c.id === calendarId ? { ...c, shown: to } : c)) }));
      flip(shown);
      try {
        await backend.setCalendarShown(calendarId, shown);
        await get().loadEvents();
      } catch (e) {
        flip(!shown);
        get().showToast(errorText(e));
      }
    },

    loadMoreAgenda: () => {
      set((s) => ({ agendaDays: s.agendaDays + AGENDA_DAYS }));
      return get().loadEvents();
    },

    selectEvent: (selectedEvent) => {
      set({ selectedEvent, eventDetails: null, relatedMail: [] });
      if (selectedEvent === null) return;
      const still = () => get().selectedEvent === selectedEvent;
      void backend.getEvent(selectedEvent).then(
        async (eventDetails) => {
          if (!still()) return;
          set({ eventDetails });
          const accountId = get().calendars.find((c) => c.id === eventDetails.calendarId)?.accountId ?? null;
          const server = (id: number) => get().accounts.find((a) => a.id === id)?.authServer;
          const mail = await relatedMail(eventDetails, accountId, server).catch(() => []);
          if (still()) set({ relatedMail: mail });
        },
        (e) => still() && (set({ selectedEvent: null }), get().showToast(errorText(e))),
      );
    },

    respondToEvent: async (response) => {
      const id = get().selectedEvent;
      if (id === null) return;
      try {
        await backend.respondToEvent(id, response);
        const eventDetails = await backend.getEvent(id);
        if (get().selectedEvent === id) set({ eventDetails });
        void get().loadEvents();
      } catch (e) {
        get().showToast(errorText(e));
      }
    },
  };
};
