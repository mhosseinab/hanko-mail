// A row's time fits its column: this year's older dates leave out the year (as frame 7b's "24 Nov").
import { describe, expect, it } from "vitest";
import type { MessageSummary } from "../../types";
import { timeOf } from "./rows";

const at = (d: Date) => ({ date: d.getTime() / 1000 }) as MessageSummary;

describe("a row's time", () => {
  const now = new Date(2026, 11, 10, 10, 30);
  it("is the day and month this year, with the year before that", () => {
    expect(timeOf(at(new Date(2026, 10, 9, 9, 0)), now)).toBe("9 Nov");
    expect(timeOf(at(new Date(2025, 11, 3, 9, 0)), now)).toBe("3 Dec 2025");
    expect(timeOf(at(new Date(2026, 11, 9, 9, 0)), now)).toBe("Yesterday");
  });
});
