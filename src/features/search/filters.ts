// The search filters that the view applies itself: sender and order. Account, time and attachment
// go to the engine with the query (search_messages); it has no sender filter.
import type { DateFilter, MessageSummary } from "../../types";

export type Order = "newest" | "oldest";

export const DATES: [DateFilter, string][] = [
  ["any", "Any time"],
  ["past-year", "Past year"],
  ["older-1y", "Older than 1 year"],
  ["older-2y", "Older than 2 years"],
];

/** The senders of the results, by name, in the order they first appear. */
export function senders(items: MessageSummary[]): string[] {
  return [...new Set(items.map((m) => m.fromName || m.fromAddress))];
}

export function narrow(items: MessageSummary[], from: string | null, order: Order): MessageSummary[] {
  const kept = from === null ? items : items.filter((m) => (m.fromName || m.fromAddress) === from);
  return [...kept].sort((a, b) => (order === "newest" ? b.date - a.date : a.date - b.date));
}
