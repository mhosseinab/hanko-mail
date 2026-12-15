import { expect, it } from "vitest";
import type { MessageDetail, SearchFilters } from "../types";
import { searchMessages } from "./search";

const ALL: SearchFilters = { accountId: null, hasAttachment: false, date: "any", after: null, before: null };
const mail = { accountId: 1, date: 0, fromName: "Clara", fromAddress: "clara@vogt.example", to: "me", toAddresses: "", ccAddresses: "", subject: "Papers", plain: "See the file." } as MessageDetail;
const found = (query: string) => searchMessages([mail], query, ALL, new Date(0), () => "The notice period is six months.").length;

it("finds a message by its file, its own text, or both together", () => {
  expect(["notice period", "papers", "papers notice", "papers missing"].map(found)).toEqual([1, 1, 1, 0]);
});

it("looks in files for words only, not for a subject", () => {
  expect(found("subject:notice")).toBe(0);
});
