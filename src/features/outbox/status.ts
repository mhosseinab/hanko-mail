// What the Outbox says about a message that has not left.
import { chipLabel, splitRecipients } from "../../lib/recipients";
import type { OutboxItem } from "../../types";

type OutboxState = "failed" | "waiting" | "queued";

/** A failure that is only the network being away: the message waits rather than needing attention. */
const NETWORK = /network|offline|could not connect|timed out|unreachable|resolve/i;

export function stateOf(o: OutboxItem, now: number): OutboxState {
  if (o.filing) return "waiting";
  if (o.lastError && !NETWORK.test(o.lastError)) return "failed";
  if (o.lastError) return "queued";
  return o.sendAt > now ? "waiting" : "queued";
}

const two = (n: number) => String(n).padStart(2, "0");

/** The time column: "Failed", a countdown ("0:08"), the time of a later send, or "Queued". */
export function timeColumn(o: OutboxItem, now: number): string {
  if (o.filing) return "Sent";
  const st = stateOf(o, now);
  if (st === "failed") return "Failed";
  if (st === "queued") return "Queued";
  const left = o.sendAt - now;
  if (left < 3600) return `${Math.floor(left / 60)}:${two(left % 60)}`;
  const at = new Date(o.sendAt * 1000);
  return `${two(at.getHours())}:${two(at.getMinutes())}`;
}

/** The snippet: why it has not left, or when it will. */
export function statusLine(o: OutboxItem, now: number, online: boolean): string {
  if (o.filing) return "Sent. Waiting to save a copy in Sent.";
  const st = stateOf(o, now);
  if (st === "failed") return `Couldn’t send. ${o.lastError}`;
  if (st === "queued") return o.lastError || !online ? "Waits until you’re back online." : "Leaving now.";
  const left = o.sendAt - now;
  if (left < 60) return `Sending in ${left} ${left === 1 ? "second" : "seconds"}. You can still undo.`;
  return `Waits until ${timeColumn(o, now)} to be sent.`;
}

/** "Lena Meyer" from "Lena Meyer <lena@…>, theo@…". */
export function firstRecipient(to: string): string {
  const first = splitRecipients(to)[0];
  return first ? chipLabel(first) : "";
}
