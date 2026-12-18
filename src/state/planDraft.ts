import { readPlan } from "../lib/dayPlan";
import type { AppState } from "./types";

// The composer replaces a draft id on queue, undo and edit. Keep the task
// attached to the exact transition instead of guessing from a subject line.
export function linkPlanDraft(s: AppState, outboxId: number, draftId?: number, restore = false) {
  const plan = readPlan(s.settings.today_plan);
  const tasks = plan.tasks.map(task => {
    if (restore && task.queued === outboxId) return { ...task, queued: undefined, draft: draftId };
    if (!restore && draftId !== undefined && task.draft === draftId)
      return { ...task, draft: undefined, queued: outboxId };
    return task;
  });
  if (tasks.some((t, i) => t !== plan.tasks[i])) void s.setSetting("today_plan", JSON.stringify({ ...plan, tasks }));
}
