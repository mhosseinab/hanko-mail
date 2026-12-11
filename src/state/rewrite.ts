// A rewrite of the draft (plan D04, D04b): the instruction runs on the whole draft (E7: the engine's
// rewrite with the whole mail as its text); the suggestion waits beside the original until applied.
import { errorText } from "../backend";
import type { Slice } from "./types";

type Rewrite =
  | { state: "none" }
  | { state: "running"; instruction: string; preset: string }
  | { state: "suggested"; instruction: string; preset: string; text: string }
  | { state: "failed"; instruction: string; preset: string; reason: string };

export interface RewriteSlice {
  rewrite: Rewrite;
  /** Run `instruction` on the draft's text. `preset` names it on the card ("Shorter"). */
  startRewrite: (instruction: string, preset: string) => Promise<void>;
  stopRewrite: () => void;
  discardRewrite: () => void;
}

let runSeq = 0;

/** The draft as plain paragraphs, which is what a rewrite works on. */
function draftText(html: string): string {
  const doc = new DOMParser().parseFromString(html.replace(/<br\s*\/?>/gi, "\n"), "text/html");
  const blocks = [...doc.body.querySelectorAll("p, li, blockquote")].map((p) => (p.textContent ?? "").trim());
  return (blocks.length ? blocks : [doc.body.textContent ?? ""]).filter(Boolean).join("\n\n");
}

export const createRewrite: Slice<RewriteSlice> = (set, get) => ({
  rewrite: { state: "none" },

  startRewrite: async (instruction, preset) => {
    const d = get().draft;
    if (!d) return;
    const text = draftText(d.html);
    if (!text) {
      get().showToast("Write something first: a rewrite works on your text.");
      return;
    }
    const seq = ++runSeq;
    set({ rewrite: { state: "running", instruction, preset } });
    try {
      const result = await get().runAi({ kind: "rewrite", text, instruction, context: text, messageId: d.replyTo?.id });
      if (seq !== runSeq) return;
      if (!result) return set({ rewrite: { state: "none" } });
      if (result.held) return set({ rewrite: { state: "failed", instruction, preset, reason: result.held } });
      set({ rewrite: { state: "suggested", instruction, preset, text: result.text } });
    } catch (e) {
      if (seq === runSeq) set({ rewrite: { state: "failed", instruction, preset, reason: errorText(e) } });
    }
  },

  stopRewrite: () => {
    runSeq++;
    set({ rewrite: { state: "none" } });
  },

  discardRewrite: () => {
    runSeq++;
    set({ rewrite: { state: "none" } });
  },
});
