import { describe, expect, it } from "vitest";
import { blockGeometry, coveredMinutes, dayEvents, daySegments, nowPosition, overflow, overlapColumns, weekRowSegments } from "./layout";

const BERLIN = "Europe/Berlin";
const sec = (iso: string) => Date.parse(iso) / 1000;
const timed = (id: number, from: string, to: string) => ({ id, startUtc: sec(from), endUtc: sec(to), startDate: null, endDate: null });
const allDay = (id: number, from: string, to: string) => ({ id, startUtc: null, endUtc: null, startDate: from, endDate: to });

describe("timed events on a day", () => {
  it("places an event by its local minutes", () => {
    const [s] = daySegments([timed(1, "2026-12-10T15:00:00Z", "2026-12-10T16:00:00Z")], "2026-12-10", BERLIN);
    expect(s).toMatchObject({ startMin: 16 * 60, endMin: 17 * 60 });
  });
  it("clips an event crossing midnight on each day", () => {
    const e = timed(1, "2026-12-10T21:00:00Z", "2026-12-11T01:00:00Z");
    expect(daySegments([e], "2026-12-10", BERLIN)[0]).toMatchObject({ startMin: 22 * 60, endMin: 1440 });
    expect(daySegments([e], "2026-12-11", BERLIN)[0]).toMatchObject({ startMin: 0, endMin: 2 * 60 });
    expect(daySegments([e], "2026-12-12", BERLIN)).toEqual([]);
  });
  it("leaves out all-day events and events ending at midnight the day after", () =>
    expect(daySegments([allDay(1, "2026-12-10", "2026-12-11"), timed(2, "2026-12-09T22:00:00Z", "2026-12-09T23:00:00Z")], "2026-12-10", BERLIN)).toEqual([]));
  it("on 29 March an event over the change keeps its wall-clock times", () => {
    const [s] = daySegments([timed(1, "2026-03-29T00:00:00Z", "2026-03-29T02:00:00Z")], "2026-03-29", BERLIN);
    expect(s).toMatchObject({ startMin: 60, endMin: 4 * 60 });
  });
});

describe("block geometry", () => {
  it("is a share of the day", () => expect(blockGeometry(12 * 60, 18 * 60)).toEqual({ top: 0.5, height: 0.25, compact: false }));
  it("a block under 30 minutes is compact", () => expect(blockGeometry(9 * 60, 9 * 60 + 20).compact).toBe(true));
  it("a block of 30 minutes is not", () => expect(blockGeometry(9 * 60, 9 * 60 + 30).compact).toBe(false));
  it("an event without length still gets 15 minutes of room", () => expect(blockGeometry(60, 60).height).toBe(15 / 1440));
});

describe("overlap columns", () => {
  const col = (startMin: number, endMin: number, id: number) => ({ event: { id }, startMin, endMin });
  it("Thursday's 16:00 and 16:30 pair sits side by side", () =>
    expect(overlapColumns([col(960, 1020, 1), col(990, 1050, 2)]).map((c) => [c.column, c.columns])).toEqual([[0, 2], [1, 2]]));
  it("a 3-event cluster shares the width in thirds, and a later event takes it all", () => {
    const placed = overlapColumns([col(600, 720, 1), col(630, 690, 2), col(660, 700, 3), col(780, 840, 4)]);
    expect(placed.map((c) => [c.event.id, c.column, c.columns])).toEqual([[1, 0, 3], [2, 1, 3], [3, 2, 3], [4, 0, 1]]);
  });
  it("reuses a free column inside a cluster", () => {
    const placed = overlapColumns([col(600, 720, 1), col(600, 630, 2), col(640, 700, 3)]);
    expect(placed.map((c) => [c.event.id, c.column, c.columns])).toEqual([[1, 0, 2], [2, 1, 2], [3, 1, 2]]);
  });
  it("events that only touch are not side by side", () =>
    expect(overlapColumns([col(600, 660, 1), col(660, 720, 2)]).map((c) => c.columns)).toEqual([1, 1]));
});

