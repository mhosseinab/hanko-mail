// The draft being written, saved drafts, signatures, and sending (the Outbox is in outbox.ts).
import { linkPlanDraft } from "./planDraft";
import { backend, errorText } from "../backend";
import { quotedTail } from "../lib/ai";
import { longTime } from "../lib/dates";
import { parseMailto } from "../lib/mailto";
import { inlinePictures } from "../lib/pictures";
import { SIGNATURE_CID, hasPicture, signatureHtml } from "../lib/signature";
import type { Draft, SavedSignature, SignatureDefaults, StoredDraft } from "../types";
import { currentFolder } from "./accounts";
import { composerReply, escapeHtml, forwardedText, prefixed } from "./quote";
import { createDraftSaves, type DraftSaves } from "./draftSaves";
import { nowSeconds, type Slice } from "./types";

export interface ComposeSlice extends DraftSaves {
  /** The open draft, or null when the composer is closed. */
  draft: Draft | null;
  /** Counts drafts put into the composer, so its editor starts afresh for each. */
  composeSeq: number;
  /** Put the cursor in the composer when it opens. Not when a draft is only selected in the list. */
  composeFocus: boolean;
  /** Discards the draft open in the composer, as its bin button does; set while the composer is open. */
  discardOpenDraft: (() => Promise<void>) | null;
  /** Drafts saved on this computer, newest first. */
  drafts: StoredDraft[];
  /** True when the open draft has no changes since it was last saved. */
  draftSaved: boolean;
  /** The latest request to open the reply box above the open message; `n` counts them. */
  replyRequest: { n: number; everyone: boolean };
  signatures: SavedSignature[];
  signatureDefaults: SignatureDefaults[];
  compose: (seed?: Partial<Draft>) => void;
  /** Open a link from mail: `mailto:` in the composer, web addresses in the browser. */
  openLink: (url: string) => void;
  /** Open the full composer to forward the open message. */
  forward: () => void;
  openReply: (everyone?: boolean) => void;
  closeCompose: () => void;
  /** Keep a draft on this computer. Returns its id. */
  saveDraft: (draft: Draft) => Promise<number>;
  deleteDraft: (id: number) => Promise<void>;
  /** Show a draft in the composer, without putting the cursor in it. */
  openDraft: (id: number) => void;
  /** Queue the draft. `sendAt` (Unix seconds) schedules it; otherwise it leaves after the undo delay. `followUpAt` replaces the draft's reminder for this send only. */
  send: (draft: Draft, signature: SavedSignature | undefined, sendAt?: number, followUpAt?: number) => Promise<number>;
  /** Send the open draft with its signature (the chosen one, or the account's default); `followUpAt` as for `send`. */
  sendOpen: (sendAt?: number, followUpAt?: number) => Promise<number | undefined>;
  /** Throw the open draft away. */
  discardOpen: () => Promise<void>;
  /** Continue writing the open message, which is a draft on the server. */
  editDraft: () => void;
  suggestContacts: (typed: string) => Promise<{ name: string; address: string }[]>;
  /** Choose files to attach (the desktop app's file dialog). */
  pickFiles: () => Promise<string[]>;
}

export const selectDraft = (s: ComposeSlice) => s.draft;
export const selectDrafts = (s: ComposeSlice) => s.drafts;

