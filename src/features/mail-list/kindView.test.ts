// The Newsletters and Notifications views (frame 7): a heading per period ("This week · 3 unread"),
// and a sender's mail, unread or not, in one group under its newest message's period (frame 7c).
import { describe, expect, it } from "vitest";
import type { MessageSummary } from "../../types";
import { viewEntries } from "./rows";

const NOW = new Date(2026, 11, 17, 12);
const day = (d: number) => Math.floor(NOW.getTime() / 1000) - d * 86400;
const m = (id: number, from: string, days: number, unread = false) => ({ id, date: day(days), fromAddress: from, fromName: from === "news@a.example" ? "Northstar Updates" : "", subject: "", unread, snoozedUntil: null, pinned: false }) as unknown as MessageSummary;
type Entries = ReturnType<typeof viewEntries>;
const shape = (e: Entries) => e.map((x) => (x.kind === "group" ? `# ${x.label}${x.note ? ` · ${x.note}` : ""}` : x.kind === "sender" ? `${x.message.id}+${x.ids.length - 1}${x.open ? " open" : ""}` : x.kind === "more" ? "Show all" : `${x.message.id}`));

describe("a view of one kind of mail (frame 7)", () => {
  const items = [m(1, "news@a.example", 1, true), m(2, "news@a.example", 2, true), m(3, "news@b.example", 3), m(4, "news@a.example", 9), m(5, "news@a.example", 16), m(6, "news@c.example", 40, true)];

  it("heads this week's rows with their unread count, a sender's mail in one group under its newest", () =>
    expect(shape(viewEntries(items, "newsletter", true, new Set(), NOW))).toEqual(["# This week · 2 unread", "1+3", "3", "# November · 1 unread", "6"]));

  it("names the heading without a count when everything in it is read", () =>
    expect(shape(viewEntries([m(3, "news@b.example", 3)], "newsletter", true, new Set(), NOW))).toEqual(["# This week", "3"]));

  it("gives each heading the view's icon and the messages of its rows", () => {
    const heads = viewEntries(items, "notice", true, new Set(), NOW).flatMap((e) => (e.kind === "group" ? [e] : []));
    expect(heads.map((h) => [h.icon, h.ids])).toEqual([["receipt", [1, 2, 4, 5, 3]], ["receipt", [6]]]);
  });

  it("opens a sender's group in place, under the period of its newest message", () =>
    expect(shape(viewEntries(items, "newsletter", true, new Set(["news@a.example"]), NOW))).toEqual(["# This week · 2 unread", "1+3 open", "1", "2", "4", "5", "3", "# November · 1 unread", "6"]));

  it("lists every message on its own row with grouping by sender off", () =>
    expect(shape(viewEntries(items, "newsletter", false, new Set(), NOW))).toEqual(["# This week · 2 unread", "1", "2", "3", "# December", "4", "5", "# November · 1 unread", "6"]));
});
