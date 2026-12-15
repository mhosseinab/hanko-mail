// What an answer rests on, in words and rows.
import { longTime } from "../../lib/dates";
import type { SourceItem } from "../../ui/SourceList";
import type { AiAnswer, MessageSummary } from "../../types";
import { cited } from "./answer";

/** "1 message", "1,204 messages" */
export const messages = (n: number) => `${n.toLocaleString("en-US")} ${n === 1 ? "message" : "messages"}`;

/** The numbers an answer cites that stand for a message. */
export const sourcesOf = (r: AiAnswer) => cited(r.text).filter((k) => r.sources[k - 1]);
/** Something was asked of the model, and nothing came of it. */
export const isEmpty = (r: AiAnswer) => !r.text.trim();
/** What the model said without saying where it is from. */
export const isUncited = (r: AiAnswer) => !!r.text.trim() && sourcesOf(r).length === 0;

/** A message as a row of a list. */
export function messageRow(m: MessageSummary, onOpen: (id: number) => void): SourceItem {
  return { id: m.id, title: m.subject || "(no subject)", metadata: `${m.fromName || m.fromAddress} · ${longTime(new Date(m.date * 1000), new Date())}`, onOpen: () => onOpen(m.id) };
}

/** How much of the mail looked through was kept from the model by the user's own rules. */
export const leftOutLine = ({ leftOut: n }: AiAnswer) => (n > 0 ? `${messages(n)} on your never-send list ${n === 1 ? "was" : "were"} left out.` : null);

/** The model used up its requests before it was done looking. */
export const cutLine = ({ cut, requests }: AiAnswer) => (cut ? `It stopped after ${requests} requests. More may be found.` : null);
