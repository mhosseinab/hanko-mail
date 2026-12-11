// The store state each design screen shows, applied before it is drawn (sample mode only).
import { backend } from "../backend";
import { folders, messages, outbox, OUTBOX_FRAME } from "../backend/sample/data";
import { named } from "../backend/sample/state";
import { useApp } from "../state";

/** Frame 01: All inboxes, the Personal account opened. */
export function inboxState() {
  useApp.setState({ folderId: -1 });
  void useApp.getState().selectMessage(1);
}

/** Nodes of a screen that a later task draws: node id → task. */
export const INBOX_PENDING: Record<string, string> = {};

/** Frame 22: Lena's message as a suspicious one with remote images from a mailing list; Focused on; Papertrail pinned. */
export function warningsState() {
  const lena = messages.find((m) => m.id === 1)!;
  // A forged copy is not part of Lena's conversation and carries no attachment, which is why the
  // frame draws no "earlier messages" and no file. Its tracking pixel is left in (trackers off here).
  Object.assign(lena, {
    references: null,
    attachments: [],
    hasAttachment: false,
    auth: "id=outlook.office365.com;spf=fail;dkim=fail;dmarc=fail",
    unsubscribe: "one-click",
    unsubscribeTo: "northstar.example",
    html: `${lena.plain.split(/\n{2,}/).map((p) => `<p>${p.replace(/\n/g, "<br>")}</p>`).join("")}<img src="https://track.example/l.png" width="1" height="1" alt="">`,
  });
  messages.find((m) => m.subject === "Your monthly receipt")!.pinned = true;
  void backend.setSetting("focused_inbox", "on");
  void backend.setSetting("block_trackers", "off");
  useApp.setState({ folderId: -1 });
  void useApp.getState().selectMessage(1);
}

/** Frame 27: the Northstar newsletter open. */
export function newsletterState() {
  useApp.setState({ folderId: -1 });
  void useApp.getState().selectMessage(7);
}

/** Frame 11:935: a question searched, its answer still to come (R4-1), the three messages it found. */
const SEARCH_QUESTION = "When does Lena need my sign-off?";
export function searchState() {
  const pick = (subject: string, from: string) => named(messages.find((m) => m.subject === subject && m.fromName === from)!);
  // The answer cites Lena's message [1] and Alex's reply [2]; Theo's approval is found but not cited.
  const sources = [pick("Launch checklist — final review", "Lena Meyer"), pick("Re: Launch checklist — final review", "Alex Morgan"), pick("Release notes are approved", "Theo Grant")];
  useApp.setState({
    folderId: -1,
    query: SEARCH_QUESTION,
    answer: { question: SEARCH_QUESTION, busy: false, result: { text: "Lena needs your sign-off by Friday at 15:00.  [1]\n\nYou planned to review the open items on Friday morning.  [2]", subject: null, requestId: 0, held: null, sources, remembered: [], forgotten: [], tookMs: null } },
  });
  void useApp.getState().reloadList(false);
}

/** Frame 11:1232: four of today's conversations ticked, Lena's the open one. */
export function bulkState() {
  const id = (subject: string) => messages.find((m) => m.subject === subject && m.folderId >= 0 && !m.subject.startsWith("Re:"))!.id;
  const ticked = ["Launch checklist — final review", "Design review moved to 14:00", "Your monthly receipt", "Release notes are approved"].map(id);
  useApp.setState({ folderId: -1 });
  void useApp.getState().selectMessage(ticked[0]).then(() => useApp.setState({ selected: ticked }));
}

/** Frame 31:3173: each account has a folder of its own (Personal: Receipts, Work: Projects). */
export function moveState() {
  if (!folders.some((f) => f.role === "custom")) folders.push({ id: 16, accountId: 1, name: "Receipts", role: "custom", favorite: false }, { id: 26, accountId: 2, name: "Projects", role: "custom", favorite: false });
}

/** Frame 41:4093: the source of Lena's message, checked by the Work account's server. */
const LENA_SOURCE = [
  "Return-Path: <lena@northstar.example>",
  "Delivered-To: alex@northstar.example",
  "Received: from mx2.northstar.example (mx2.northstar.example [203.0.113.24])",
  "        by inbound.northstar.example with ESMTPS id 4f8a2c",
  "        for <alex@northstar.example>; Thu, 10 Dec 2026 10:24:07 +0000",
  "Authentication-Results: inbound.northstar.example;",
  "        spf=pass smtp.mailfrom=northstar.example;",
  "        dkim=pass header.d=northstar.example header.s=mail2026;",
  "        dmarc=pass header.from=northstar.example",
  "DKIM-Signature: v=1; a=rsa-sha256; c=relaxed/relaxed; d=northstar.example;",
  "        s=mail2026; h=from:to:subject:date:message-id;",
  "        bh=q1Xk0m8nV2c7T5rYw9uJ4eLsA3fHd6ZbP0oG1iKtN8E=",
  "From: Lena Meyer <lena@northstar.example>",
  "To: Alex Morgan <alex@northstar.example>",
  "Subject: Launch checklist — final review",
  "Date: Thu, 10 Dec 2026 10:24:03 +0000",
  "Message-ID: <c41f7a90.2026121010@northstar.example>",
  "In-Reply-To: <9be2d117.2026120917@northstar.example>",
  "References: <9be2d117.2026120917@northstar.example>",
  "MIME-Version: 1.0",
  'Content-Type: multipart/mixed; boundary="b1_7d3e"',
  "X-Mailer: Northstar Mail 8.4",
].join("\r\n");

