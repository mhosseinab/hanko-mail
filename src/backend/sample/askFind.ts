// The search a plan asks for, over the sample mail, by the rules of the engine (src-tauri/src/ai).
import { neverSendList } from "../../lib/ai";
import { EMPTY_PLAN, parseQuery, planQuery } from "../../lib/query";
import type { AiFound, MessageDetail, SearchPlan } from "../../types";
import { holds, keywords, planOf } from "./askPlan";
import { folders, messages } from "./data";
import { fileText, hasUnreadFile, matchedFile, readable, type Readable } from "./files";
import { near } from "./meaning";
import { find, named, settings } from "./state";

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

function inside(plan: SearchPlan): MessageDetail[] {
  const { after, before } = parseQuery(planQuery({ ...plan, words: [], from: "", to: "" })); // the plan's days, as times
  return (plan.messageId === null ? messages : threadOf(plan.messageId)).filter(
    (m) =>
      searched(m) &&
      (!plan.from || holds(`${m.fromName}\n${m.fromAddress}`, [plan.from]) > 0) &&
      (!plan.to || holds(`${m.toAddresses}\n${m.ccAddresses}`, [plan.to]) > 0) &&
      (after === null || m.date >= after) && (before === null || m.date < before) &&
      (!plan.unread || m.unread) && (!plan.flagged || m.flagged) && (!plan.hasAttachment || m.hasAttachment),
  );
}

/** One message of each conversation first, then the others. */
function spread(list: MessageDetail[]): MessageDetail[] {
  const seen = new Set<string>();
  const first = list.filter((m) => {
    const key = conversation(m);
    return !seen.has(key) && seen.add(key);
  });
  return [...first, ...list.filter((m) => !first.includes(m))];
}

interface Search {
  found: AiFound;
  /** Of the messages found, those a model may be shown: in the order they are numbered, with what may be sent of their files. */
  allowed: Readable[];
}

const LISTED = 50;
/** How many messages at most are added because they are near in meaning. */
const NEAREST = 20;
const LOOSENED = [["from", { from: "" }], ["to", { to: "" }], ["dates", { after: "", before: "" }]] as const;

/** `asked` may lack fields, or be missing: the plan is then made from the question. */
export function search(question: string, asked?: Partial<SearchPlan>): Search {
  let plan: SearchPlan = { ...(asked ? EMPTY_PLAN : planOf(question)), ...asked };
  const local = plan.operation === "list" || plan.operation === "count" || plan.operation === "latest";
  const filtered = (p: SearchPlan) => !!(p.from || p.to || p.after || p.before || p.unread || p.flagged || p.hasAttachment || p.messageId !== null);
  // The question's own words count for an answer, unless the filters alone say what is meant.
  const words = local || (filtered(plan) && !plan.words.length) ? plan.words : [...new Set([...keywords(question), ...plan.words])];
  // Only where a few more messages do no harm: a count or a sum must be exact.
  const meaning = plan.operation === "answer" || plan.operation === "list" ? near(question) : { is: () => false, failed: null };
  const matching = (p: SearchPlan) => {
    const all = words.length || filtered(p) ? inside(p) : [];
    const worded = words.length ? all.filter((m) => holds(`${m.fromName}\n${m.subject}\n${m.plain}\n${fileText(m)}`, words) > 0) : all;
    const added = all.filter((m) => !worded.includes(m) && meaning.is(m)).slice(0, NEAREST);
    return { all, hits: [...worded, ...added], byMeaning: added.length };
  };
  let { all, hits, byMeaning } = matching(plan);
  const loosened: AiFound["loosened"] = [];
  let looser = plan;
  const exact = plan.operation === "count" || plan.operation === "latest"; // none is a right answer there
  for (const [name, without] of LOOSENED) {
    if (exact || hits.length) break;
    const next = { ...looser, ...without };
    if (Object.keys(without).every((k) => looser[k as keyof SearchPlan] === "")) continue;
    looser = next;
    loosened.push(name);
    ({ all, hits, byMeaning } = matching(looser));
  }
  if (hits.length) plan = looser;
  else {
    loosened.length = 0;
    all = inside(plan);
  }
  const score = (m: MessageDetail) => 2 * holds(`${m.fromName}\n${m.subject}`, words) + holds(`${m.plain}\n${fileText(m)}`, words);
  const newest = [...hits].sort((a, b) => b.date - a.date);
  const ranked = local ? newest : plan.messageId === null ? spread(newest.sort((a, b) => score(b) - score(a))) : [...newest].reverse();
  const held = local ? [] : ranked.filter(neverSent);
  return {
    found: {
      plan, total: hits.length, messages: ranked.slice(0, LISTED).map((m) => ({ ...named(m), matchedFile: matchedFile(m, words) })), heldBack: held.length,
      withoutText: all.filter((m) => !m.plain).length, loosened, filesUnread: all.filter(hasUnreadFile).length, byMeaning, meaningFailed: meaning.failed,
    },
    allowed: ranked.filter((m) => !neverSent(m)).map((m) => readable(m, words)).filter((m) => m.plain),
  };
}
