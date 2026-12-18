import type { Plan, Task } from "./dayPlan";

// Calendar and blocks use seconds. A session deadline is a JS timestamp.
export function focusMinutes(now: number, boundary?: number, estimate?: number, block?: number) {
  const available = boundary === undefined ? 30 : Math.floor((boundary - now) / 60);
  const target = block && block + 900 > now ? Math.ceil((block + 900 - Math.max(now, block)) / 60)
    : Math.ceil(estimate || 10);
  return Math.max(0, Math.min(available, target, 30));
}

type Sender = { accountId: number; fromAddress: string };
const sender = (m: Sender) => JSON.stringify([m.accountId, m.fromAddress.toLowerCase()]);

// Derive a preference from existing local choices. Repeated clicks on one message
// never teach it twice. A lower score only changes ordering within a group.
export function affinity(plan: Plan) {
  const scores = new Map<string, number>();
  if (plan.personalize !== false) {
    const choices = new Map<string, number>();
    for (const [key, action] of Object.entries(plan.actions)) {
      if (action !== "Waiting") choices.set(key, ["Reference", "Done"].includes(action) ? -1 : 1);
    }
    for (const task of plan.tasks) {
      if (task.source && (task.done || task.prioritized)) choices.set(task.source, 1);
    }
    for (const [key, score] of choices) {
      try {
        const [accountId, , , fromAddress] = JSON.parse(key);
        const id = sender({ accountId, fromAddress });
        scores.set(id, (scores.get(id) ?? 0) + score);
      } catch { /* Ignore obsolete message keys. */ }
    }
  }
  return (m: Sender) => {
    const score = scores.get(sender(m)) ?? 0;
    return Math.abs(score) >= 2 ? Math.sign(score) : 0;
  };
}

export function draftStatus(task: Task, drafts: { id: number }[], outbox: { id: number }[]) {
  if (task.done) return;
  if (task.queued !== undefined) return outbox.some(o => o.id === task.queued) ? "In Outbox" : "No longer in Outbox";
  if (task.draft !== undefined && !drafts.some(d => d.id === task.draft)) return "Draft unavailable";
}