export function sourceState() {
  const lena = messages.find((m) => m.id === 1)!;
  lena.auth = "id=outlook.office365.com;spf=pass;dkim=pass;dmarc=pass";
  const real = backend.messageSource.bind(backend);
  backend.messageSource = async (id) => (id === 1 ? lenaFull(lena.plain) : real(id));
  useApp.setState({ folderId: -1 });
  void useApp.getState().init().then(() => useApp.getState().reloadList(false)).then(() => useApp.getState().showSource(1));
}

/** The whole message: the headers, a text part and an HTML part, 4.2 KB as the frame says. */
function lenaFull(plain: string): string {
  const html = plain.split(/\n{2,}/).map((p) => `<p style="margin:0 0 12px">${p.replace(/\n/g, "<br>")}</p>`).join("\r\n");
  const parts = [
    "--b1_7d3e",
    'Content-Type: multipart/alternative; boundary="b2_7d3e"',
    "",
    "--b2_7d3e",
    "Content-Type: text/plain; charset=utf-8",
    "Content-Transfer-Encoding: 8bit",
    "",
    plain,
    "--b2_7d3e",
    "Content-Type: text/html; charset=utf-8",
    "Content-Transfer-Encoding: 8bit",
    "",
    `<html><body style="font-family:Arial,sans-serif;font-size:14px;line-height:1.5">\r\n${html}\r\n</body></html>`,
    "--b2_7d3e--",
    "--b1_7d3e",
    'Content-Type: application/pdf; name="launch-checklist-v3.pdf"',
    'Content-Disposition: attachment; filename="launch-checklist-v3.pdf"',
    "Content-Transfer-Encoding: base64",
    "",
  ].join("\r\n");
  const head = `${LENA_SOURCE}\r\n\r\n${parts}\r\n`;
  // The attachment is cut short here: enough base64 to make the 4.2 KB the frame shows.
  const left = Math.max(0, 4300 - new TextEncoder().encode(head).length - 16);
  const base64 = "JVBERi0xLjcKJcfsj6IKNSAwIG9iago8PC9MZW5ndGggNiAwIFIvRmlsdGVyIC9GbGF0ZURlY29kZT4+".repeat(60).slice(0, left).replace(/(.{76})/g, "$1\r\n");
  return `${head}${base64}\r\n--b1_7d3e--\r\n`;
}

/** Frame 10:487: a reply to Lena, written and saved, the original quoted under it. */
export function composeState(): Promise<void> {
  useApp.setState({ folderId: -1 });
  return useApp
    .getState()
    .selectMessage(1)
    .then(async () => {
      const st = useApp.getState();
      st.openReply(false);
      const d = useApp.getState().draft!;
      const html = "<p>Hi Lena,</p><p>I’ll take a look at those three items on Friday morning and send my sign-off before 15:00. Thanks for getting everything ready.</p><p>Best,<br>Alex</p>";
      const id = await st.saveDraft({ ...d, html });
      useApp.setState((x) => ({ draft: { ...d, html, id }, draftSaved: true, composeFocus: false, composeSeq: x.composeSeq + 1 }));
    });
}

/** Frame 41:3456: the Outbox, the failed reply to Lena open. Each waiting message keeps its text. */
export function outboxState(open: number | null = 901) {
  if (outbox.length === 0) outbox.push(...OUTBOX_FRAME.map((o) => ({ ...o })));
  const copy = (outboxId: number, accountId: number, to: string, subject: string, html: string) =>
    backend.saveDraft(null, accountId, JSON.stringify({ to, cc: "", bcc: "", subject, html, quote: "", inReplyTo: null, references: null, attachments: [], isReply: true, outboxId }), null);
  void Promise.all([
    copy(901, 2, "Lena Meyer <lena@northstar.example>", "Re: Launch checklist — final review", "<p>Hi Lena,</p><p>I’ll review the three open items on Friday morning and send my sign-off before 15:00.</p><p>Thanks,<br>Alex</p>"),
    copy(902, 2, "Nina Park <nina.park@northstar.example>", "Re: Design review moved to 14:00", "<p>14:00 works for me.</p>"),
    copy(903, 1, "Marcus Lee <marcus.lee@gmail.example>", "Re: Coffee next week?", "<p>Tuesday works.</p>"),
  ]).then(() => {
    useApp.setState({ folderId: -8, outboxOpen: open });
    void useApp.getState().init();
  });
}

