import { expect, it } from "vitest";
import { actionFor, dayKey, sourceKey, changes } from "./dayPlan";

const mail = { id: 1, accountId: 2, date: 500, fromAddress: "lee@example.org", subject: "Subscription confirmed", preview: "Any questions?" };
it("doesn't turn transactions into reply requests", () => {
  expect(actionFor(mail)).toBe("Reference");
  expect(actionFor({ ...mail, subject: "Can you send the contract?" })).toBe("Reply");
  expect(actionFor({ ...mail, subject: "Please review the contract" })).toBe("Review");
  expect(actionFor({ ...mail, subject: "Thanks", preview: "" })).toBe("Check");
});
it("distinguishes recycled message ids and local day boundaries", () => {
  expect(sourceKey(mail)).not.toBe(sourceKey({ ...mail, date: 501 }));
  expect(dayKey(new Date(2026, 11, 31, 23), 1)).toBe("2027-01-01");
});
it("does not describe backfill as new mail and detects moved meetings", () => {
  const prior = { at: 501, events: { 3: 600 }, waiting: [] };
  const diff = changes(prior, [mail, { ...mail, date: 502 }], [{ id: 3, at: 700 }]);
  expect(diff.mail.map(m => m.date)).toEqual([502]);
  expect(diff.moved).toHaveLength(1);
});
