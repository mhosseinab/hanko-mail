import { describe, expect, it } from "vitest";
import { followUpChip, followUpChoices, noReplyLine } from "./followUp";

describe("follow-up choices", () => {
  it("remind at 08:00 one, three or seven days on", () => {
    const c = followUpChoices(new Date(2026, 11, 10, 15, 30)); // Thursday
    expect(c.map((x) => `${x.label}: ${x.hint}`)).toEqual(["In 1 day: Fri 08:00", "In 3 days: Sun 08:00", "In a week: Thu 08:00"]);
    expect(new Date(c[0].at * 1000)).toEqual(new Date(2026, 11, 11, 8, 0));
  });
});

describe("follow-up times as the menu and the chip show them", () => {
  const now = new Date(2026, 11, 10, 15, 30); // Thursday
  it("a weekday and time within six days, a date after that", () => {
    expect(followUpChoices(now).map((c) => c.shown)).toEqual(["Fri 08:00", "Sun 08:00", "Thu 17 Dec"]);
  });
  it("the chip says when, as the menu does", () => {
    expect(followUpChip(followUpChoices(now)[1].at, now)).toBe("Remind me Sun 08:00 if no reply");
  });
});

describe("the no-reply bar", () => {
  it("names the first recipient and the day the message went", () => {
    const sent = Math.floor(new Date(2026, 11, 15, 9, 12).getTime() / 1000);
    expect(noReplyLine("Lena Meyer <lena@example.test>, Theo <theo@example.test>", sent)).toBe("No reply yet from Lena since Tue 15 Dec.");
    expect(noReplyLine("lena@example.test", sent)).toBe("No reply yet from lena@example.test since Tue 15 Dec.");
    expect(noReplyLine("", sent)).toBe("No reply yet since Tue 15 Dec.");
  });
});
