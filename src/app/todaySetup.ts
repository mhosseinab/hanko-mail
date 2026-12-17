// The browser's Today screen uses the existing sample mailbox. Never seed a desktop plan.
import { messages } from "../backend/sample/data";
import { settings } from "../backend/sample/state";
import { dayKey, sourceKey, type Plan } from "../lib/dayPlan";
import { useApp } from "../state";

export function todayState() {
  const day = dayKey(new Date());
  const launch = messages.find(m => m.subject === "Launch checklist — final review")!;
  const coffee = messages.find(m => m.subject === "Coffee next week?")!;
  const plan: Plan = {
    actions: {},
    tasks: [
      { id: "launch", title: "Review the launch checklist", source: sourceKey(launch), day, done: false, minutes: 10,
        checks: ["Confirm the homepage headline", "Check mobile navigation", "List remaining launch blockers"].map((label, i) => ({ label, done: i === 1 })) },
      { id: "coffee", title: "Confirm coffee with Marcus", source: sourceKey(coffee), day, done: false, minutes: 5 },
      { id: "draft", title: "Finish the release update", draft: 1, day, done: false, minutes: 10 },
    ],
    review: { at: launch.date - 1, events: {}, waiting: [] },
  };
  settings.set("today_plan", JSON.stringify(plan));
  useApp.setState({ folderId: -13 });
}
