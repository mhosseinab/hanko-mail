// AI in the sample backend. There is no model: requests are answered with the
// text the design draws (frames 02, 04, 05 and 09), so every AI screen can be seen.
import { neverSendList } from "../../lib/ai";
import type { Backend } from "../index";
import type { AiAnswer, AiRequestInput, AiSent, MessageSummary } from "../../types";
import { messages } from "./data";
import { find, named, settings } from "./state";

type AiApi = Pick<
  Backend,
  | "aiStatus" | "aiSetKey" | "aiTest" | "aiPlan" | "aiPreview" | "aiRun" | "aiSummary" | "aiRequests" | "aiRequest" | "setContactNotes" | "contactsWithNotes" | "aiPendingNotes" | "aiKeepNote" | "aiDismissNote" | "aiUndoMemory"
>;

const sent: AiSent[] = [];
const summaries = new Map<number, AiAnswer>();
const notes = new Map<string, string[]>([
  ["you", ["Keep replies concise and friendly. Use British English.", "I prefer to suggest a clear next step."]],
  ["lena.meyer@northstar.example", ["Works on Northstar product launches."]],
  ["marcus.lee@gmail.example", ["Prefers quick, informal replies."]],
]);
// E4 as in ai.rs: proposed notes wait; the last change can be undone once.
let pending: { about: string; note: string }[] = [{ about: "lena.meyer@northstar.example", note: "Prefers to schedule reviews in the morning." }];
let lastChange: [string, string[]] | null = null;
const change = (address: string, list: string[]) => {
  lastChange = [address, notes.get(address) ?? []];
  if (list.length) notes.set(address, list);
  else notes.delete(address);
};

const host = () => {
  try {
    return new URL(settings.get("ai_server") ?? "").hostname;
  } catch {
    return "";
  }
};

/** The design's answers. "[n]" marks a source. */
const CANNED: Record<AiRequestInput["kind"], string> = {
  summary: "Your sign-off is due Friday at 15:00. [1]\nTheo approved the release notes. [2]\nYou planned to review on Friday morning. [3]",
  reply: "Hi Lena,\n\nI’ll review the three open items on Friday morning and send my sign-off before 15:00.\n\nThanks,\nAlex",
  draft: "Subject: Launch checklist\n\nHi Lena,\n\nI’ll review the three open items on Friday morning.\n\nThanks,\nAlex",
  rewrite: "Hi Lena,\n\nI’ll review the three open items on Friday morning and send my sign-off before 15:00.\n\nThanks,\nAlex",
  ask: "Your next steps\n\nReview the three open checklist items, then send Lena your sign-off by Friday at 15:00. [1]\n\nTheo has already approved the release notes. [2]",
};

/** The two messages the design's answer cites: Lena's checklist, then Theo's approval. */
const askSources = (): MessageSummary[] =>
  ["Launch checklist — final review", "Release notes are approved"].map((s) => named(messages.find((m) => m.subject === s)!));

/** How long the sample model "thinks": none on the design screens that draw its answers (Ask Hanko, rewrite). */
const WAIT = typeof location !== "undefined" && ["ask", "rewrite"].includes(new URLSearchParams(location.search).get("screen") ?? "") ? 0 : 600;

/** Lena's conversation in the order a summary cites it: her message, Theo's reply, then Alex's. */
const launchThread = (): MessageSummary[] =>
  (["Lena Meyer", "Theo Grant", "Alex Morgan"] as const).map((who) => named(messages.find((m) => m.fromName === who && /launch checklist — final review/i.test(m.subject))!));

/** The sample version of the engine's rules: the never-send list and the interface's warning. */
function prepare(request: AiRequestInput): { subject: string; text: string; held: string | null; sources?: MessageSummary[] } {
  if (request.kind === "draft") return { subject: request.note, text: `The writer's note: ${request.note}\nTo: ${request.to.replace(/[^\s<>]+@[^\s<>]+/g, "[EMAIL_1]")}`, held: null };
  if (request.kind === "ask") return { subject: request.question, text: `The question: ${request.question}`, held: null, sources: askSources() };
  if (request.kind === "rewrite") return { subject: request.instruction, text: `The instruction: ${request.instruction}\n\nThe text:\n\n${request.text}`, held: null };
  const m = find(request.messageId);
  if (!m) return { subject: "", text: "", held: "This message is no longer here." };
  const domain = m.fromAddress.split("@")[1] ?? "";
  const listed = neverSendList(settings.get("ai_never_send")).find(
    (n) => (n.kind === "sender" && n.value === m.fromAddress.toLowerCase()) || (n.kind === "domain" && (domain === n.value || domain.endsWith(`.${n.value}`))) || (n.kind === "folder" && n.value === m.folderId) || (n.kind === "account" && n.value === m.accountId),
  );
  const held = listed ? `${listed.kind === "sender" || listed.kind === "domain" ? listed.value : listed.kind === "folder" ? "This folder" : "This account"} is on your never-send list, so AI features are disabled.` : request.warned ? "This message carries a warning, so AI features are disabled." : null;
  // Lena's conversation, as the engine condenses a thread for a summary (frame 14:1891).
  if (request.kind === "summary" && m.subject === "Launch checklist — final review")
    return { subject: m.subject, text: "[Person 1]: Please review the three open items and send your sign-off by Friday at 15:00.\n\n[Person 2]: Release notes are approved.\n\n[You]: I can review the remaining items on Friday morning.", held, sources: launchThread() };
  const body = m.plain.replace(/[^\s<>]+@[^\s<>]+\.[a-z]+/gi, "[EMAIL_1]").replace(/\bLena\b/g, "[Person 1]");
  const note = request.kind === "reply" ? `The writer's note: ${request.note}\n\n` : "";
  return { subject: m.subject, text: `${note}From: [Person 1]\nSubject: ${m.subject}\n\n${body}`, held };
}

