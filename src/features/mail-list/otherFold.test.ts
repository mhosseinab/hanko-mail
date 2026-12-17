// The Other tab's read mail (frame 7b): unread mail never folds, read mail folds into one line
// under the sender's row, and the line says how many, from whom, and that they are read.
import { describe, expect, it } from "vitest";
import type { MessageSummary } from "../../types";
import { initialsOf, otherEntries } from "./rows";

const m = (id: number, from: string, unread = false, subject = "") => ({ id, date: 100 - id, fromAddress: from, fromName: from === "news@a.example" ? "Northstar Updates" : "", subject, unread, snoozedUntil: null, pinned: false }) as unknown as MessageSummary;
const kinds = { 1: "newsletter", 2: "newsletter", 3: "newsletter", 4: "newsletter", 5: "newsletter" } as const;
const shape = (e: ReturnType<typeof otherEntries>) => e.map((x) => (x.kind === "group" ? `# ${x.label}` : x.kind === "sender" ? `${x.message.id}+${x.ids.length - 1}${x.open ? " open" : ""}` : `${x.message.id}`));
const folded = (items: MessageSummary[], k: Partial<Record<number, "newsletter" | "notice">> = kinds) => otherEntries(items, k, true, new Set()).flatMap((e) => (e.kind === "sender" ? [e.fold] : []));

describe("the Other tab's read mail (frame 7b)", () => {
  it("never folds unread mail: each unread message keeps its row, the read ones fold under the last", () =>
    expect(shape(otherEntries([m(1, "news@a.example", true), m(2, "news@a.example", true), m(3, "news@a.example"), m(4, "news@a.example"), m(5, "news@b.example")], kinds, true, new Set()))).toEqual(["# Newsletters", "1", "2+2", "5"]));
  it("keeps mail read during this visit on its own row", () =>
    expect(shape(otherEntries([m(1, "news@a.example"), m(2, "news@a.example"), m(3, "news@a.example")], kinds, true, new Set(), [], true, new Set([2])))).toEqual(["# Newsletters", "1", "2+1"]));
  it("names the folded mail: how many, from whom, and that they are read", () => {
    expect(folded([m(1, "news@a.example", true), m(2, "news@a.example"), m(3, "news@a.example"), m(4, "news@a.example"), m(5, "news@a.example")])).toEqual(["4 earlier from Northstar Updates, all read"]);
    expect(folded([m(1, "news@b.example", true), m(2, "news@b.example")])).toEqual(["1 earlier from news@b.example, read"]);
  });
  it("calls folded notifications that are all receipts by what they are", () => {
    const notice = { 1: "notice", 2: "notice", 3: "notice" } as const;
    expect(folded([m(1, "r@p.example", false, "Your monthly receipt"), m(2, "r@p.example", false, "Your November receipt"), m(3, "r@p.example", false, "Your October receipt")], notice)).toEqual(["2 earlier receipts, all read"]);
    expect(folded([m(1, "r@p.example", false, "Receipt"), m(2, "r@p.example", false, "Your receipt")], notice)).toEqual(["1 earlier receipt, read"]);
    expect(folded([m(1, "r@p.example"), m(2, "r@p.example", false, "Your receipt"), m(3, "r@p.example", false, "Password changed")], notice)).toEqual(["2 earlier from r@p.example, all read"]);
  });
  it("shows a sender's folded mail under the line when opened", () =>
    expect(shape(otherEntries([m(1, "news@a.example", true), m(2, "news@a.example"), m(3, "news@a.example")], kinds, true, new Set(["news@a.example"])))).toEqual(["# Newsletters", "1+2 open", "1", "2", "3"]));
});

describe("initials of a one-word name written in two parts", () => {
  it("takes the capital of each part, as GitHub's GH", () => {
    expect(initialsOf("GitHub")).toBe("GH");
    expect(initialsOf("Papertrail")).toBe("P");
    expect(initialsOf("Northstar Updates")).toBe("NU");
  });
});
