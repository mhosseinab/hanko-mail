import { describe, expect, it } from "vitest";
import type { MessageSummary } from "../../types";
import { narrow, senders } from "./filters";

const m = (id: number, fromName: string, date: number) => ({ id, fromName, fromAddress: `${id}@x.example`, date }) as MessageSummary;
const items = [m(1, "Lena", 10), m(2, "Theo", 30), m(3, "Lena", 20)];

describe("search filters", () => {
  it("lists each sender once, in order", () => expect(senders(items)).toEqual(["Lena", "Theo"]));
  it("keeps one sender's mail", () => expect(narrow(items, "Lena", "newest").map((x) => x.id)).toEqual([3, 1]));
  it("orders oldest first", () => expect(narrow(items, null, "oldest").map((x) => x.id)).toEqual([1, 3, 2]));
});
