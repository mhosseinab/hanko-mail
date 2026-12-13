import { describe, expect, it } from "vitest";
import type { AiAnswer, AiFound } from "../../types";
import { coverage, dayText, leftOut, money, unsearched, without } from "./found";

describe("what an answer found", () => {
  it("writes an amount as it was read, its digits grouped", () => {
    expect(money("1200.00", "EUR")).toBe("€1,200.00");
    expect(money("1234567", "CHF")).toBe("CHF 1,234,567");
    expect(money("-49.5", "USD")).toBe("-$49.5");
  });
  it("does not guess a currency, nor an amount", () => {
    expect(money("49.00", null)).toBe("49.00");
    expect(money("49.00", "")).toBe("49.00");
    expect(money(null, "EUR")).toBe("No amount");
  });
  it("writes a day, with its year when that is another", () => {
    const now = new Date(2026, 11, 10);
    expect(dayText("2026-12-01", now)).toBe("1 Dec");
    expect(dayText("2027-01-05", now)).toBe("5 Jan 2027");
    expect(dayText("soon", now)).toBe("soon");
  });
  it("says which filters were dropped, and what words could not search", () => {
    expect(without(["from", "to", "dates"])).toBe("the sender, the recipient and the dates");
    expect(without(["from"])).toBe("the sender");
    expect(unsearched(1)).toBe("1 message has no text on this computer, so its words could not be searched.");
    expect(unsearched(0)).toBeNull();
  });
  it("counts what can be read, and accounts for the matches that cannot", () => {
    const r = (read: number, matching: number) => ({ read, matching }) as AiAnswer;
    const f = (total: number) => ({ total }) as AiFound;
    expect(coverage(r(6, 15))).toBe("Read 6 of the 15 messages that can be read");
    expect(coverage(r(15, 15))).toBe("Read all 15 messages that can be read");
    expect(coverage(r(1, 1))).toBe("Read the 1 message that can be read");
    expect(leftOut(r(6, 15), f(17))).toBe("2 of the 17 that match are held back or have no text here");
    expect(leftOut(r(1, 1), f(2))).toBe("1 of the 2 that match is held back or has no text here");
    expect(leftOut(r(6, 15), f(15))).toBeNull();
  });
});
