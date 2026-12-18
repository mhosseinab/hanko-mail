import { alertKind, localDay } from "./todayInsights";
import type { Hours, Repeat } from "./workHours";
import type { MessageSummary } from "../types";

type Source = Pick<MessageSummary, "accountId" | "id" | "date" | "fromAddress">;
export const sourceKey = (m: Source) => JSON.stringify([m.accountId, m.id, m.date, m.fromAddress]);
export const dayKey = (now: Date, offset = 0) => {
  const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset);
  return localDay(d);
};

export type Action = "Reply" | "Review" | "Task" | "Reference" | "Check" | "Done" | "Waiting";
export function actionFor(m: Pick<MessageSummary, "subject" | "preview" | "fromAddress">): Action {
  if (alertKind(m.subject + " " + m.preview)) return "Task";
  if (/^(no[-_]?reply|notifications?|billing|receipts?|orders?|alerts?)@/i.test(m.fromAddress)
    || /\b(subscription (confirmed|confirmation)|confirm your subscription|unsubscribed|shipping (notice|confirmation|update)|order (confirmed|shipped|delivered)|has shipped|out for delivery|tracking number|your (receipt|monthly receipt|itinerary))\b/i.test(m.subject)) return "Reference";
  const text = m.subject + " " + m.preview;
  if (/\b(please|can you|could you|would you) (review|approve|check|decide)|\b(approval|review) (needed|required|requested)/i.test(text)) return "Review";
  if (/\bplease (sign|submit|upload|complete|pay|register)\b/i.test(text)) return "Task";
  if (/\?|\b(please (reply|respond|confirm|send)|let me know|can you|could you|would you)\b/i.test(text)) return "Reply";
  return "Check";
}

export interface Task {
  project?: string; account?: number; links?: string[]; note?: string;
  blocked?: { reason: string; review: string; since: number; source?: string };
  completed?: string; postponed?: number; event?: string;
  id: string; title: string; day: string; done: boolean; keptOn?: string; source?: string; draft?: number; queued?: number; reviewedReply?: number; prioritized?: boolean; minutes?: number; reply?: string; checks?: { label: string; done: boolean }[] }
interface Review { at: number; events: Record<number, number>; waiting: string[] }
export interface Pack {
  tasks: string[]; mail: string[]; files: { source: string; index: number; name: string }[];
  project?: string; reviewed?: boolean;
}
export interface Plan {
  hours?: Hours;
  ignored?: Record<string, boolean>;
  packs?: Record<string, Pack>;
  repeat?: Repeat;
  scope?: string;
  projects?: string[];
  reminders?: Record<string, string>;

  tasks: Task[];
  actions: Record<string, Action>;
  review?: Review;
  hidden?: Record<number, number>;
  personalize?: boolean;
  session?: { queue: string[]; until: number; minutes?: number; day?: string };
  reading?: number;
  references?: Record<string, string>;
  preparation?: Record<string, string[]>;
  notes?: Record<string, string>;
  block?: number;
}
export function readPlan(raw?: string): Plan {
  if (raw) {
    try {
      const plan = JSON.parse(raw);
      if (Array.isArray(plan?.tasks) && plan.actions) return plan;
    } catch { /* An unreadable preference should not prevent opening mail. */ }
  }
  return { tasks: [], actions: {} };
}
export function changes<M extends { date: number }, E extends { id: number; at: number }>(prior: Review, messages: M[], events: E[]) {
  return {
    mail: messages.filter(m => m.date > prior.at),
    moved: events.filter(e => prior.events[e.id] !== undefined && prior.events[e.id] !== e.at),
  };
}
