// The filters of a question's search as chips, and what changing or removing one does to the plan.
import type { SearchPlan } from "../../types";
import { dayText } from "../ai/found";

export interface Filter {
  key: "from" | "to" | "words" | "after" | "before" | "unread" | "flagged" | "hasAttachment";
  label: string;
  /** How it is edited: the field's name and value. None for one that is only on or off. */
  field?: { label: string; value: string; date: boolean };
}

export function filtersOf(plan: SearchPlan): Filter[] {
  const text = (key: "from" | "to", label: string): Filter | null => (plan[key] ? { key, label: `${label} ${plan[key]}`, field: { label, value: plan[key], date: false } } : null);
  // Both days count: the plan's last day is searched too.
  const day = (key: "after" | "before", label: string): Filter | null => (plan[key] ? { key, label: `${label} ${dayText(plan[key])}`, field: { label, value: plan[key], date: true } } : null);
  const on = (key: "unread" | "flagged" | "hasAttachment", label: string): Filter | null => (plan[key] ? { key, label } : null);
  const words = plan.words.join(", ");
  const all = [
    text("from", "From"),
    text("to", "To"),
    words ? { key: "words" as const, label: words, field: { label: "Words", value: words, date: false } } : null,
    day("after", "Since"),
    day("before", "Until"),
    on("unread", "Unread"),
    on("flagged", "Flagged"),
    on("hasAttachment", "Has attachment"),
  ];
  return all.filter((f) => f !== null);
}

/** The plan's new value for a filter; an empty one takes it away. */
export function changed(key: Filter["key"], value: string): Partial<SearchPlan> {
  if (key === "words") return { words: value.split(",").map((w) => w.trim()).filter(Boolean) };
  if (key === "unread" || key === "flagged" || key === "hasAttachment") return { [key]: false };
  return { [key]: value.trim() };
}
