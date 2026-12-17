import { describe, expect, it } from "vitest";
import { isSetAside, sendLaterChoices, SET_ASIDE, snoozeChoices } from "./snooze";

const hints = (d: Date) => snoozeChoices(d).map((c) => `${c.label}: ${c.hint}`);

describe("snooze choices", () => {
  it("on a Thursday morning", () =>
    expect(hints(new Date(2026, 11, 10, 10, 30))).toEqual(["Later today: 18:00", "Tomorrow: Fri 08:00", "This weekend: Sat 09:00", "Next week: Mon 08:00"]));
  it("late in the day, later is three hours on", () => expect(snoozeChoices(new Date(2026, 11, 10, 17, 20))[0].hint).toBe("21:00"));
  it("on a Saturday, the weekend is the next one and the week starts Monday", () =>
    expect(hints(new Date(2026, 11, 12, 9, 0)).slice(2)).toEqual(["This weekend: Sat 09:00", "Next week: Mon 08:00"]));
  it("wakes at the time it shows", () => {
    const c = snoozeChoices(new Date(2026, 11, 10, 10, 30))[1];
    expect(new Date(c.at * 1000)).toEqual(new Date(2026, 11, 11, 8, 0));
  });
});

describe("set aside", () => {
  it("is a snooze that never comes back on its own", () => {
    expect(isSetAside(SET_ASIDE)).toBe(true);
    expect(new Date(SET_ASIDE * 1000).getUTCFullYear()).toBe(9999);
    expect(isSetAside(snoozeChoices(new Date(2026, 11, 10, 10, 30))[3].at)).toBe(false);
    expect(isSetAside(null)).toBe(false);
  });
});

describe("send later choices", () => {
  it("later today, tomorrow morning and Monday morning", () =>
    expect(sendLaterChoices(new Date(2026, 11, 10, 10, 30)).map((c) => `${c.label}: ${c.hint}`)).toEqual(["Later today: 18:00", "Tomorrow morning: Fri 08:00", "Monday morning: Mon 08:00"]));
});
