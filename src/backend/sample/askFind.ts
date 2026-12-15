// What the sample "model" finds for a question: by its words, without the mail the user keeps back.
import { neverSendList } from "../../lib/ai";
import type { MessageDetail } from "../../types";
import { holds, keywords, synonyms } from "./askWords";
import { folders, messages } from "./data";
import { fileText, readable, type Readable } from "./files";
import { find, settings } from "./state";

/** Why a message may not be sent to a model: it is on the never-send list. */
export function neverSent(m: MessageDetail): string | null {
  const domain = m.fromAddress.split("@")[1] ?? "";
  const listed = neverSendList(settings.get("ai_never_send")).find(
    (n) => (n.kind === "sender" && n.value === m.fromAddress.toLowerCase()) || (n.kind === "domain" && (domain === n.value || domain.endsWith(`.${n.value}`))) || (n.kind === "folder" && n.value === m.folderId) || (n.kind === "account" && n.value === m.accountId),
  );
  return listed ? `${listed.kind === "sender" || listed.kind === "domain" ? listed.value : listed.kind === "folder" ? "This folder" : "This account"} is on your never-send list, so AI features are disabled.` : null;
}

/** The same for every message of a conversation: its first message's id. */
const conversation = (m: MessageDetail) => m.references?.split(" ")[0] ?? m.messageIdHeader ?? String(m.id);

/** A conversation, oldest first. */
export function threadOf(id: number): MessageDetail[] {
  const m = find(id);
  return m ? messages.filter((x) => x.accountId === m.accountId && conversation(x) === conversation(m)).sort((a, b) => a.date - b.date) : [];
}

const searched = (m: MessageDetail) => !["trash", "junk", "drafts"].includes(folders.find((f) => f.id === m.folderId)?.role ?? "");

/** How many messages are opened for one question. */
const OPENED = 6;

interface Search {
  words: string[];
  /** What the model may read, the best match first, or a conversation in its own order. */
  allowed: Readable[];
  /** How many more match, but are kept back. */
  leftOut: number;
}

export function search(question: string, messageId: number | null): Search {
  const words = [...new Set([...keywords(question), ...synonyms(question)])];
  const score = (m: MessageDetail) => 2 * holds(`${m.fromName}\n${m.subject}`, words) + holds(`${m.plain}\n${fileText(m)}`, words);
  const newest = messages.filter(searched).sort((a, b) => b.date - a.date);
  const matching = messageId !== null ? threadOf(messageId) : words.length ? newest.filter((m) => score(m) > 0).sort((a, b) => score(b) - score(a)) : newest;
  const allowed = matching.filter((m) => !neverSent(m)).map((m) => readable(m, words)).filter((m) => m.plain);
  return { words, allowed: allowed.slice(0, OPENED), leftOut: matching.filter(neverSent).length };
}
