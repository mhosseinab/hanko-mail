// Writing and sending in the sample backend: drafts, the outbox, signatures, contacts.
import type { Backend } from "../index";
import type { LocalDraft, SavedSignature, SavedTemplate, SignatureDefaults } from "../../types";
import { PERSONAL, WORK, accounts, folderId, make, messages, outbox } from "./data";
import { remindAbout } from "./followUps";
import { changed, desktopOnly, outboxChanged, sendFailedListeners } from "./state";

type ComposeApi = Pick<
  Backend,
  | "sendMessage" | "cancelSend" | "listOutbox" | "sendNow" | "saveDraft" | "listDrafts" | "deleteDraft" | "suggestContacts" | "pickFiles" | "openPickedFile"
  | "saveAttachment" | "openAttachment" | "saveMessage" | "listSignatures" | "saveSignature" | "deleteSignature" | "signatureDefaults" | "setSignatureDefaults" | "listTemplates" | "saveTemplate" | "deleteTemplate"
>;

/** Four templates, with fill-ins (<mark>) to Tab between. */
let templates: SavedTemplate[] = [
  { id: 51, name: "Weekly status", subject: "Weekly status", html: "<p>Hi <mark>name</mark>,</p><p>Here is where <mark>project</mark> stands this week:</p><ul><li><p>Done: <mark>what shipped</mark></p></li><li><p>Next: <mark>what comes next</mark></p></li><li><p>Blocked on: nothing</p></li></ul><p>Best,<br>Alex</p>" },
  { id: 53, name: "Meeting follow-up", subject: "Follow-up: our meeting", html: "<p>Thanks for your time on <mark>day</mark>. As agreed, I will send <mark>what</mark> by Friday.</p><p>Best,<br>Alex</p>" },
  { id: 54, name: "Invoice reminder", subject: "Invoice reminder", html: "<p>Hi <mark>name</mark>,</p><p>A reminder that invoice <mark>number</mark> for <mark>amount</mark> was due on <mark>date</mark>.</p><p>Best,<br>Alex</p>" },
  { id: 52, name: "Out of office", subject: "", html: "<p>Thanks for your message. I am away until <mark>date</mark> and will reply when I am back.</p>" },
];
const timers = new Map<number, ReturnType<typeof setTimeout>>();
const delivery = new Map<number, () => void>();
let nextLocal = 100;
const draft = (to: string, subject: string, html: string) => JSON.stringify({ to, cc: "", bcc: "", subject, html, quote: "", inReplyTo: null, references: null, attachments: [], isReply: false });
/** The three drafts the navigation counts. */
let drafts: LocalDraft[] = [
  { id: 1, accountId: WORK, content: draft("Theo Grant <theo.grant@northstar.example>", "Release timing", "<p>Hi Theo,</p>"), updatedAt: 0 },
  { id: 2, accountId: WORK, content: draft("", "Notes for the design review", "<p>Points to raise:</p>"), updatedAt: 0 },
  { id: 3, accountId: PERSONAL, content: draft("Marcus Lee <marcus.lee@gmail.example>", "Re: Coffee next week?", "<p>Tuesday works.</p>"), updatedAt: 0 },
];
let signatures: SavedSignature[] = [
  { id: 1, name: "Work", html: "<p>Best,<br><strong>Alex Morgan</strong><br>Product lead · Northstar</p>", layout: "text", image: "", rawHtml: false },
  { id: 2, name: "Personal", html: "<p>Cheers,<br>Alex</p>", layout: "text", image: "", rawHtml: false },
];
let defaults: SignatureDefaults[] = [
  { accountId: PERSONAL, newId: 2, replyId: 2 },
  { accountId: WORK, newId: 1, replyId: 1 },
];