export const createCompose: Slice<ComposeSlice> = (set, get, api) => ({
  ...createDraftSaves(set, get, api),
  draft: null,
  composeSeq: 0,
  composeFocus: true,
  discardOpenDraft: null,
  drafts: [],
  draftSaved: true,
  replyRequest: { n: 0, everyone: false },
  signatures: [],
  signatureDefaults: [],

  compose: (seed) => {
    // "All inboxes" belongs to no account: write from the first one.
    const accountId = seed?.accountId ?? (currentFolder(get())?.accountId || get().accounts[0]?.id);
    if (accountId === undefined) {
      get().setDialog("add-account");
      return;
    }
    get().discardRewrite();
    set((s) => ({ draft: { accountId, to: "", cc: "", bcc: "", subject: "", html: "", quote: "", inReplyTo: null, references: null, attachments: [], isReply: false, ...seed }, composeFocus: true, composeSeq: s.composeSeq + 1, draftSaved: true, aiNote: "", askMax: false }));
  },

  openLink: (url) => {
    const mail = parseMailto(url);
    if (!mail) {
      void backend.openLink(url).catch((e) => get().showToast(errorText(e)));
      return;
    }
    const html = mail.body
      .split(/\n{2,}/)
      .filter((p) => p.trim())
      .map((p) => `<p>${escapeHtml(p).replace(/\n/g, "<br>")}</p>`)
      .join("");
    // Write from the account the link arrived in.
    const accountId = get().detail?.accountId;
    // The link may be one in an attached file: the composer would open behind it.
    get().closeFile();
    get().compose({ to: mail.to, cc: mail.cc, subject: mail.subject, html, ...(accountId === undefined ? {} : { accountId }) });
  },

  // Reply in the composer, with the original quoted under it, read-only until edited.
  openReply: (everyone = false) => {
    const m = get().detail;
    if (!m) return;
    const own = get().accounts.find((a) => a.id === m.accountId)?.address ?? "";
    set((s) => ({ replyRequest: { n: s.replyRequest.n + 1, everyone } }));
    get().compose(composerReply(m, everyone, own));
  },

  forward: () => {
    const m = get().detail;
    if (!m) return;
    // The forwarded text is editable, and the original's attachments go along unless removed.
    const items = m.attachments.map((a, index) => ({ index, name: a.name, size: a.size }));
    get().compose({ accountId: m.accountId, isReply: true, html: `<p></p>${forwardedText(m)}`, subject: prefixed("Fw", m.subject), forwarded: items.length ? { messageId: m.id, items } : undefined });
  },

  closeCompose: () => {
    get().discardRewrite();
    set({ draft: null, aiNote: "" });
  },

  saveDraft: async (draft) => {
    const { id, messageId, ...content } = draft;
    const saved = await backend.saveDraft(id ?? null, draft.accountId, JSON.stringify(content), messageId ?? null);
    set((s) => ({ drafts: [{ ...draft, id: saved, updatedAt: nowSeconds() }, ...s.drafts.filter((d) => d.id !== saved)] }));
    return saved;
  },

  deleteDraft: async (id) => {
    set((s) => ({ drafts: s.drafts.filter((d) => d.id !== id) }));
    await backend.deleteDraft(id);
  },

  openDraft: (id) => {
    const draft = get().drafts.find((d) => d.id === id);
    if (!draft) return;
    get().clearDetail();
    get().discardRewrite();
    set((s) => ({ draft, composeFocus: false, messageId: null, selected: [], composeSeq: s.composeSeq + 1, draftSaved: true, aiNote: "" }));
  },

  editDraft: () => {
    const m = get().detail;
    if (!m) return;
    get().compose({
      accountId: m.accountId,
      to: m.toAddresses,
      cc: m.ccAddresses,
      subject: m.subject,
      html: m.html ?? `<p>${escapeHtml(m.plain).replace(/\n/g, "<br>")}</p>`,
      // Saving replaces the copy on the server. One with attachments is kept as it is.
      messageId: m.attachments.length === 0 ? m.messageIdHeader : null,
    });
  },

  sendOpen: async (sendAt, followUpAt) => {
    const d = get().draft;
    if (!d) return;
    const defaults = get().signatureDefaults.find((x) => x.accountId === d.accountId);
    const id = d.signatureId !== undefined ? d.signatureId : ((d.isReply ? defaults?.replyId : defaults?.newId) ?? null);
    try {
      return await get().send(d, get().signatures.find((x) => x.id === id), sendAt, followUpAt);
    } catch (e) {
      get().showToast(errorText(e));
    }
  },

  discardOpen: async () => {
    const d = get().draft;
    get().forgetPending(get().composeSeq);
    set({ draft: null, draftSaved: true });
    if (!d) return;
    const id = d.id;
    const retained = id !== undefined && d.attachments.some(path => path.startsWith("hankomail-draft://"));
    if (retained) {
      await backend.deleteDraft(id, "discard");
      set(s => ({ drafts: s.drafts.filter(item => item.id !== id) }));
    } else if (id !== undefined) await get().deleteDraft(id);
    let restoring = false;
    const undo = () => {
      restoring = true;
      void get().saveDraft({ ...d, id: undefined }).then(saved => get().openDraft(saved)).catch(e => get().showToast(errorText(e)));
    };
    get().showToast("Draft discarded", { label: "Undo", run: undo });
    if (retained) {
      // Hover pauses the notice. Release bytes only when it actually leaves the stack.
      const stop = api.subscribe(s => {
        if (s.toasts.some(t => t.action?.run === undo)) return;
        stop();
        if (!restoring) void backend.deleteDraft(id, "expire").catch(e => get().showToast(errorText(e)));
      });
    }
  },

  suggestContacts: (typed) => backend.suggestContacts(typed),
  pickFiles: () => backend.pickFiles(),

  send: async (draft, signature, sendAt, followUpAt = draft.followUpAt) => {
    const seq = get().composeSeq;
    const delay = Number(get().settings.undo_seconds ?? "10");
    const at = sendAt ?? nowSeconds() + delay;
    // A signature picture travels inside the message, so it shows without "load images".
    const picture = signature && hasPicture(signature);
    const signed = signature && signatureHtml(signature, picture ? `cid:${SIGNATURE_CID}` : undefined);
    // The signature closes the user's own text: above a quoted or forwarded message, not under it.
    const tail = quotedTail(draft.html);
    const own = draft.html.slice(0, draft.html.length - tail.length);
    const quote = draft.quote && `<br>${draft.quoteFrom ? `<p>${escapeHtml(draft.quoteFrom)}</p>` : ""}${draft.quote}`;
    // Pictures put in the text travel inside the message, each under its own content id.
    const { html: text, images } = inlinePictures(own);
    const html = [text, signed && `<br><div>${signed}</div>`, tail, quote].filter(Boolean).join("");
    const queued = await backend.sendMessage({
      editable: JSON.stringify({ ...draft, id: undefined, messageId: undefined }),
      accountId: draft.accountId,
      to: draft.to,
      cc: draft.cc,
      bcc: draft.bcc,
      subject: draft.subject,
      html,
      inReplyTo: draft.inReplyTo,
      references: draft.references,
      attachments: draft.attachments,
      forwarded: draft.forwarded?.items.length ? { messageId: draft.forwarded.messageId, indexes: draft.forwarded.items.map((i) => i.index) } : null,
      inlineImages: [...images, ...(picture ? [{ cid: SIGNATURE_CID, dataUrl: signature.image }] : [])],
      sendAt: at,
    }, followUpAt);
    const [id, saved] = typeof queued === "number" ? [queued] : queued;
    get().forgetPending(seq);
    if (get().composeSeq === seq) set({ draft: null });
    linkPlanDraft(get(), id, draft.id);
    if (draft.id !== undefined) await get().deleteDraft(draft.id);
    // Keep the text until the message has left, so Edit in the Outbox can bring it back unchanged.
    const copy: Draft = { ...draft, id: undefined, outboxId: id };
    const copyId = saved ?? await get().saveDraft(copy);
    set(s => ({ drafts: s.drafts.filter(d => d.id !== copyId),
      sending: [...s.sending.filter(d => d.outboxId !== id), { ...copy, id: copyId, updatedAt: nowSeconds() }] }));
    void get().loadOutbox();
    const undo = {
      label: sendAt ? "Cancel" : "Undo",
      run: () => void get().undoSend(id, draft, copyId),
    };
    get().showToast(sendAt ? `Scheduled for ${longTime(new Date(sendAt * 1000), new Date())}. HankoMail must be running then.` : delay > 0 ? `Sending in ${delay} seconds` : "Sending…", undo, sendAt || delay <= 0 ? undefined : at * 1000);
    return id;
  },
});
