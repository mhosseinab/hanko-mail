// The Other tab's sender groups (frames 7c–7f): a sender's mail, unread or not, is one group;
// opened, its header is followed by its messages, and a long group shows the newest five, every
// unread one and "Show all N".
import { describe, expect, it } from "vitest";
import type { MessageSummary } from "../../types";
import { initialsOf, otherEntries } from "./rows";

const m = (id: number, from: string, unread = false) => ({ id, date: 100 - id, fromAddress: from, fromName: from === "news@a.example" ? "Northstar Updates" : "", subject: "", unread, snoozedUntil: null, pinned: false }) as unknown as MessageSummary;
const kinds = Object.fromEntries(Array.from({ length: 30 }, (_, i) => [i, "newsletter"])) as Record<number, "newsletter">;
type Entries = ReturnType<typeof otherEntries>;
const shape = (e: Entries) =>
  e.map((x) => (x.kind === "group" ? `# ${x.label}` : x.kind === "sender" ? `${x.message.id}+${x.ids.length - 1}${x.open ? " open" : ""}` : x.kind === "more" ? `Show all ${x.count}` : `${x.child ? "  " : ""}${x.message.id}${x.child?.last ? " last" : ""}`));

describe("the Other tab's sender groups (frames 7c–7f)", () => {
  it("keeps unread mail inside its sender's group", () =>
    expect(shape(otherEntries([m(1, "news@a.example", true), m(2, "news@a.example", true), m(3, "news@a.example"), m(4, "news@a.example"), m(5, "news@b.example")], kinds, true, new Set()))).toEqual(["# Newsletters", "1+3", "5"]));
  it("says how many unread messages a group holds", () => {
    const [, group] = otherEntries([m(1, "news@a.example"), m(2, "news@a.example", true), m(3, "news@a.example", true)], kinds, true, new Set());
    expect(group.kind === "sender" && group.mail.filter((x) => x.unread).length).toBe(2);
  });
  it("follows an open group's header with its messages, the last one ending the block", () =>
    expect(shape(otherEntries([m(1, "news@a.example", true), m(2, "news@a.example"), m(3, "news@a.example")], kinds, true, new Set(["news@a.example"])))).toEqual(["# Newsletters", "1+2 open", "  1", "  2", "  3 last"]));
  it("shows the newest five of a long group, every unread one, and Show all", () => {
    const long = Array.from({ length: 9 }, (_, i) => m(10 + i, "news@a.example", i === 7));
    expect(shape(otherEntries(long, kinds, true, new Set(["news@a.example"])))).toEqual(["# Newsletters", "10+8 open", "  10", "  11", "  12", "  13", "  14", "  17", "Show all 9"]);
    expect(shape(otherEntries(long, kinds, true, new Set(["news@a.example"]), [], true, new Set(["news@a.example"]))).slice(-2)).toEqual(["  17", "  18 last"]);
  });
  it("shows up to six messages of a group in full", () =>
    expect(shape(otherEntries(Array.from({ length: 6 }, (_, i) => m(10 + i, "news@a.example")), kinds, true, new Set(["news@a.example"]))).at(-1)).toBe("  15 last"));
});

describe("initials of a one-word name written in two parts", () => {
  it("takes the capital of each part, as GitHub's GH", () => {
    expect(initialsOf("GitHub")).toBe("GH");
    expect(initialsOf("Papertrail")).toBe("P");
    expect(initialsOf("Northstar Updates")).toBe("NU");
  });
});
