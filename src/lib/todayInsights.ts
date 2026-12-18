import type { MessageSummary } from "../types";

export function localDay(d: Date) {
  return [d.getFullYear(), d.getMonth() + 1, d.getDate()].map(n => String(n).padStart(2, "0")).join("-");
}

export function businessDate(now: Date, count: number) {
  const d = new Date(now);
  while (count > 0) {
    d.setDate(d.getDate() + 1);
    if (d.getDay() % 6) count--;
  }
  return localDay(d);
}

const days = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
// A proposal only. Date-only phrases use 17:00 local and always require confirmation.
export function proposedDate(text: string, sent: Date) {
  const match = /\b(today|tomorrow|monday|tuesday|wednesday|thursday|friday|saturday|sunday|\d{4}-\d\d-\d\d)\b(?:\s+(?:at\s+)?(\d{1,2})(?::(\d\d))?\s*(am|pm)?\b)?/i.exec(text);
  if (!match) return;
  const when = match[1].toLowerCase();
  const d = new Date(sent);
  if (when.includes("-")) {
    const [y, m, n] = when.split("-").map(Number);
    d.setFullYear(y, m - 1, n);
    if (localDay(d) !== when) return;
  } else {
    const delta = when === "today" ? 0 : when === "tomorrow" ? 1 : (days.indexOf(when) - d.getDay() + 7) % 7;
    d.setDate(d.getDate() + delta);
  }
  let h = Number(match[2] ?? 17);
  const min = Number(match[3] ?? 0);
  if (h > 23 || min > 59 || (match[4] && (h < 1 || h > 12))) return;
  if (match[4]) h = h % 12 + (match[4].toLowerCase() === "pm" ? 12 : 0);
  return localDay(d) + "T" + [h, min].map(n => String(n).padStart(2, "0")).join(":");
}

const alerts: [RegExp, string][] = [
  [/\b(payment (failed|declined|overdue)|failed payment|card (?:was )?declined|update (?:your )?payment|please pay)\b/i, "Payment"],
  [/\b(application|submission|request|app) (?:was |has been )?(rejected|denied)\b/i, "Decision"],
  [/\b(security alert|unusual activity|suspicious (sign-in|login)|unauthorized access)\b/i, "Security"],
  [/\b(renewal notice|subscription renews|trial ends|subscription expiring|subscription expires)\b/i, "Renewal"],
  [/\b(flight|train|departure)\b.{0,45}\b(changed|delayed|cancelled|canceled|rescheduled)\b/i, "Travel change"],
];
export const alertKind = (text: string) => alerts.find(([pattern]) => pattern.test(text))?.[1];

type Input = Pick<MessageSummary, "subject" | "preview" | "date">;
export function inspectMail(m: Input, sent: boolean) {
  const text = m.preview.split(/(?:^|\n)\s*>|\bOn .{1,120} wrote:|-----Original Message-----/i)[0];
  const parts = [...(sent ? [] : [m.subject]), ...text.split(/\n|(?<=[.!?])\s+/)].map(s => s.trim());
  const promise = /\b(?:I|we)(?:['’]ll| will| promise to) (?:send|share|deliver|review|finish|submit|call|follow up|check|confirm|prepare|pay|update|provide|reply|get back)\b/i;
  const due = /\b(?:due|deadline|by|before|no later than|expires|renews|return until)\b/i;
  const dateOf = (s: string) => {
    const marker = due.exec(s);
    return proposedDate(marker ? s.slice(marker.index) : s, new Date(m.date * 1000));
  };
  const deadline = parts.find(s => due.test(s) && dateOf(s) && !/\b(?:sent|written|created|issued) by\b/i.test(s));
  const evidence = sent ? parts.find(s => promise.test(s)) : parts.find(s => alertKind(s)) ?? deadline;
  const kind = sent ? "Promise" : alertKind(evidence ?? "") ?? "Possible deadline";
  const sample = parts.join(" ");
  const reference = /\b(ticket|boarding pass|reservation|booking|itinerary|hotel confirmation)\b/i.test(sample) ? "Travel"
    : /\b(shipped|delivery|tracking number|order confirmed|purchase|receipt|on its way)\b/i.test(sample) ? "Purchase" : "";
  const codes = sample.matchAll(/\b(?:booking|order|tracking|reference|confirmation)(?: (?:number|reference|code|id))?\s*[:#-]?\s*([a-z0-9-]{4,30})\b/gi);
  const code = [...codes].map(x => x[1]).find(c => /\d/.test(c) || (reference === "Travel" && /^[A-Z]{6}$/.test(c)));
  if (evidence) return { kind, evidence, when: dateOf(evidence) ?? (deadline && !sent ? dateOf(deadline) : undefined),
    context: !sent && deadline !== evidence ? deadline : undefined, reference: false, code };
  if (!sent && reference) return { kind: reference, evidence: text || m.subject, reference: true, when: dateOf(sample), code };
}
