import { describe, expect, it } from "vitest";
import { fuzzy } from "./fuzzy";

describe("fuzzy", () => {
  it("matches letters in order", () => expect(fuzzy("rcp", "Receipts")).toBe(true));
  it("ignores case and spaces", () => expect(fuzzy("A rch", "Archive")).toBe(true));
  it("needs the order", () => expect(fuzzy("pcr", "Receipts")).toBe(false));
  it("an empty query matches all", () => expect(fuzzy("", "Inbox")).toBe(true));
});
