import { describe, expect, it } from "vitest";
import { SET_ASIDE } from "../../lib/snooze";
import type { MessageSummary } from "../../types";
import { entries } from "./rows";

const msg = (id: number, date: number, snoozedUntil: number | null = null) => ({ id, date, snoozedUntil, pinned: false }) as unknown as MessageSummary;

describe("list entries", () => {
  it("put set-aside mail in its own group first, then the days", () => {
    const now = new Date(2026, 11, 10, 12, 0);
    const today = now.getTime() / 1000;
    const list = entries([msg(1, today, today + 3600), msg(2, today - 60, SET_ASIDE), msg(3, today - 120)], [], now, false);
    expect(list.map((e) => (e.kind === "group" ? `# ${e.label}` : e.message.id))).toEqual(["# Set aside", 2, "# Today", 1, 3]);
  });
});
