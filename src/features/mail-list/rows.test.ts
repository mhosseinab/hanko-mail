import { describe, expect, it } from "vitest";
import { SET_ASIDE } from "../../lib/snooze";
import type { MessageSummary } from "../../types";
import { entries, otherEntries } from "./rows";

const msg = (id: number, date: number, snoozedUntil: number | null = null) => ({ id, date, snoozedUntil, pinned: false }) as unknown as MessageSummary;

describe("list entries", () => {
  it("put set-aside mail in its own group first, then the days", () => {
    const now = new Date(2026, 11, 10, 12, 0);
    const today = now.getTime() / 1000;
    const list = entries([msg(1, today, today + 3600), msg(2, today - 60, SET_ASIDE), msg(3, today - 120)], [], now, false);
    expect(list.map((e) => (e.kind === "group" ? `# ${e.label}` : e.message.id))).toEqual(["# Set aside", 2, "# Today", 1, 3]);
  });
});

describe("the Other tab", () => {
  const m = (id: number, from: string) => ({ id, date: 100 - id, fromAddress: from, snoozedUntil: null, pinned: false }) as unknown as MessageSummary;
  const items = [m(1, "news@a.example"), m(2, "no-reply@bank.example"), m(3, "News@a.example"), m(4, "news@b.example"), m(5, "no-reply@bank.example")];
  const kinds = { 1: "newsletter", 2: "notice", 3: "newsletter", 4: "newsletter", 5: "notice" } as const;
  const shape = (e: ReturnType<typeof otherEntries>) => e.map((x) => (x.kind === "group" ? `# ${x.label}` : x.kind === "sender" ? `${x.message.id}+${x.ids.length - 1}${x.open ? " open" : ""}` : `${x.message.id}`));

  it("is grouped into newsletters and notifications, a repeat sender folded into one row", () =>
    expect(shape(otherEntries(items, kinds, true, new Set()))).toEqual(["# Newsletters", "1+1", "4", "# Notifications", "2+1"]));
  it("opens a sender's row in place", () =>
    expect(shape(otherEntries(items, kinds, true, new Set(["news@a.example"])))).toEqual(["# Newsletters", "1+1 open", "1", "3", "4", "# Notifications", "2+1"]));
  it("lists every message when grouping by sender is off, and puts unknown kinds last", () =>
    expect(shape(otherEntries([...items, m(6, "lena@work.example")], kinds, false, new Set()))).toEqual(["# Newsletters", "1", "3", "4", "# Notifications", "2", "5", "# Other", "6"]));
});

describe("the Set aside group", () => {
  it("is headed with the box icon", () => {
    const now = new Date(2026, 11, 10, 12, 0);
    const group = entries([msg(2, now.getTime() / 1000, SET_ASIDE)], [], now, false)[0];
    expect(group.kind === "group" && group.icon).toBe("box");
  });
});

describe("the Set aside group with pinned mail not kept at the top", () => {
  it("is still drawn first in Snoozed", () => {
    const now = new Date(2026, 11, 10, 12, 0);
    const today = now.getTime() / 1000;
    const list = entries([msg(1, today, today + 3600), msg(2, today - 60, SET_ASIDE)], [], now, false, false);
    expect(list.map((e) => (e.kind === "group" ? `# ${e.label}` : e.message.id))).toEqual(["# Set aside", 2, "# Today", 1]);
  });
});

describe("pinned mail on the Other tab", () => {
  it("is drawn first in its own group, out of the kind groups", () => {
    const m = (id: number, from: string, pinned = false) => ({ id, date: 100 - id, fromAddress: from, snoozedUntil: null, pinned }) as unknown as MessageSummary;
    const items = [m(1, "news@a.example"), m(2, "no-reply@bank.example", true)];
    const list = otherEntries(items, { 1: "newsletter", 2: "notice" }, true, new Set(), [items[1]]);
    expect(list.map((e) => (e.kind === "group" ? `# ${e.label}` : e.message.id))).toEqual(["# Pinned", 2, "# Newsletters", 1]);
  });
});
