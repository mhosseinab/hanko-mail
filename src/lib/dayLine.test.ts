import { describe, expect, it } from "vitest";
import { fraction, pinTime, placePins } from "./dayLine";

const at = (h: number, m = 0) => Math.floor(new Date(2026, 11, 17, h, m).getTime() / 1000);

describe("day line", () => {
  it("runs from 08:00 to 20:00", () => {
    expect(fraction(new Date(at(8) * 1000))).toBe(0);
    expect(fraction(new Date(at(14) * 1000))).toBe(0.5);
    expect(fraction(new Date(at(23) * 1000))).toBe(1);
  });
  it("puts pins that would touch in the other lane, and flips one that would run off the end", () => {
    const placed = placePins([{ at: at(15), label: "15:00 · Sign-off due" }, { at: at(16), label: "16:00 · Call" }, { at: at(19, 30), label: "19:30 · Coffee? is back" }], 980);
    expect(placed.map((p) => p.lane)).toEqual([0, 1, 0]);
    expect(placed[2].flip).toBe(true);
  });
  it("leaves a pin off the line when neither lane has room, so none overlap", () => {
    const placed = placePins([{ at: at(9), label: "09:00 · First" }, { at: at(9, 10), label: "09:10 · Second" }, { at: at(9, 20), label: "09:20 · Third" }], 980);
    expect(placed.map((p) => p.pin.label)).toEqual(["09:00 · First", "09:10 · Second"]);
  });
  it("says Overdue for a deadline from before today", () => {
    expect(pinTime(at(17) - 86_400, at(0))).toBe("Overdue");
    expect(pinTime(at(17), at(0))).toBe("17:00");
  });
  it("keeps a lower pin out from under an upper pin's stem", () => {
    const placed = placePins([{ at: at(9), label: "09:00 · A long reminder about something" }, { at: at(9, 30), label: "09:30 · Call" }], 980);
    const [up, low] = placed;
    expect([up.lane, low.lane]).toEqual([0, 1]);
    const stem = up.x * 980, left = low.x * 980 - 12;
    expect(stem < left || stem > left + low.pin.label.length * 6.5 + 40).toBe(true);
  });
});
