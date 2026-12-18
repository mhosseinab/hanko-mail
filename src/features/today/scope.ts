import { sourceKey, type Plan } from "../../lib/dayPlan";
import type { TodayData } from "../../state/today";
import type { MessageSummary, StoredDraft } from "../../types";

export function scoped(plan: Plan, data: TodayData | null, drafts: StoredDraft[], day: string) {
  const project = plan.scope?.startsWith("project:") ? plan.scope.slice(8) : undefined;
  const account = plan.scope?.startsWith("account:") ? Number(plan.scope.slice(8)) : undefined;
  const pool = plan.tasks.filter(a => {
    if (project) return a.project === project;
    if (!account) return true;
    const owner = a.account ?? drafts.find(d => d.id === a.draft)?.accountId;
    return owner ? owner === account : a.source?.startsWith("[" + account + ",");
  });
  const visibleDrafts = drafts.filter(d => project ? pool.some(a => a.draft === d.id) : !account || d.accountId === account);
  const base = { pool, account, project, visibleDrafts };
  if (!data || !plan.scope) return { ...base, t: data };
  const packs = Object.entries(plan.packs ?? {}).filter(([, pack]) => pack.project === project);
  const linked = new Set([...pool.flatMap(a => [a.source, a.blocked?.source, ...a.links ?? []]),
    ...packs.flatMap(([, pack]) => [...pack.mail, ...pack.files.map(f => f.source)])]);
  const match = (m: MessageSummary) => project ? linked.has(sourceKey(m)) : m.accountId === account;
  const meetings = data.meetings.filter(e => {
    const key = "event-" + e.id + "-" + day;
    return project ? packs.some(([id]) => id === key) || pool.some(a => a.event === key) : e.accountId === account;
  });
  const next = data.meetings.find(e => e.end > data.asOf);
  const guests = next && meetings.includes(next) ? data.guests : [];
  const deadline = (d: TodayData["deadlines"][number]) => project
    ? [...linked].some(k => k?.startsWith("[" + d.accountId + "," + d.id + ",")) : d.accountId === account;
  return { ...base, t: { ...data, meetings, guests, yourMove: data.yourMove.filter(match),
    theirMove: data.theirMove.filter(match), linked: data.linked.filter(match), local: data.local.filter(match),
    returning: data.returning.filter(match), deadlines: data.deadlines.filter(deadline), due: data.due.filter(deadline) } };
}
