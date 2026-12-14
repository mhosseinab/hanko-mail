import { describe, expect, it } from "vitest";
import { addDays, firstDayOfWeek, monthWeeks, rangeWindow, today, wallClock, weekDays, zonedInstant } from "./dates";

const BERLIN = "Europe/Berlin";
const utc = (iso: string) => Date.parse(iso);

describe("days", () => {
  it("adds days across months and years", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2026-03-01", -1)).toBe("2026-02-28");
  });
  it("today is the day in the given zone", () => {
    expect(today(utc("2026-12-10T23:30:00Z"), BERLIN)).toBe("2026-12-11");
    expect(today(utc("2026-12-10T23:30:00Z"), "America/Los_Angeles")).toBe("2026-12-10");
  });
});

describe("first day of the week", () => {
  it("is Sunday for en-US", () => expect(firstDayOfWeek("en-US")).toBe(0));
  it("is Monday for en-GB and de-DE", () => {
    expect(firstDayOfWeek("en-GB")).toBe(1);
    expect(firstDayOfWeek("de-DE")).toBe(1);
  });
  it("falls back to Monday for a locale it cannot read", () => expect(firstDayOfWeek("not a locale")).toBe(1));
});

describe("week and month ranges", () => {
  it("a Monday week holds Thursday 10 December", () =>
    expect(weekDays("2026-12-10", 1)).toEqual(["2026-12-07", "2026-12-08", "2026-12-09", "2026-12-10", "2026-12-11", "2026-12-12", "2026-12-13"]));
  it("a Sunday week starts the day before Monday", () => expect(weekDays("2026-12-10", 0)[0]).toBe("2026-12-06"));
  it("December 2026 with Monday first has five weeks from 30 November", () => {
    const weeks = monthWeeks("2026-12-10", 1);
    expect(weeks.length).toBe(5);
    expect(weeks[0][0]).toBe("2026-11-30");
    expect(weeks[4][6]).toBe("2027-01-03");
  });
  it("with Sunday first, December 2026 starts on 29 November", () => {
    const weeks = monthWeeks("2026-12-01", 0);
    expect(weeks[0][0]).toBe("2026-11-29");
    expect(weeks.at(-1)!.at(-1)).toBe("2027-01-02");
  });
  it("the query window runs from the first local midnight to the one after the last day", () =>
    expect(rangeWindow(["2026-12-07", "2026-12-13"], BERLIN)).toEqual({
      fromUtc: utc("2026-12-06T23:00:00Z") / 1000,
      toUtc: utc("2026-12-13T23:00:00Z") / 1000,
    }));
});

describe("daylight saving in Europe/Berlin", () => {
  it("29 March 2026 is 23 hours long", () => {
    const start = zonedInstant("2026-03-29", 0, BERLIN);
    expect(start).toBe(utc("2026-03-28T23:00:00Z"));
    expect(zonedInstant("2026-03-30", 0, BERLIN) - start).toBe(23 * 3600_000);
  });
  it("25 October 2026 is 25 hours long", () => {
    const start = zonedInstant("2026-10-25", 0, BERLIN);
    expect(start).toBe(utc("2026-10-24T22:00:00Z"));
    expect(zonedInstant("2026-10-26", 0, BERLIN) - start).toBe(25 * 3600_000);
  });
  it("reads the wall clock after the change", () => {
    expect(wallClock(utc("2026-03-29T01:30:00Z"), BERLIN)).toEqual({ day: "2026-03-29", minutes: 3 * 60 + 30 });
    expect(wallClock(utc("2026-10-25T01:30:00Z"), BERLIN)).toEqual({ day: "2026-10-25", minutes: 2 * 60 + 30 });
  });
  it("a time skipped by the change moves forward by the hour", () =>
    expect(zonedInstant("2026-03-29", 2 * 60 + 30, BERLIN)).toBe(utc("2026-03-29T01:30:00Z")));
});

describe("clock changes in other zones", () => {
  const LA = "America/Los_Angeles";
  const SANTIAGO = "America/Santiago";
  it("a time skipped in Los Angeles moves forward by the hour", () =>
    expect(zonedInstant("2026-03-08", 2 * 60 + 30, LA)).toBe(utc("2026-03-08T10:30:00Z")));
  it("a day in Santiago whose midnight is skipped starts at 01:00 that day", () =>
    expect(zonedInstant("2026-09-06", 0, SANTIAGO)).toBe(utc("2026-09-06T04:00:00Z")));
  it("a time repeated in Los Angeles is its first occurrence", () =>
    expect(zonedInstant("2026-11-01", 60 + 30, LA)).toBe(utc("2026-11-01T08:30:00Z")));
  it("a time repeated in Berlin is its first occurrence", () =>
    expect(zonedInstant("2026-10-25", 2 * 60 + 30, BERLIN)).toBe(utc("2026-10-25T00:30:00Z")));
});