const log = (kind: AiSent["request"]["kind"], subject: string, text: string, held: string | null) => {
  const id = sent.length + 1;
  sent.push({ request: { id, at: Math.floor(Date.now() / 1000), kind, subject, host: held ? "" : host(), result: held ? "held" : "sent", reason: held ?? "", tookMs: held ? null : 600, model: "" }, text: held ? "" : text });
  return id;
};

export const ai: AiApi = {
  aiStatus: async () => ({ configured: !!settings.get("ai_server") && !!settings.get("ai_model"), host: host(), hasKey: settings.has("ai_key") }),
  aiSetKey: async (key) => {
    if (key.trim()) settings.set("ai_key", "set");
    else settings.delete("ai_key");
  },
  aiTest: async () => `${host() || "The sample server"} answered with the model ${settings.get("ai_model") ?? ""}.`,
  aiPlan: async (question) => {
    log("search", question, `The question: ${question}`, null);
    return { words: question.toLowerCase().split(/\W+/).filter((w) => w.length > 3), from: "", after: "", before: "" };
  },
  aiPreview: async (request) => {
    const { text, held } = prepare(request);
    const hidden = [
      ...(text.includes("[Person 1]") ? [{ placeholder: "[Person 1]", value: "Lena Meyer" }] : []),
      ...(text.includes("[Person 2]") ? [{ placeholder: "[Person 2]", value: "Theo Grant" }] : []),
    ];
    return { host: host(), instruction: "Summarise the conversation for the reader.", text: held ? "" : text, hidden, held };
  },
  aiRun: async (request, edited) => {
    const { subject, text, held, sources = [] } = prepare(request);
    const requestId = log(request.kind, subject, edited ?? text, held);
    if (held) return { text: "", subject: null, requestId, held, sources: [], remembered: [], forgotten: [], tookMs: null };
    await new Promise((done) => setTimeout(done, WAIT)); // long enough to see the waiting state
    const canned = CANNED[request.kind];
    const [first, ...rest] = canned.split("\n\n");
    const answer: AiAnswer =
      request.kind === "draft" ? { text: rest.join("\n\n"), subject: first.replace("Subject: ", ""), requestId, held: null, sources: [], remembered: [], forgotten: [], tookMs: 600 } : { text: canned, subject: null, requestId, held: null, sources, remembered: [], forgotten: [], tookMs: 600 };
    if (request.kind === "summary") summaries.set(request.messageId, answer);
    return answer;
  },
  aiSummary: async (messageId) => summaries.get(messageId) ?? null,
  aiRequests: async (limit) => ({ sent: sent.filter((s) => s.request.result === "sent").length, held: sent.filter((s) => s.request.result === "held").length, list: sent.map((s) => s.request).reverse().slice(0, limit) }),
  aiRequest: async (id) => sent.find((s) => s.request.id === id) ?? null,
  setContactNotes: async (address, list) => {
    change(address.toLowerCase(), list.map((n) => n.trim()).filter(Boolean));
  },
  aiPendingNotes: async () => pending.map((p) => ({ ...p })),
  aiKeepNote: async (about, note) => {
    if (!pending.some((p) => p.about === about && p.note === note)) return;
    pending = pending.filter((p) => !(p.about === about && p.note === note));
    change(about, [...(notes.get(about) ?? []), note]);
  },
  aiDismissNote: async (about, note) => {
    pending = pending.filter((p) => !(p.about === about && p.note === note));
  },
  aiUndoMemory: async () => {
    if (!lastChange) return false;
    const [address, list] = lastChange;
    lastChange = null;
    if (list.length) notes.set(address, list);
    else notes.delete(address);
    return true;
  },
  contactsWithNotes: async () => [...notes].map(([address, list]) => ({ address, name: messages.find((m) => m.fromAddress.toLowerCase() === address)?.fromName ?? "", notes: list })),
};
