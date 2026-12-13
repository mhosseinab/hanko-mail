// AI in the sample backend. There is no model: requests are answered with the
// text the design draws (frames 02, 04, 05 and 09), so every AI screen can be seen.
import type { Backend } from "../index";
import type { AiAnswer, AiRequestInput, AiSource } from "../../types";
import { previewAsk, runAsk, ask } from "./ask";
import { plainAnswer } from "./askAnswer";
import { neverSent } from "./askFind";
import { messages } from "./data";
import { sourceOf } from "./files";
import { host, log, sent, think } from "./history";
import { find, settings } from "./state";

type AiApi = Pick<
  Backend,
  | "aiStatus" | "aiSetKey" | "aiTest" | "aiPlan" | "aiSearch" | "aiStop" | "aiReadAllPreview" | "aiReadAll" | "onAiProgress" | "aiPreview" | "aiRun" | "aiSummary" | "aiRequests" | "aiRequest" | "setContactNotes" | "contactsWithNotes" | "aiPendingNotes" | "aiKeepNote" | "aiDismissNote" | "aiUndoMemory"
>;

const summaries = new Map<number, AiAnswer>();
const notes = new Map<string, string[]>([
  ["you", ["Keep replies concise and friendly. Use British English.", "I prefer to suggest a clear next step."]],
  ["lena.meyer@northstar.example", ["Works on Northstar product launches."]],
  ["marcus.lee@gmail.example", ["Prefers quick, informal replies."]],
]);
// as in ai.rs: proposed notes wait; the last change can be undone once.
let pending: { about: string; note: string }[] = [{ about: "lena.meyer@northstar.example", note: "Prefers to schedule reviews in the morning." }];
let lastChange: [string, string[]] | null = null;
const change = (address: string, list: string[]) => {
  lastChange = [address, notes.get(address) ?? []];
  if (list.length) notes.set(address, list);
  else notes.delete(address);
};

/** The design's answers. "[n]" marks a source. */
const CANNED: Record<Exclude<AiRequestInput["kind"], "ask">, string> = {
  summary: "Your sign-off is due Friday at 15:00. [1]\nTheo approved the release notes. [2]\nYou planned to review on Friday morning. [3]",
  reply: "Hi Lena,\n\nI’ll review the three open items on Friday morning and send my sign-off before 15:00.\n\nThanks,\nAlex",
  draft: "Subject: Launch checklist\n\nHi Lena,\n\nI’ll review the three open items on Friday morning.\n\nThanks,\nAlex",
  rewrite: "Hi Lena,\n\nI’ll review the three open items on Friday morning and send my sign-off before 15:00.\n\nThanks,\nAlex",
};

/** Lena's conversation in the order a summary cites it: her message, Theo's reply, then Alex's. */
const launchThread = (): AiSource[] =>
  (["Lena Meyer", "Theo Grant", "Alex Morgan"] as const).map((who) => sourceOf(messages.find((m) => m.fromName === who && /launch checklist — final review/i.test(m.subject))!));

/** The sample version of the engine's rules: the never-send list and the interface's warning. */
function prepare(request: Exclude<AiRequestInput, { kind: "ask" }>): { subject: string; text: string; held: string | null; sources?: AiSource[] } {
  if (request.kind === "draft") return { subject: request.note, text: `The writer's note: ${request.note}\nTo: ${request.to.replace(/[^\s<>]+@[^\s<>]+/g, "[EMAIL_1]")}`, held: null };
  if (request.kind === "rewrite") return { subject: request.instruction, text: `The instruction: ${request.instruction}\n\nThe text:\n\n${request.text}`, held: null };
  const m = find(request.messageId);
  if (!m) return { subject: "", text: "", held: "This message is no longer here." };
  const held = neverSent(m) ?? (request.warned ? "This message carries a warning, so AI features are disabled." : null);
  // Lena's conversation, as the engine condenses a thread for a summary.
  if (request.kind === "summary" && m.subject === "Launch checklist — final review")
    return { subject: m.subject, text: "[Person 1]: Please review the three open items and send your sign-off by Friday at 15:00.\n\n[Person 2]: Release notes are approved.\n\n[You]: I can review the remaining items on Friday morning.", held, sources: launchThread() };
  const body = m.plain.replace(/[^\s<>]+@[^\s<>]+\.[a-z]+/gi, "[EMAIL_1]").replace(/\bLena\b/g, "[Person 1]");
  const note = request.kind === "reply" ? `The writer's note: ${request.note}\n\n` : "";
  return { subject: m.subject, text: `${note}From: [Person 1]\nSubject: ${m.subject}\n\n${body}`, held };
}

export const ai: AiApi = {
  aiStatus: async () => ({ configured: !!settings.get("ai_server") && !!settings.get("ai_model"), host: host(), hasKey: settings.has("ai_key") }),
  aiSetKey: async (key) => {
    if (key.trim()) settings.set("ai_key", "set");
    else settings.delete("ai_key");
  },
  aiTest: async () => `${host() || "The sample server"} answered with the model ${settings.get("ai_model") ?? ""}.`,
  ...ask,
  aiPreview: async (request) => {
    if (request.kind === "ask") return previewAsk(request.question, request.plan);
    const { text, held } = prepare(request);
    const hidden = [
      ...(text.includes("[Person 1]") ? [{ placeholder: "[Person 1]", value: "Lena Meyer" }] : []),
      ...(text.includes("[Person 2]") ? [{ placeholder: "[Person 2]", value: "Theo Grant" }] : []),
    ];
    return { host: host(), instruction: "Summarise the conversation for the reader.", text: held ? "" : text, hidden, held };
  },
  aiRun: async (request, edited, token) => {
    if (request.kind === "ask") return runAsk(request.question, request.plan, edited, token);
    const { subject, text, held, sources = [] } = prepare(request);
    const requestId = log(request.kind, subject, edited ?? text, held, null);
    if (held) return { ...plainAnswer("", requestId), held, tookMs: null, requests: 0 };
    await think(requestId, token);
    const canned = CANNED[request.kind];
    const [first, ...rest] = canned.split("\n\n");
    const answer: AiAnswer =
      request.kind === "draft" ? { ...plainAnswer(rest.join("\n\n"), requestId), subject: first.replace("Subject: ", "") } : { ...plainAnswer(canned, requestId), sources, read: sources.length, matching: sources.length };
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
