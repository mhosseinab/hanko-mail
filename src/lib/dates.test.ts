// The sender group's time column: as the list's, without this year's year (frame 7b).
import { describe, expect, it } from "vitest";
import { briefTime } from "./dates";

describe("briefTime", () => {
  const now = new Date(2026, 11, 10, 10, 30);
  it("names yesterday and this week's days as the list does", () => {
    expect(briefTime(new Date(2026, 11, 9, 16, 40), now)).toBe("Yesterday");
    expect(briefTime(new Date(2026, 11, 8, 8, 0), now)).toBe("Tue");
  });
  it("leaves out this year's year, and keeps another's", () => {
    expect(briefTime(new Date(2026, 10, 24, 9, 0), now)).toBe("24 Nov");
    expect(briefTime(new Date(2025, 10, 24, 9, 0), now)).toBe("24 Nov 2025");
  });
});