describe("all-day events in week rows", () => {
  const week1 = ["2026-12-07", "2026-12-08", "2026-12-09", "2026-12-10", "2026-12-11", "2026-12-12", "2026-12-13"];
  const week2 = ["2026-12-14", "2026-12-15", "2026-12-16", "2026-12-17", "2026-12-18", "2026-12-19", "2026-12-20"];
  const lisbon = allDay(1, "2026-12-12", "2026-12-16");
  it("an event over two weeks becomes one segment per row", () => {
    expect(weekRowSegments([lisbon], week1)).toEqual([{ event: lisbon, startCol: 5, span: 2, lane: 0, continuesBefore: false, continuesAfter: true }]);
    expect(weekRowSegments([lisbon], week2)).toEqual([{ event: lisbon, startCol: 0, span: 2, lane: 0, continuesBefore: true, continuesAfter: false }]);
  });
  it("drops rows widened onto days the row does not show (end date is exclusive)", () =>
    expect(weekRowSegments([allDay(2, "2026-12-14", "2026-12-15"), allDay(3, "2026-12-06", "2026-12-07")], week1)).toEqual([]));
  it("stacks overlapping events in lanes", () => {
    const rows = weekRowSegments([allDay(2, "2026-12-08", "2026-12-09"), lisbon, allDay(3, "2026-12-07", "2026-12-10")], week1);
    expect(rows.map((r) => [r.event.id, r.lane])).toEqual([[3, 0], [2, 1], [1, 0]]);
  });
});

describe("month cells", () => {
  it("5 events in a cell with room for 4 lines show 3 and +2 more", () => expect(overflow(5, 4)).toEqual({ shown: 3, more: 2 }));
  it("events that fit show without more", () => expect(overflow(4, 4)).toEqual({ shown: 4, more: 0 }));
  it("lists a day's events, all-day first, then by start", () => {
    const events = [timed(1, "2026-12-10T15:00:00Z", "2026-12-10T16:00:00Z"), allDay(2, "2026-12-10", "2026-12-11"),
      timed(3, "2026-12-10T08:00:00Z", "2026-12-10T09:00:00Z"), allDay(4, "2026-12-11", "2026-12-12")];
    expect(dayEvents(events, "2026-12-10", BERLIN).map((e) => e.id)).toEqual([2, 3, 1]);
  });
});

describe("the now line", () => {
  it("sits at the share of the day passed", () => expect(nowPosition(Date.parse("2026-12-10T09:30:00Z"), "2026-12-10", BERLIN)).toBeCloseTo(10.5 / 24));
  it("is absent on another day", () => expect(nowPosition(Date.parse("2026-12-10T09:30:00Z"), "2026-12-11", BERLIN)).toBeNull());
});

describe("timed events on clock-change days", () => {
  it("in Santiago an event at 23:30 on Saturday 5 September stays on Saturday", () => {
    const e = timed(1, "2026-09-06T03:30:00Z", "2026-09-06T03:45:00Z");
    expect(daySegments([e], "2026-09-05", "America/Santiago")[0]).toMatchObject({ startMin: 23 * 60 + 30, endMin: 23 * 60 + 45 });
    expect(daySegments([e], "2026-09-06", "America/Santiago")).toEqual([]);
  });
  it("on 25 October a 1-hour event in the repeated hour is an hour tall", () => {
    const [s] = daySegments([timed(1, "2026-10-25T00:30:00Z", "2026-10-25T01:30:00Z")], "2026-10-25", BERLIN);
    expect(s).toMatchObject({ startMin: 150, endMin: 210 });
    expect(blockGeometry(s.startMin, s.endMin).compact).toBe(false);
  });
});

describe("an event covering the whole repeated hour (S3 carried MEDIUM)", () => {
  it("on 25 October 01:00–04:00 is three wall-clock hours, not four", () => {
    const [s] = daySegments([timed(1, "2026-10-24T23:00:00Z", "2026-10-25T03:00:00Z")], "2026-10-25", BERLIN);
    expect(s).toMatchObject({ startMin: 60, endMin: 240 });
  });
  it("on 25 October an event from midnight to 22:00 ends at 22:00", () => {
    const [s] = daySegments([timed(1, "2026-10-24T22:00:00Z", "2026-10-25T21:00:00Z")], "2026-10-25", BERLIN);
    expect(s).toMatchObject({ startMin: 0, endMin: 1320 });
  });
});

describe("the time a day's events cover", () => {
  const seg = (startMin: number, endMin: number) => ({ startMin, endMin });
  it("adds up events apart and counts overlaps once", () =>
    expect(coveredMinutes([seg(570, 585), seg(600, 660), seg(960, 1020), seg(990, 1035)])).toBe(150));
  it("counts an event inside another once", () => expect(coveredMinutes([seg(600, 720), seg(630, 660)])).toBe(120));
  it("is 0 without events", () => expect(coveredMinutes([])).toBe(0));
});
