import { describe, expect, it } from "vitest";
import { jumpBound, jumpTarget } from "./jump";

const now = new Date(2026, 11, 11, 15, 0); // Friday 11 December 2026
const s = (d: Date) => Math.floor(d.getTime() / 1000);

describe("jump to", () => {
  it("newest on top: the first message before the period's start, oldest on top: on or after it", () => {
    expect(jumpBound("yesterday", now)).toEqual({ start: s(new Date(2026, 11, 10)), end: s(new Date(2026, 11, 11)) });
    expect(jumpBound("month", now).end).toBe(s(new Date(2026, 11, 1)));
    expect(jumpBound("year", now).end).toBe(s(new Date(2026, 0, 1)));
    expect(jumpBound("week", now).end).toBe(s(new Date(2026, 11, 7)));
    expect(jumpBound("2026-11-03", now)).toEqual({ start: s(new Date(2026, 10, 3)), end: s(new Date(2026, 10, 4)) });
  });
  it("picks the message in the list", () => {
    const items = [{ id: 1, date: s(new Date(2026, 11, 11, 9)) }, { id: 2, date: s(new Date(2026, 11, 10, 9)) }, { id: 3, date: s(new Date(2026, 10, 2)) }];
    expect(jumpTarget(items, jumpBound("yesterday", now), "newest")).toBe(2);
    expect(jumpTarget(items, jumpBound("2026-11-03", now), "newest")).toBe(3);
    expect(jumpTarget([...items].reverse(), jumpBound("yesterday", now), "oldest")).toBe(2);
    expect(jumpTarget(items, jumpBound("2026-01-01", now), "newest")).toBeNull();
  });
});
