// The calendar slice on the sample backend: moving the range, and the shown flags.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { SAMPLE_NOW } from "../backend/sample/clock";
import { calendarRange, createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

describe("calendar slice", () => {
  it("steps a month to the same day, or the month's last when it is shorter", () => {
    const store = createAppStore();
    store.setState({ calendarAnchor: "2027-01-31", calendarMode: "month" });
    store.getState().stepCalendar(1);
    expect(store.getState().calendarAnchor).toBe("2027-02-28");
    store.getState().stepCalendar(-1);
    expect(store.getState().calendarAnchor).toBe("2027-01-28");
    store.setState({ calendarAnchor: "2026-12-10" });
    store.getState().stepCalendar(1);
    expect(store.getState().calendarAnchor).toBe("2027-01-10");
  });

  it("steps a day, a week and the agenda's 30 days", () => {
    const store = createAppStore();
    for (const [mode, next] of [["day", "2026-12-11"], ["week", "2026-12-17"], ["agenda", "2027-01-09"]] as const) {
      store.setState({ calendarAnchor: "2026-12-10" });
      store.getState().setCalendarMode(mode);
      store.getState().stepCalendar(1);
      expect(store.getState().calendarAnchor).toBe(next);
    }
  });

  it("covers whole weeks in month view and 30 days in agenda", () => {
    expect(calendarRange("month", "2026-12-10", "en-GB").days).toHaveLength(35);
    expect(calendarRange("month", "2026-12-10", "en-GB").days[0]).toBe("2026-11-30");
    expect(calendarRange("week", "2026-12-10", "en-GB").days).toEqual(["2026-12-07", "2026-12-08", "2026-12-09", "2026-12-10", "2026-12-11", "2026-12-12", "2026-12-13"]);
    expect(calendarRange("agenda", "2026-12-10", "en-GB").days).toHaveLength(30);
  });

  it("hiding a calendar tells the backend and lists the events again", async () => {
    const shown = vi.spyOn(backend, "setCalendarShown");
    const list = vi.spyOn(backend, "listEvents");
    const store = createAppStore();
    await store.getState().openCalendar();
    const before = list.mock.calls.length;
    await store.getState().setCalendarShown(2, false);
    expect(shown).toHaveBeenCalledWith(2, false);
    expect(store.getState().calendars.find((c) => c.id === 2)?.shown).toBe(false);
    expect(list.mock.calls.length).toBe(before + 1);
    await store.getState().setCalendarShown(2, true);
  });

  it("a failed change is undone and said", async () => {
    vi.spyOn(backend, "setCalendarShown").mockRejectedValue("The calendar could not be changed.");
    const store = createAppStore();
    await store.getState().openCalendar();
    await store.getState().setCalendarShown(1, false);
    expect(store.getState().calendars.find((c) => c.id === 1)?.shown).toBe(true);
    expect(store.getState().toast?.text).toBe("The calendar could not be changed.");
  });

  it("a failed list of calendars stays an error when the events arrive later", async () => {
    vi.spyOn(backend, "listCalendars").mockRejectedValue("The calendars could not be listed.");
    vi.spyOn(backend, "listEvents").mockImplementation(() => new Promise((done) => setTimeout(() => done([]), 20)));
    const store = createAppStore();
    await store.getState().openCalendar();
    expect(store.getState().calendarStatus).toBe("error");
    store.getState().stepCalendar(1);
    await new Promise((done) => setTimeout(done, 40));
    expect(store.getState().calendarStatus).toBe("error");
  });

  it("a failed list of calendars in one store is not an error in another", async () => {
    const failing = vi.spyOn(backend, "listCalendars").mockRejectedValueOnce("The calendars could not be listed.");
    const first = createAppStore();
    await first.getState().openCalendar();
    expect(first.getState().calendarStatus).toBe("error");
    failing.mockRestore();
    const second = createAppStore();
    await second.getState().loadEvents();
    expect(second.getState().calendarStatus).toBe("ready");
  });

  it("up next is the next four timed events that start from now, in order", async () => {
    vi.useFakeTimers({ toFake: ["Date"], now: SAMPLE_NOW });
    try {
      const store = createAppStore();
      await store.getState().loadUpNext();
      expect(store.getState().upNext.map((e) => e.title)).toEqual(["Studio North call", "Dentist", "Standup", "Launch rehearsal"]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("up next is empty when its events cannot be listed", async () => {
    vi.useFakeTimers({ toFake: ["Date"], now: SAMPLE_NOW });
    try {
      const store = createAppStore();
      await store.getState().loadUpNext();
      expect(store.getState().upNext).toHaveLength(4);
      vi.spyOn(backend, "listEvents").mockRejectedValue("The events could not be listed.");
      vi.spyOn(console, "error").mockImplementation(() => {});
      await store.getState().loadUpNext();
      expect(store.getState().upNext).toEqual([]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("up next says it failed when its events cannot be listed", async () => {
    vi.useFakeTimers({ toFake: ["Date"], now: SAMPLE_NOW });
    try {
      const store = createAppStore();
      vi.spyOn(backend, "listEvents").mockRejectedValueOnce("The events could not be listed.");
      vi.spyOn(console, "error").mockImplementation(() => {});
      await store.getState().loadUpNext();
      expect(store.getState().upNextFailed).toBe(true);
      await store.getState().loadUpNext();
      expect(store.getState().upNextFailed).toBe(false);
      expect(store.getState().upNext).toHaveLength(4);
    } finally {
      vi.useRealTimers();
    }
  });

  it("opening the calendar lists up next again", async () => {
    const store = createAppStore();
    const up = vi.spyOn(store.getState(), "loadUpNext");
    store.setState({ loadUpNext: up });
    await store.getState().openCalendar();
    expect(up).toHaveBeenCalledTimes(1);
  });

  it("an older answer for up next does not replace a newer one", async () => {
    vi.useFakeTimers({ toFake: ["Date"], now: SAMPLE_NOW });
    try {
      const real = backend.listEvents.bind(backend);
      const store = createAppStore();
      const events = await real(0, 2 ** 31);
      const late = events.find((e) => e.title === "Launch rehearsal")!;
      let answerFirst: (v: typeof events) => void = () => {};
      vi.spyOn(backend, "listEvents")
        .mockImplementationOnce(() => new Promise((done) => (answerFirst = done)))
        .mockImplementationOnce(() => real(0, 2 ** 31));
      const first = store.getState().loadUpNext();
      await store.getState().loadUpNext();
      answerFirst([late]);
      await first;
      expect(store.getState().upNext.map((e) => e.title)).toEqual(["Studio North call", "Dentist", "Standup", "Launch rehearsal"]);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("calendar slice: the agenda's Load more", () => {
  it("adds 30 days to the agenda and lists their events; a move starts again at 30", async () => {
    const list = vi.spyOn(backend, "listEvents");
    const store = createAppStore();
    store.setState({ calendarAnchor: "2026-12-10", calendarMode: "agenda" });
    expect(store.getState().agendaDays).toBe(30);
    await store.getState().loadMoreAgenda();
    expect(store.getState().agendaDays).toBe(60);
    const [from, to] = list.mock.calls[list.mock.calls.length - 1];
    expect(Math.round((to - from) / 86400)).toBe(60);
    expect(calendarRange("agenda", "2026-12-10", "en-GB", 60).days).toHaveLength(60);
    store.getState().stepCalendar(1);
    expect(store.getState().agendaDays).toBe(30);
    expect(store.getState().calendarAnchor).toBe("2027-01-09");
  });
});

describe("calendar slice: a narrow window", () => {
  it("lists the agenda's range, steps by 30 days and keeps the chosen mode", async () => {
    const list = vi.spyOn(backend, "listEvents");
    const store = createAppStore();
    store.setState({ calendarAnchor: "2026-12-10", calendarMode: "week", narrow: true });
    await store.getState().loadEvents();
    const [from, to] = list.mock.calls[list.mock.calls.length - 1];
    expect(Math.round((to - from) / 86400)).toBe(30);
    store.getState().setCalendarMode("month");
    expect(store.getState().calendarMode).toBe("week");
    store.getState().stepCalendar(1);
    expect(store.getState().calendarAnchor).toBe("2027-01-09");
  });
});

describe("calendar slice: where the listed range starts", () => {
  const midnight = (month: number, day: number) => new Date(2026, month - 1, day).getTime() / 1000;

  it("a narrow window's first open lists 30 days from today's midnight, and Up next from now", async () => {
    vi.useFakeTimers({ toFake: ["Date"], now: SAMPLE_NOW });
    try {
      const list = vi.spyOn(backend, "listEvents");
      const store = createAppStore();
      store.setState({ narrow: true, calendarMode: "week" });
      await store.getState().openCalendar();
      const now = Math.floor(SAMPLE_NOW.getTime() / 1000);
      expect(list.mock.calls).toEqual([[midnight(12, 10), midnight(12, 10) + 30 * 86400], [now, now + 60 * 86400]]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("Load more keeps the agenda's start and lists 60 days from it", async () => {
    const list = vi.spyOn(backend, "listEvents");
    const store = createAppStore();
    store.setState({ calendarAnchor: "2026-12-10", calendarMode: "agenda" });
    await store.getState().loadMoreAgenda();
    expect(list.mock.calls[list.mock.calls.length - 1][0]).toBe(midnight(12, 10));
  });

  it("week and month views list from their first day's midnight", async () => {
    const list = vi.spyOn(backend, "listEvents");
    const store = createAppStore();
    for (const mode of ["week", "month"] as const) {
      store.setState({ calendarAnchor: "2026-12-10", calendarMode: mode });
      await store.getState().loadEvents();
      const [, month, day] = calendarRange(mode, "2026-12-10").days[0].split("-").map(Number);
      expect(list.mock.calls[list.mock.calls.length - 1][0]).toBe(midnight(month, day));
    }
  });
});
