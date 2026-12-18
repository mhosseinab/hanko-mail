import { backend } from "../backend";
import { dayKey, sourceKey, type Plan } from "../lib/dayPlan";
import type { MessageSummary } from "../types";
import type { AppState } from "./types";

// A task can outlive its inbox row. Resolve using local summaries, checking the full
// identity before offering an old link, since SQLite may reuse a deleted message id.
export async function linkedMail(plan: Plan, yours: MessageSummary[], sent: MessageSummary[], folders: AppState["folders"], threadFor: typeof backend.threadMessages) {
  const linked: MessageSummary[] = [], replies = new Map<number, MessageSummary>();
  const waiting = new Set(plan.review?.waiting ?? []);
  const keys = new Set([
    ...plan.tasks.flatMap(a => !a.done && a.source ? [a.source] : []),
    ...Object.keys(plan.actions).filter(k => plan.actions[k] === "Waiting" || plan.references?.[k] === dayKey(new Date())),
    ...waiting,
    ...plan.tasks.filter(a => !a.done).flatMap(a => [...a.links ?? [], ...a.blocked?.source ? [a.blocked.source] : []]),
    ...Object.entries(plan.packs ?? {}).filter(([key]) => key.endsWith(dayKey(new Date()))).flatMap(([, pack]) => [...pack.mail, ...pack.files.map(f => f.source)]),
    ...Object.keys(plan.references ?? {}).filter(k => plan.references?.[k] === dayKey(new Date())),
    ...Object.keys(plan.reminders ?? {}),
  ]);
  const covered: Record<string, string> = {}, sentReplies: Record<string, number> = {};
  const present = new Set([...yours, ...sent].map(sourceKey));
  const reminders = new Set(sent.map(sourceKey));
  const manual = new Set(Object.keys(plan.actions).filter(k => plan.actions[k] === "Waiting"));
  const active = new Set(plan.tasks.flatMap(a => !a.done && a.source ? [a.source] : []));
  const incoming: Record<string, number> = {};
  const blockers = new Set(plan.tasks.map(a => a.blocked?.source));
  for (const key of present) if (!blockers.has(key) && !manual.has(key) && !active.has(key) && !waiting.has(key)) keys.delete(key);
  const conversations = await inBatches([...keys], async key => {
    let id: number;
    try { id = JSON.parse(key)[1]; } catch { return []; }
    return Number.isSafeInteger(id) ? threadFor(id) : [];
  });
  let index = 0;
  for (const key of keys) {
    const thread = conversations[index++];
    const original = thread.find(m => sourceKey(m) === key);
    if (!original) continue;
    if (!present.has(key)) linked.push(original);
    const same = thread.filter(m => m.accountId === original.accountId);
    if (manual.has(key)) {
      const group = same.map(sourceKey);
      const primary = group.find(k => reminders.has(k)) ?? group.filter(k => manual.has(k)).sort()[0];
      if (primary && primary !== key) covered[key] = primary;
    }
    for (const m of same) {
      if (m.date > original.date && m.fromAddress.toLowerCase() !== m.accountAddress.toLowerCase())
        incoming[key] = Math.max(incoming[key] ?? 0, m.date);
      if (m.date > original.date && folders.some(f => f.id === m.folderId && f.accountId === m.accountId && f.role === "sent"))
        sentReplies[key] = Math.max(sentReplies[key] ?? 0, m.date);
    }
    if (waiting.has(key)) {
      for (const m of same) {
        if (m.date > Math.max(plan.review!.at, original.date) && m.fromAddress.toLowerCase() !== m.accountAddress.toLowerCase())
          replies.set(m.id, m);
      }
    }
  }
  return { linked, incoming, covered, sentReplies, replies: [...replies.values()] };
}

// Keep IPC bounded even when a plan has many reminders or linked messages.
export async function inBatches<T, R>(items: T[], read: (item: T) => Promise<R>) {
  const result: R[] = [];
  for (let i = 0; i < items.length; i += 6)
    result.push(...await Promise.all(items.slice(i, i + 6).map(read)));
  return result;
}

// The review and the suggestions use the same newest inbox page.
export async function localMail(folders: AppState["folders"], since?: number) {
  let partial = false;
  const recent = (id: number, limit: number) => backend.listMessages(id, null, limit, 0, null)
    .catch((error) => { if (id === -1 && since) throw error; partial = true; return []; });
  const sent = folders.filter(f => f.role === "sent");
  const [inbox, ...outgoing] = await Promise.all([recent(-1, since ? 500 : 150), ...sent.map(f => recent(f.id, 50))]);
  const local = [...inbox.slice(0, 150), ...outgoing.flat()];
  const review = since ? inbox : [];
  while (since && review.length && review.length % 500 === 0 && review.at(-1)!.date > since) {
    const page = await backend.listMessages(-1, null, 500, review.length, null);
    review.push(...page);
    if (page.length < 500) break;
  }
  return { local, sentKeys: outgoing.flat().map(sourceKey), partial, recent: since ? review.filter(m => m.date > since) : [] };
}
