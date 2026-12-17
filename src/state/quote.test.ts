// Who a reply goes to.
import { expect, it } from "vitest";
import type { MessageDetail } from "../types";
import { replyRecipients } from "./quote";

const sent = { fromName: "Ann", fromAddress: "ann@work.example", toAddresses: "lena@example.test, Theo <theo@example.test>", ccAddresses: "ann@work.example, kai@example.test" } as MessageDetail;

it("a reply to all on your own sent message goes to its recipients, not to you", () => {
  expect(replyRecipients(sent, true, "ann@work.example")).toEqual({ to: "lena@example.test, Theo <theo@example.test>", cc: "kai@example.test" });
});

it("a reply on your own sent message goes to whom it was sent to", () => {
  expect(replyRecipients(sent, false, "Ann@Work.example")).toEqual({ to: "lena@example.test, Theo <theo@example.test>", cc: "" });
});

it("a reply to someone else's message goes to its sender", () => {
  const m = { ...sent, fromName: "Lena", fromAddress: "lena@example.test", toAddresses: "ann@work.example" } as MessageDetail;
  expect(replyRecipients(m, false, "ann@work.example")).toEqual({ to: "Lena <lena@example.test>", cc: "" });
  expect(replyRecipients(m, true, "ann@work.example")).toEqual({ to: "Lena <lena@example.test>", cc: "kai@example.test" });
});
