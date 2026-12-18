import { useEffect, useMemo, useState } from "react";
import { affinity } from "../../lib/todayTools";
import { useApp } from "../../state";
import type { MessageSummary, StoredDraft } from "../../types";
import { actionFor, dayKey, readPlan, sourceKey, type Plan, type Task } from "../../lib/dayPlan";

type Page = "home" | "choose" | "review" | "changes" | "prepare" | "reading" | "task" | "waiting" | "mail";
export type Planner = ReturnType<typeof usePlan>;
export const time = (at: number) => new Date(at * 1000).toTimeString().slice(0, 5);

export function usePlan() {
  const s = useApp();
  const [page, go] = useState<Page>("home");
  const [key, select] = useState("");
  const [now, tick] = useState(() => new Date());
  const plan = useMemo(() => readPlan(s.settings.today_plan), [s.settings.today_plan]);
  const day = dayKey(now);
  const t = s.today;
  const preference = useMemo(() => affinity(plan), [plan]);
  const links = JSON.stringify([plan.actions, plan.tasks.filter(a => a.source && !a.done).map(a => a.source)]);
  useEffect(() => {
    const refresh = () => { tick(new Date()); void useApp.getState().loadToday(); };
    refresh();
    const timer = setInterval(refresh, 60000);
    window.addEventListener("focus", refresh);
    return () => { clearInterval(timer); window.removeEventListener("focus", refresh); };
  }, [s.deadlines, s.drafts, day, links]);
  const save = (patch: Partial<Plan>) => {
    const latest = readPlan(useApp.getState().settings.today_plan);
    return s.setSetting("today_plan", JSON.stringify({ ...latest, ...patch }));
  };
  const show = (next: Page, id = "") => { select(id); go(next); };
  const tasks = plan.tasks.filter(a => a.day === day || (a.day && a.day < day && !a.done));
  const open = tasks.filter(a => !a.done);
  const action = (m: MessageSummary) => plan.actions[sourceKey(m)] ?? actionFor(m);
  const all = [...t?.yourMove ?? [], ...t?.linked ?? []];
  const yours = (t?.yourMove ?? []).filter(m => !["Reference", "Done", "Waiting"].includes(action(m))
    && !plan.tasks.some(a => a.source === sourceKey(m) && (a.done || a.day > day))).sort((a, b) => preference(b) - preference(a));
  const waiting = all.filter(m => action(m) === "Waiting" && !t?.covered[sourceKey(m)]);
  const drafts = s.drafts.filter(d => !d.outboxId && plan.hidden?.[d.id] !== d.updatedAt);
  const change = (a: Task, patch: Partial<Task>) => {
    const latest = readPlan(useApp.getState().settings.today_plan);
    const resetReview = (patch.day !== undefined && patch.day !== a.day) || patch.done !== undefined;
    return save({ tasks: latest.tasks.map(x => x.id === a.id ? {
      ...x, keptOn: resetReview ? undefined : x.keptOn, ...patch,
    } : x) });
  };
  const add = (title: string, m?: MessageSummary, draft?: StoredDraft) => {
    const source = m && sourceKey(m);
    const found = plan.tasks.find(a => (source && a.source === source) || (draft && a.draft === draft.id));
    const added = found ? change(found, { day, done: false }) : save({ tasks: [...plan.tasks, { id: crypto.randomUUID?.() ?? `${Date.now()}-${Math.random()}`, title: title.trim() || "(No subject)", day, done: false, source, draft: draft?.id }] });
    show("home");
    void added.then(ok => { if (ok) s.showToast("Added to your plan for today."); });
  };
  const resume = (id: number) => {
    if (!s.drafts.some(d => d.id === id)) return s.showToast("Draft unavailable");
    s.selectFolder(-5);
    s.openDraft(id);
  };
  const seconds = Math.floor(now.getTime() / 1000);
  const meeting = t?.meetings.find(e => e.end > seconds);
  return { s, t, preference, plan, page, show, key, tasks, open, save, change, add, day, now, seconds, meeting, drafts, resume, action, yours, waiting, all };
}
