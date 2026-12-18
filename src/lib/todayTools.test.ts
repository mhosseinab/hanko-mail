import { expect, it } from "vitest";
import { focusMinutes, affinity, draftStatus } from "./todayTools";
import { sourceKey, type Plan } from "./dayPlan";

it("fits estimates around meetings and honors the remaining local focus block", () => {
  expect(focusMinutes(100, 1200, 5)).toBe(5);
  expect(focusMinutes(100, 420, 20)).toBe(5);
  expect(focusMinutes(100, 2000, 5, 100)).toBe(15);
  expect(focusMinutes(400, 2000, 20, 100)).toBe(10);
  expect(focusMinutes(100, 120, 10)).toBe(0);
  expect(focusMinutes(100, undefined)).toBe(10);
});

it("learns from distinct local decisions without mixing accounts or hiding messages", () => {
  const m = { id: 1, date: 3, accountId: 1, fromAddress: "lee@example.org" };
  const key = sourceKey(m);
  const plan: Plan = { actions: { [key]: "Done" }, tasks: [] };
  expect(affinity(plan)(m)).toBe(0);
  plan.actions[sourceKey({ ...m, id: 2 })] = "Reference";
  expect(affinity(plan)(m)).toBeLessThan(0);
  expect(affinity(plan)({ ...m, accountId: 2 })).toBe(0);
  plan.actions = {};
  plan.tasks = [1,2].map(id => ({ id: String(id), day: "2026-01-01", source: sourceKey({ ...m, id }), title: "Work", done: true }));
  expect(affinity(plan)(m)).toBeGreaterThan(0);
  plan.personalize = false;
  expect(affinity(plan)(m)).toBe(0);
});

it("distinguishes a missing draft from a queued message and never assumes delivery", () => {
  const task = { id: "1", title: "Write", day: "", done: false, draft: 5 };
  expect(draftStatus(task, [], [])).toBe("Draft unavailable");
  expect(draftStatus({ ...task, queued: 7 }, [], [{ id: 7 }])).toBe("In Outbox");
  expect(draftStatus({ ...task, queued: 7 }, [], [])).toBe("No longer in Outbox");
});