/** Frame 14:1891: a summary of Lena's conversation waiting for review. */
export function aiRequestState() {
  useApp.setState({ folderId: -1 });
  void useApp
    .getState()
    .init()
    .then(() => useApp.getState().selectMessage(1))
    .then(() => useApp.getState().runAi({ kind: "summary", messageId: 1, warned: false }));
}

/** Frame 7:546: Lena's message open, its summary expanded, and one question answered in Ask Hanko. */
export function askState() {
  useApp.setState({ folderId: -1, askOpen: true });
  const st = useApp.getState();
  void st
    .setSetting("ai_preview", "off")
    .then(() => st.init())
    .then(() => useApp.getState().selectMessage(1))
    .then(() => Promise.all([useApp.getState().summarize(1, false), useApp.getState().askHanko("What do I need to do?")]));
}

/** Frame 10:884: the reply's rewrite suggested beside the original. */
export function rewriteState() {
  void useApp
    .getState()
    .setSetting("ai_preview", "off")
    .then(composeState)
    .then(() => useApp.getState().startRewrite("Make this shorter and keep it friendly", "Shorter"));
}

/** Frame 18:2161: the rewrite applied (the text replaced in one step), its notice showing. */
export function rewriteAppliedState() {
  void composeState().then(() => {
    const st = useApp.getState();
    const html = "<p>Hi Lena,</p><p>I’ll review the three open items on Friday morning and send my sign-off before 15:00.</p><p>Thanks,<br>Alex</p>";
    useApp.setState((x) => ({ draft: { ...x.draft!, html }, composeSeq: x.composeSeq + 1 }));
    st.showToast("Rewrite applied. Your original is kept.", { label: "Undo", run: () => {} }, undefined, "36:3621");
  });
}

/** Frame 26:1937: Settings, Accounts; Work needs signing in again (the sample's sync report). */
export function settingsState(page: "accounts" | "signatures" | "mail" | "appearance" | "rules" | "notifications" | "sync" | "about" | "ai", aiTab?: "features" | "connection" | "privacy" | "memory") {
  useApp.setState({ folderId: -1 });
  useApp.getState().setDialog("settings", page);
  if (page === "notifications") {
    void backend.setSetting("close_to_tray", "on");
  }
  if (aiTab) useApp.getState().setAiTab(aiTab);
  // The AI frames: the sample's own model server is set up.
  // 13:1537: never send the Personal account, the Receipts folder and one sender.
  if (aiTab === "privacy") void backend.setSetting("ai_never_send", JSON.stringify([{ kind: "account", value: 1 }, { kind: "folder", value: 16 }, { kind: "sender", value: "billing@papertrail.example" }]));
  if (aiTab === "privacy" && !folders.some((f) => f.id === 16)) folders.push({ id: 16, accountId: 1, name: "Receipts", role: "custom", favorite: false });
  if (page === "mail") {
    // 28:2359: three senders whose images load, two senders and one domain blocked.
    void backend.setSetting("image_senders", JSON.stringify(["receipts@papertrail.example", "lena@northstar.example", "updates@northstar.example"]));
    void backend.setSetting("blocked_senders", JSON.stringify(["deals@shop.example", "promo@travel.example", "spam.example"]));
  }
  useApp.getState().setProgress({ accountId: 2, phase: "error", done: 0, total: 0, message: "Work needs you to sign in again." });
}

/** Frame 41:4201: What's new after an update to 0.3.0. */
export function whatsNewState() {
  useApp.setState({ whatsNew: { version: "0.3.0", changes: ["Pin a message to keep it at the top of its folder.", "Rules can match on a sender’s whole domain.", "Images from the internet stay hidden until you ask for them.", "Undo send can wait 5, 10 or 30 seconds.", "Message source shows headers or the full raw text.", "Fixed: drafts keep their signature after a restart."] } });
}

/** Frames D10 and D21: adding another account; D21 with a refused password and a browser sign-in waiting. */
export function setupState(step: "choice" | "imap") {
  useApp.setState({ dialog: "add-account", setupStep: step });
  if (step === "imap")
    useApp.setState({
      setupForm: {
        name: "Alex Morgan",
        address: "alex@northstar.example",
        password: "correct-horse",
        imap: { host: "imap.northstar.example", port: "993", security: "tls", edited: false },
        smtp: { host: "smtp.northstar.example", port: "465", security: "tls", edited: false },
      },
      setupError: "The server refused the password. Check it, or use an app password if your provider asks for one.",
      setupWaiting: { provider: "google", requestId: "frame" },
    });
}