export const compose: ComposeApi = {
  sendMessage: async (out, followUpAt) => {
    nextLocal += 1;
    const id = nextLocal;
    const account = accounts.find((a) => a.id === out.accountId)!;
    outbox.push({ id, accountId: account.id, to: out.to, subject: out.subject, sendAt: out.sendAt, attempts: 0, lastError: null });
    const deliver = () => {
      timers.delete(id);
      outbox.splice(outbox.findIndex((o) => o.id === id), 1);
      const text = out.html.replace(/<br\s*\/?>|<\/p>/gi, "\n").replace(/<[^>]+>/g, "").trim();
      const sent = make({ from: "Alex Morgan", address: account.address, subject: out.subject, preview: text.slice(0, 80), body: [text], date: Math.floor(Date.now() / 1000), account: account.id, role: "sent", html: out.html, to: out.to });
      messages.push({ ...sent, folderId: folderId(account.id, "sent") });
      if (followUpAt) remindAbout(sent.id, followUpAt);
      changed(account.id);
      outboxChanged(id);
    };
    delivery.set(id, deliver);
    timers.set(id, setTimeout(deliver, Math.max(0, out.sendAt * 1000 - Date.now())));
    return id;
  },
  // An item with a timer leaves now; one without (the sample's failed message) fails again, as its
  // account still needs signing in.
  sendNow: async (id, filing) => {
    if (filing) return false;
    const item = outbox.find((o) => o.id === id);
    if (!item) return false;
    const deliver = delivery.get(id);
    if (deliver && timers.has(id)) {
      clearTimeout(timers.get(id));
      item.sendAt = Math.floor(Date.now() / 1000);
      timers.set(id, setTimeout(deliver, 0));
      outboxChanged(id);
      return true;
    }
    item.attempts += 1;
    item.lastError = item.lastError ?? "Could not reach the mail server.";
    outboxChanged(id);
    sendFailedListeners.forEach((l) => l({ id, subject: item.subject, error: item.lastError! }));
    return true;
  },
  cancelSend: async (id) => {
    const i = outbox.findIndex((o) => o.id === id);
    if (i < 0) return false;
    clearTimeout(timers.get(id));
    timers.delete(id);
    outbox.splice(i, 1);
    return true;
  },
  listOutbox: async () => outbox.map((o) => ({ ...o })),
  saveDraft: async (id, accountId, content) => {
    const saved = { id: id ?? nextLocal++, accountId, content, updatedAt: Math.floor(Date.now() / 1000) };
    drafts = [saved, ...drafts.filter((d) => d.id !== saved.id)];
    return saved.id;
  },
  listDrafts: async () => drafts,
  deleteDraft: async (id, mode) => {
    if (mode === "expire") return; // sample mail has no stored attachment bytes
    drafts = drafts.filter((d) => d.id !== id);
  },
  suggestContacts: async (typed) => {
    const t = typed.trim().toLowerCase();
    const seen = new Map<string, string>();
    for (const m of messages) if (m.focused && m.fromName !== "Alex Morgan") seen.set(m.fromAddress, m.fromName);
    return [...seen].filter(([address, name]) => address.includes(t) || name.toLowerCase().includes(t)).slice(0, 8).map(([address, name]) => ({ address, name }));
  },
  pickFiles: async () => {
    throw desktopOnly("Attaching files");
  },
  openPickedFile: async () => {},
  openAttachment: async () => {
    throw desktopOnly("Opening attachments");
  },
  saveAttachment: async () => {
    throw desktopOnly("Saving attachments");
  },
  saveMessage: async () => {
    throw desktopOnly("Saving messages");
  },
  listSignatures: async () => signatures,
  saveSignature: async (signature) => {
    if (signature.id === 0) {
      nextLocal += 1;
      signatures = [...signatures, { ...signature, id: nextLocal }];
      return nextLocal;
    }
    signatures = signatures.map((s) => (s.id === signature.id ? signature : s));
    return signature.id;
  },
  deleteSignature: async (id) => {
    signatures = signatures.filter((s) => s.id !== id);
  },
  signatureDefaults: async () => defaults,
  setSignatureDefaults: async (d) => {
    defaults = [...defaults.filter((x) => x.accountId !== d.accountId), d];
  },
  listTemplates: async () => [...templates].sort((a, b) => a.name.localeCompare(b.name)),
  saveTemplate: async (t) => {
    if (!t.name.trim()) throw new Error("Give the template a name.");
    if (t.id === 0) {
      nextLocal += 1;
      templates = [...templates, { ...t, id: nextLocal }];
      return nextLocal;
    }
    templates = templates.map((x) => (x.id === t.id ? t : x));
    return t.id;
  },
  deleteTemplate: async (id) => {
    templates = templates.filter((t) => t.id !== id);
  },
};
