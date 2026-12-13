// A rewrite of the draft: the instruction runs on the whole draft (the engine's
// rewrite with the whole mail as its text); the suggestion waits beside the original until applied.
import { errorText } from "../backend";
import { carriesWarning } from "../lib/distrust";
import type { AiRequestInput, Draft } from "../types";
import { load } from "./cache";
import { newRun, stopRun, type Run } from "./question";
import type { AppState, Slice } from "./types";

type Rewrite =
  | { state: "none" }
  | { state: "running"; instruction: string; preset: string; /** It looks facts up in the mail. */ looking?: boolean }
  | { state: "suggested"; instruction: string; preset: string; text: string }
  | { state: "failed"; instruction: string; preset: string; reason: string; /** The message a warning is on, when only that held it back. */ warned?: number };

export interface RewriteSlice {
  rewrite: Rewrite;
  /** What the open reply, still empty, should say: filled in from an answer, and the AI prompt's text until it is run. */
  aiNote: string;
  /** Run `instruction` on the draft's text; an empty reply opened with a note is written from it. `preset` names it on the card ("Shorter"). */
  startRewrite: (instruction: string, preset: string) => Promise<void>;
  stopRewrite: () => void;
  discardRewrite: () => void;
}

/** The draft as plain paragraphs, which is what a rewrite works on. */
function draftText(html: string): string {
  const doc = new DOMParser().parseFromString(html.replace(/<br\s*\/?>/gi, "\n"), "text/html");
  const blocks = [...doc.body.querySelectorAll("p, li, blockquote")].map((p) => (p.textContent ?? "").trim());
  return (blocks.length ? blocks : [doc.body.textContent ?? ""]).filter(Boolean).join("\n\n");
}

/** A reply written from the user's note. A message with a warning is held back by the engine, as it is while reading. */
async function replyFrom(s: AppState, d: Draft, to: number, note: string): Promise<AiRequestInput> {
  const { detail } = await load(to);
  const authServer = s.accounts.find((a) => a.id === detail.accountId)?.authServer;
  const signature = d.signatureId !== undefined ? d.signatureId : s.signatureDefaults.find((x) => x.accountId === d.accountId)?.replyId;
  return { kind: "reply", messageId: to, note, warned: s.settings.phishing_warnings !== "off" && carriesWarning(detail, authServer), allowed: s.aiAllowed.includes(to), signed: signature != null };
}

export const createRewrite: Slice<RewriteSlice> = (set, get) => {
  /** The rewrite on its way. */
  let writing: Run | null = null;
  /** Ends it in the engine too: a reply may be waiting there for the user's review. */
  const end = () => {
    if (writing) stopRun(get, writing);
    writing = null;
    set({ rewrite: { state: "none" } });
  };
  return {
  rewrite: { state: "none" },
  aiNote: "",

  startRewrite: async (instruction, preset) => {
    const d = get().draft;
    if (!d) return;
    const text = draftText(d.html);
    const note = text ? "" : get().aiNote;
    const replyTo = d.replyTo?.id;
    if (!text && (!note || replyTo === undefined)) {
      get().showToast("Write something first: a rewrite works on your text.");
      return;
    }
    end();
    const run = (writing = newRun());
    set({ rewrite: { state: "running", instruction, preset } });
    try {
      // "Polish" on the note as it is means: write from it.
      const request: AiRequestInput = note && replyTo !== undefined ? await replyFrom(get(), d, replyTo, instruction === preset ? note : instruction) : { kind: "rewrite", text, instruction, context: text, messageId: replyTo };
      if (writing !== run) return;
      const result = await get().runAi(request, run, () => writing === run && set({ rewrite: { state: "running", instruction, preset, looking: true } }));
      if (writing !== run) return;
      writing = null;
      if (!result) return set({ rewrite: { state: "none" } });
      if (result.held) return set({ rewrite: { state: "failed", instruction, preset, reason: result.held, warned: result.canAllow ? replyTo : undefined } });
      set({ rewrite: { state: "suggested", instruction, preset, text: result.text } });
    } catch (e) {
      if (writing !== run) return;
      writing = null;
      set({ rewrite: { state: "failed", instruction, preset, reason: errorText(e) } });
    }
  },

  stopRewrite: end,
  discardRewrite: end,
};
};
