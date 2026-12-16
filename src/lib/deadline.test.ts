import { describe, expect, it } from "vitest";
import { deadlineChoices, dueLabel } from "./deadline";

const at = (d: number, h = 18) => Math.floor(new Date(2026, 11, d, h, 0).getTime() / 1000);
const now = new Date(2026, 11, 10, 10, 30); // Thursday

describe("deadlines", () => {
  it("read as due today, tomorrow, a weekday, a date, or overdue", () => {
    expect(dueLabel(at(10), now)).toEqual({ label: "Due today", tone: "warning" });
    expect(dueLabel(at(11), now)).toEqual({ label: "Due tomorrow", tone: "warning" });
    expect(dueLabel(at(14), now)).toEqual({ label: "Due Mon", tone: "warning" });
    expect(dueLabel(at(21), now)).toEqual({ label: "Due 21 Dec", tone: "warning" });
    expect(dueLabel(at(10, 9), now)).toEqual({ label: "Overdue", tone: "danger" });
  });
  it("offer today, tomorrow, Friday and next week at 18:00", () => {
    expect(deadlineChoices(now).map((c) => `${c.label}: ${c.hint}`)).toEqual(["Today: 18:00", "Tomorrow: Fri 18:00", "Next week: Mon 18:00"]);
    expect(deadlineChoices(new Date(2026, 11, 8, 10, 0)).map((c) => c.label)).toEqual(["Today", "Tomorrow", "This Friday", "Next week"]);
    expect(deadlineChoices(new Date(2026, 11, 10, 19, 0)).map((c) => c.label)).toEqual(["Tomorrow", "Next week"]);
  });
});
