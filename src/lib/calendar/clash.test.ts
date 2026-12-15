import { describe, expect, it } from "vitest";
import { clashes } from "./clash";

const at = (iso: string) => Date.parse(iso) / 1000;
const timed = (id: number, from: string, to: string) => ({ id, startUtc: at(from), endUtc: at(to), startDate: null, endDate: null });

describe("clashes", () => {
  const events = [
    timed(1, "2026-12-10T09:00:00Z", "2026-12-10T10:00:00Z"),
    timed(2, "2026-12-10T10:30:00Z", "2026-12-10T11:00:00Z"),
    { id: 3, startUtc: null, endUtc: null, startDate: "2026-12-10", endDate: "2026-12-11" },
  ];

  it("lists the timed events that overlap the range, not those that only touch it", () => {
    const found = clashes(events, Date.parse("2026-12-10T10:00:00Z"), Date.parse("2026-12-10T10:45:00Z"), null);
    expect(found.map((e) => e.id)).toEqual([2]);
  });

  it("leaves out the event being changed and all-day events", () => {
    const found = clashes(events, Date.parse("2026-12-10T08:00:00Z"), Date.parse("2026-12-10T12:00:00Z"), 1);
    expect(found.map((e) => e.id)).toEqual([2]);
  });
});
