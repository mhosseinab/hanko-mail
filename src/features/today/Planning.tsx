import { sourceKey, type Task } from "../../lib/dayPlan";
import { draftStatus, focusMinutes } from "../../lib/todayTools";
import { Button } from "../../ui/Button";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import type { Planner } from "./usePlan";

export function FirstStep({ p }: { p: Planner }) {
  const request = p.yours.find(m => p.action(m) !== "Check" && !p.plan.tasks.some(t => t.source === sourceKey(m)));
  const draft = p.drafts[0];
  return <div className="flex flex-col items-start gap-2">
    <Text>Choose one thing to finish first.</Text>
    {request && <TextButton link truncate label={`Review request · ${request.subject || "(No subject)"}`} onClick={() => p.show("mail", sourceKey(request))} />}
    {draft && <TextButton link truncate label={`Plan a draft · ${draft.subject || "(No subject)"}`} onClick={() => p.add(draft.subject, undefined, draft)} />}
  </div>;
}

export function ProgressCheck({ p, task }: { p: Planner; task: Task }) {
  const status = draftStatus(task, p.s.drafts, p.s.outbox);
  const reply = task.source && p.t?.sentReplies[task.source];
  if (task.done || (!status && (!reply || reply <= (task.reviewedReply ?? 0)))) return null;
  if (status === "In Outbox") return <Text variant="small">In Outbox</Text>;
  return <div className="flex flex-wrap items-center gap-2">
    <Text variant="small" tone="brand">{status ?? "Later reply in Sent"} · Finished?</Text>
    <Button size={28} onClick={() => void p.change(task, { done: true })}>Mark complete</Button>
    <Button size={28} onClick={() => void p.change(task, status
      ? { queued: undefined, draft: undefined } : { reviewedReply: reply || undefined })}>Keep open</Button>
  </div>;
}

export function focusPlan(p: Planner) {
  const { ready: open, plan, seconds, day, t } = p;
  const session = plan.session;
  const end = new Date(p.now).setHours(24, 0, 0, 0) / 1000;
  const next = t?.meetings.find(m => m.at > seconds);
  const gap = p.free?.gaps.find(g => g.at <= Math.ceil(seconds / 60) * 60);
  const boundary = p.s.today?.busy.filter(b => b.at > seconds).sort((a,b) => a.at - b.at)[0];
  const limit = Math.min(end, gap?.end ?? end, boundary ? boundary.at - p.hours.buffer * 60 : end);
  const block = plan.block && plan.block <= seconds + 300 ? plan.block : undefined;
  const available = focusMinutes(seconds, limit, 30, block);
  const remaining = session?.queue.flatMap(id => open.filter(a => a.id === id)) ?? [];
  const candidates = remaining.length ? remaining : open;
  const fit = candidates.find(a => (a.minutes || 10) <= available) ?? candidates[0];
  const minutes = focusMinutes(seconds, limit, fit?.minutes, block);
  const start = () => {
    const now = Date.now();
    const duration = Math.min(minutes, Math.floor((limit * 1000 - now) / 60000));
    if (!fit || duration < 1) {
      p.s.showToast("No full minute left before the next event. Check your agenda.");
      return;
    }
    const queue = [fit, ...candidates.filter(a => a !== fit)].map(a => a.id);
    void p.save({ session: { queue, minutes: duration, day, until: now + duration * 60000 }, block: block ? undefined : plan.block });
  };
  return { start, minutes, fit, remaining, next };
}
