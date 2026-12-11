// A rule as the page shows it: one sentence, and the form's fields, from exactly what rules.rs
// supports — "contains" on the sender and/or the subject, then one action.
import type { Rule } from "../../types";

export type When = "from" | "subject" | "both";
export const ACTIONS: { value: Rule["action"]; label: string }[] = [
  { value: "move", label: "Move to folder" },
  { value: "category", label: "Add label" },
  { value: "flag", label: "Flag" },
  { value: "read", label: "Mark as read" },
  { value: "delete", label: "Delete" },
];

export const whenOf = (r: Rule): When => (r.fromContains.trim() && r.subjectContains.trim() ? "both" : r.subjectContains.trim() ? "subject" : "from");

export function sentence(r: Rule): string {
  const parts = [r.fromContains.trim() && `From contains “${r.fromContains.trim()}”`, r.subjectContains.trim() && `Subject contains “${r.subjectContains.trim()}”`].filter(Boolean);
  const then = r.action === "move" ? `Move to ${r.target}` : r.action === "category" ? `Add label ${r.target}` : ACTIONS.find((a) => a.value === r.action)?.label ?? r.action;
  return `${parts.join(" and ")}  →  ${then}`;
}

export const blankRule: Rule = { id: 0, name: "", enabled: true, fromContains: "", subjectContains: "", action: "move", target: "" };
