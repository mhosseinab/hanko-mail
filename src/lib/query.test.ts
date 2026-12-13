import { describe, expect, it } from "vitest";
import type { SearchPlan } from "../types";
import { parseQuery, planQuery } from "./query";

const plan = (over: Partial<SearchPlan>): SearchPlan => ({ operation: "list", words: [], from: "", to: "", after: "", before: "", unread: false, flagged: false, hasAttachment: false, messageId: null, earlier: [], ...over });

describe("a plan as a search", () => {
  it("writes every filter as its operator", () => {
    expect(planQuery(plan({ from: "Lena", to: "alex@northstar.example", words: ["launch"], after: "2026-12-01", unread: true, flagged: true, hasAttachment: true }))).toBe("from:Lena to:alex@northstar.example after:2026-12-01 is:unread is:flagged has:attachment launch");
  });
  it("keeps names of more words together, and drops quotes inside them", () => {
    expect(planQuery(plan({ from: 'Harbour "HP" Print', words: ["due date"] }))).toBe('from:"Harbour HP Print" "due date"');
  });
  it("ends before the day after the last day, over the end of a year", () => {
    expect(planQuery(plan({ before: "2026-12-31" }))).toBe("before:2027-01-01");
  });
  it("uses one word, in its shortest form: the box wants every word, a plan any of them", () => {
    expect(planQuery(plan({ words: ["invoices", "bill", "invoice"] }))).toBe("invoice");
  });
  it("is empty for a plan of only a conversation", () => {
    expect(planQuery(plan({ messageId: 4 }))).toBe("");
  });
});

describe("the search box language", () => {
  it("reads back what a plan wrote", () => {
    const read = parseQuery(planQuery(plan({ from: "Harbour Print", to: "alex", words: ["invoice"], after: "2026-12-01", before: "2026-12-09", unread: true, hasAttachment: true })));
    expect(read).toEqual({ words: ["invoice"], from: ["harbour print"], to: ["alex"], subject: [], unread: true, flagged: false, hasAttachment: true, after: new Date(2026, 11, 1).getTime() / 1000, before: new Date(2026, 11, 10).getTime() / 1000 });
  });
  it("searches unknown operators and bad dates as text", () => {
    expect(parseQuery("re:hello before:soon 10:30 from:").words).toEqual(["re:hello", "before:soon", "10:30", "from:"]);
  });
});
