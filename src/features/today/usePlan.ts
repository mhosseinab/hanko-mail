import { useEffect, useMemo, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { affinity } from "../../lib/todayTools";
import { useApp } from "../../state";
import type { MessageSummary, StoredDraft } from "../../types";
import { actionFor, dayKey, readPlan, sourceKey, type Plan, type Task } from "../../lib/dayPlan";

import { scoped } from "./scope";
import { defaults, freeTime } from "../../lib/workHours";
import { inspectMail } from "../../lib/todayInsights";

type Page = "views" | "week" | "check" | "home" | "choose" | "review" | "changes" | "prepare" | "reading" | "task" | "waiting" | "mail";
export type Planner = ReturnType<typeof usePlan>;
export const time = (at: number) => new Date(at * 1000).toTimeString().slice(0, 5);

export function usePlan() {
  const s = useApp(useShallow(state => ({
    accounts: state.accounts, calendarAccounts: state.calendarAccounts, settings: state.settings,
    deadlines: state.deadlines, drafts: state.drafts, outbox: state.outbox, today: state.today,
    todayReady: state.todayReady, todayLoading: state.todayLoading, todayError: state.todayError,
    failed: Object.values(state.progress).some(x => x.phase === "error"),
    loadToday: state.loadToday, setSetting: state.setSetting, showToast: state.showToast,
    openFromToday: state.openFromToday, openEventFromToday: state.openEventFromToday,
    compose: state.compose, openLink: state.openLink, openDraft: state.openDraft, setView: state.setView,
    setTab: state.setTab, selectFolder: state.selectFolder, setFollowUp: state.setFollowUp,
    packFiles: state.packFiles, viewFile: state.viewFile, setDeadline: state.setDeadline,
    suggestPriorities: state.suggestPriorities, replyInSession: state.replyInSession,
  })));
  const has = (part: typeof s.todayReady[number]) => s.todayReady.includes(part);
  const [page, go] = useState<Page>("home");
  const [key, select] = useState("");
  const [now, tick] = useState(() => new Date());
  const plan = useMemo(() => readPlan(s.settings.today_plan), [s.settings.today_plan]);
  const day = dayKey(now);
  const { t, pool, project, account, visibleDrafts } = useMemo(() => scoped(plan, s.today, s.drafts, day), [plan, s.today, s.drafts, day]);
  const preference = useMemo(() => affinity(plan), [plan]);
  const links = useMemo(() => JSON.stringify([plan.actions, plan.packs, plan.references, plan.reminders, plan.review,
    plan.tasks.filter(a => !a.done).map(a => [a.source, a.links, a.blocked?.source])]), [plan]);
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
  const needsReview = (a: Task) => a.blocked && !a.done && a.day && (a.blocked.review <= day ||
    (a.blocked.source && (t?.incoming[a.blocked.source] ?? 0) > a.blocked.since));
  const tasks = pool.filter(a => needsReview(a) || a.day === day || (a.day && a.day < day && !a.done));
  const open = tasks.filter(a => !a.done);
  const action = useMemo(() => {
    const choices = new Map<MessageSummary, ReturnType<typeof actionFor>>();
    return (m: MessageSummary) => {
      if (!choices.has(m)) choices.set(m, plan.actions[sourceKey(m)] ?? actionFor(m));
      return choices.get(m)!;
    };
  }, [plan, t?.yourMove, t?.linked]);
  const all = [...t?.yourMove ?? [], ...t?.linked ?? []];
  const settled = new Set(pool.filter(a => a.done || a.day > day).map(a => a.source));
  for (const a of open) settled.delete(a.source);
  const yours = (t?.yourMove ?? []).filter(m => !["Reference", "Done", "Waiting"].includes(action(m))
    && !settled.has(sourceKey(m))).sort((a, b) => preference(b) - preference(a));
  const waiting = all.filter(m => action(m) === "Waiting" && !t?.covered[sourceKey(m)]);
  const drafts = visibleDrafts.filter(d => !d.outboxId && plan.hidden?.[d.id] !== d.updatedAt);
  const change = (a: Task, patch: Partial<Task>) => {
    const latest = readPlan(useApp.getState().settings.today_plan);
    const resetReview = (patch.day !== undefined && patch.day !== a.day) || patch.done !== undefined;
    return save({ tasks: latest.tasks.map(x => x.id === a.id ? {
      ...x, completed: patch.done === undefined ? x.completed : patch.done ? day : undefined,
      postponed: patch.day && x.day && patch.day > x.day && patch.day > day ? (x.postponed ?? 0) + 1 : x.postponed,
      keptOn: resetReview ? undefined : x.keptOn, ...patch,
    } : x) });
  };
  const add = (title: string, m?: MessageSummary, draft?: StoredDraft, extra: Partial<Task> = {}, force = false) => {
    const source = m && sourceKey(m);
    const found = !force && pool.find(a => (source && a.source === source) || (draft && a.draft === draft.id));
    const task = { id: crypto.randomUUID?.() ?? `${Date.now()}-${Math.random()}`, title: title.trim() || "(No subject)",
      day, done: false, source, draft: draft?.id, account: m?.accountId ?? draft?.accountId ?? account, project, ...extra };
    const added = found ? change(found, { day, done: false }) : save({ tasks: [...plan.tasks, task] });
    show("home");
    void added.then(ok => { if (ok) s.showToast(extra.day && extra.day !== day ? "Task scheduled." : "Added to your plan for today."); });
  };
  const resume = (id: number) => {
    if (!s.drafts.some(d => d.id === id)) return s.showToast("Draft unavailable");
    s.selectFolder(-5);
    s.openDraft(id);
  };
  const seconds = Math.floor(now.getTime() / 1000);
  const meeting = t?.meetings.find(e => e.end > seconds);
  const library = [...new Map([...t?.local ?? [], ...t?.theirMove ?? [], ...all].map(m => [sourceKey(m), m])).values()];
  const findings = useMemo(() => (t?.local ?? []).flatMap(m => {
    const id = sourceKey(m);
    if (plan.ignored?.[id] || plan.actions[id] === "Done" || m.date < seconds - 7 * 86400) return [];
    const detail = inspectMail(m, t!.sentKeys.includes(id));
    return detail ? [{ m, detail }] : [];
  }), [t?.local, t?.sentKeys, plan, seconds]);
  const ready = open.filter(a => !a.blocked);
  const hours = plan.hours ?? defaults;
  const free = !t || !has("calendar") || t.unavailable || s.todayError || s.calendarAccounts?.some(a => a.error) || s.failed
    ? null : freeTime(now, t.busy, hours);
  return { has, pool, account, project, ready, library, findings, free, hours, s, t, preference, plan, page, show, key, tasks, open, save, change, add, day, now, seconds, meeting, drafts, resume, action, yours, waiting, all };
}
