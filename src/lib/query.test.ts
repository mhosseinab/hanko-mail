import { describe, expect, it } from "vitest";
import { parseQuery } from "./query";

describe("the search box language", () => {
  it("reads every operator", () => {
    const read = parseQuery('from:"Harbour Print" to:alex after:2026-12-01 before:2026-12-10 is:unread has:attachment invoice');
    expect(read).toEqual({ words: ["invoice"], from: ["harbour print"], to: ["alex"], subject: [], unread: true, flagged: false, hasAttachment: true, after: new Date(2026, 11, 1).getTime() / 1000, before: new Date(2026, 11, 10).getTime() / 1000 });
  });
  it("searches unknown operators and bad dates as text", () => {
    expect(parseQuery("re:hello before:soon 10:30 from:").words).toEqual(["re:hello", "before:soon", "10:30", "from:"]);
  });
});
