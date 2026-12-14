import { describe, expect, it } from "vitest";
import { dayLabel, moreLabel, rangeLabel, timeRange, zoneLabel } from "./format";

const BERLIN = "Europe/Berlin";
const at = (iso: string) => Date.parse(iso);

describe("labels", () => {
  it("a week in one month", () => expect(rangeLabel("2026-12-14", "2026-12-20", "en-GB")).toBe("14 – 20 December 2026"));
  it("a week across years", () => expect(rangeLabel("2026-12-28", "2027-01-03", "en-GB")).toBe("28 December 2026 – 3 January 2027"));
  it("a week in the US order", () => expect(rangeLabel("2026-12-14", "2026-12-20", "en-US")).toBe("December 14 – 20, 2026"));
  it("one day", () => expect(dayLabel("2026-12-14", "en-GB")).toBe("Monday, 14 December 2026"));
  it("one day in German", () => expect(dayLabel("2026-12-14", "de-DE")).toBe("Montag, 14. Dezember 2026"));
  it("a time range", () => expect(timeRange(at("2026-12-14T13:00:00Z"), at("2026-12-14T14:00:00Z"), "en-GB", BERLIN)).toBe("14:00 – 15:00"));
  it("a time range on the 12-hour clock", () =>
    expect(timeRange(at("2026-12-14T13:00:00Z"), at("2026-12-14T14:00:00Z"), "en-GB", BERLIN, true)).toBe("2:00 – 3:00 pm"));
  it("a time range across midnight shows times only", () =>
    expect(timeRange(at("2026-12-10T22:00:00Z"), at("2026-12-11T00:00:00Z"), "en-GB", BERLIN)).toBe("23:00 – 01:00"));
  it("more events", () => expect(moreLabel(2)).toBe("+2 more"));
});

describe("the event's zone", () => {
  it("is not shown when it is the system zone", () => expect(zoneLabel(BERLIN, BERLIN, at("2026-12-14T13:00:00Z"), "en-GB")).toBeNull());
  it("is not shown for a zone without a name", () => expect(zoneLabel(null, BERLIN, at("2026-12-14T13:00:00Z"), "en-GB")).toBeNull());
  it("is not shown for another zone on the same clock", () =>
    expect(zoneLabel("Europe/Paris", BERLIN, at("2026-12-14T13:00:00Z"), "en-GB")).toBeNull());
  it("a zone the runtime does not know is shown by its name", () =>
    expect(zoneLabel("Mars/Olympus", BERLIN, at("2026-12-14T13:00:00Z"), "en-GB")).toBe("Mars/Olympus"));
  it("is shown when it differs", () =>
    expect(zoneLabel("Europe/Lisbon", BERLIN, at("2026-12-14T13:00:00Z"), "en-GB")).toBe("Western European Standard Time"));
});
