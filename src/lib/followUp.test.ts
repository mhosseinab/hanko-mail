import { describe, expect, it } from "vitest";
import { followUpChoices } from "./followUp";

describe("follow-up choices", () => {
  it("remind at 08:00 one, three or seven days on", () => {
    const c = followUpChoices(new Date(2026, 11, 10, 15, 30)); // Thursday
    expect(c.map((x) => `${x.label}: ${x.hint}`)).toEqual(["In 1 day: Fri 08:00", "In 3 days: Sun 08:00", "In a week: Thu 08:00"]);
    expect(new Date(c[0].at * 1000)).toEqual(new Date(2026, 11, 11, 8, 0));
  });
});
