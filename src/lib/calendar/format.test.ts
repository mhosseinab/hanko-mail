import { describe, expect, it } from "vitest";
import { dayLabel, eventTimes, moreLabel, rangeLabel, timeRange, zoneLabel } from "./format";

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
  it("a time range in Japanese has the same form within a day and across midnight", () => {
    expect(timeRange(at("2026-12-14T05:00:00Z"), at("2026-12-14T06:00:00Z"), "ja-JP", BERLIN)).toBe("6:00 – 7:00");
    expect(timeRange(at("2026-12-14T13:00:00Z"), at("2026-12-14T14:00:00Z"), "ja-JP", BERLIN)).toBe("14:00 – 15:00");
    expect(timeRange(at("2026-12-10T22:00:00Z"), at("2026-12-11T00:00:00Z"), "ja-JP", BERLIN)).toBe("23:00 – 1:00");
  });
  it("a time range in German keeps its form", () =>
    expect(timeRange(at("2026-12-14T13:00:00Z"), at("2026-12-14T14:00:00Z"), "de-DE", BERLIN)).toBe("14:00 – 15:00 Uhr"));
  it("an event's times within a day are its time range", () =>
    expect(eventTimes(at("2026-12-14T13:00:00Z"), at("2026-12-14T14:00:00Z"), "en-GB", BERLIN)).toBe("14:00 – 15:00"));
  it("an event's times up to midnight stay within its day", () =>
    expect(eventTimes(at("2026-12-14T22:00:00Z"), at("2026-12-14T23:00:00Z"), "en-GB", BERLIN)).toBe("23:00 – 00:00"));
  it("an event's times across midnight show both dates", () =>
    expect(eventTimes(at("2026-12-10T22:00:00Z"), at("2026-12-11T00:00:00Z"), "en-GB", BERLIN)).toBe("Thu 10 Dec, 23:00 – Fri 11 Dec, 01:00"));
  it("an event's times over several days show both dates", () => {
    expect(eventTimes(at("2026-12-10T19:00:00Z"), at("2026-12-12T08:00:00Z"), "en-GB", BERLIN)).toBe("Thu 10 Dec, 20:00 – Sat 12 Dec, 09:00");
    expect(eventTimes(at("2026-12-10T19:00:00Z"), at("2026-12-12T08:00:00Z"), "ja-JP", BERLIN)).toBe("12月10日(木) 20:00 – 12月12日(土) 9:00");
  });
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
