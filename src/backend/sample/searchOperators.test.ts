import { describe, expect, it } from "vitest";
import { messages } from "./data";
import { SAMPLE_NOW } from "./clock";
import { searchMessages } from "../../lib/search";

const subjects = (query: string) => searchMessages(messages, query, { accountId: null, hasAttachment: false, date: "any", after: null, before: null }, SAMPLE_NOW).map((m) => m.subject);

describe("search operators in the sample", () => {
  it("narrows by sender, state and attachment without words", () => {
    expect(subjects("from:lena has:attachment")).toEqual(["Launch checklist — final review"]);
    expect(subjects("from:nina is:unread")).toEqual(["Design review moved to 14:00", "Agenda for Monday", "Design system review"]);
  });
  it("takes days: on or after, and before", () => {
    expect(subjects("from:theo after:2026-12-09 before:2026-12-10")).toEqual(["Re: Launch checklist — final review"]);
  });
});
