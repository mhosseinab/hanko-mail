// Replies and forwards: the original message as text the writer can edit.
import { FORWARD_MARK } from "../lib/ai";
import type { Draft, MessageDetail } from "../types";

export const escapeHtml = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** A message's text as plain paragraphs the writer can edit. */
function textParagraphs(m: MessageDetail): string {
  // A message with only an HTML part still has its text: the engine derives it.
  const text = m.plain.trim() || new DOMParser().parseFromString(m.html ?? "", "text/html").body.textContent?.trim() || "";
  return text
    .split(/\n{2,}/)
    .map((p) => `<p>${escapeHtml(p.trim()).replace(/\n/g, "<br>")}</p>`)
    .join("");
}

/** The full date: "Today" would be wrong by the time the mail is read. */
const fullDate = (m: MessageDetail) => new Date(m.date * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

/** The message being answered, quoted under the reply: who wrote it and when, then its text. */
function quotedText(m: MessageDetail): string {
  return `<p>On ${fullDate(m)}, ${escapeHtml(m.fromName || m.fromAddress)} wrote:</p><blockquote>${textParagraphs(m)}</blockquote>`;
}

/** A message as editable text for forwarding: who sent it and when, then its text. */
export function forwardedText(m: MessageDetail): string {
  const from = m.fromName && m.fromName !== m.fromAddress ? `${escapeHtml(m.fromName)} &lt;${escapeHtml(m.fromAddress)}&gt;` : escapeHtml(m.fromAddress);
  return `<p>${FORWARD_MARK}<br>From: ${from}<br>Date: ${fullDate(m)}<br>Subject: ${escapeHtml(m.subject)}<br>To: ${escapeHtml(m.to)}</p>${textParagraphs(m)}`;
}

export const prefixed = (prefix: string, subject: string) => (new RegExp(`^${prefix}:`, "i").test(subject) ? subject : `${prefix}: ${subject}`);

/** Who a reply to `m` goes to: the sender, and with `everyone` also the other recipients, leaving out `own` (the account's address).
 * On your own sent message (a follow-up), as in Gmail: to whom it was sent, never to yourself. */
export function replyRecipients(m: MessageDetail, everyone: boolean, own: string): { to: string; cc: string } {
  const notMe = (list: string) => list.split(",").map((x) => x.trim()).filter((x) => x && !x.toLowerCase().includes(own.toLowerCase())).join(", ");
  const mine = !!own && m.fromAddress.trim().toLowerCase() === own.trim().toLowerCase();
  const sender = mine ? notMe(m.toAddresses) : m.fromName && m.fromName !== m.fromAddress ? `${m.fromName.replace(/[,;<>"]/g, " ")} <${m.fromAddress}>` : m.fromAddress;
  if (!everyone) return { to: sender, cc: "" };
  return { to: [sender, ...(mine ? [] : [notMe(m.toAddresses)])].filter(Boolean).join(", "), cc: notMe(m.ccAddresses) };
}

/** A reply to `m` for the composer: nothing typed yet; the original kept apart as `quote`, read-only until edited. */
export function composerReply(m: MessageDetail, everyone: boolean, own: string): Draft {
  return {
    ...replyDraft(m),
    ...replyRecipients(m, everyone, own),
    html: "",
    quote: `<blockquote>${textParagraphs(m)}</blockquote>`,
    quoteFrom: `On ${fullDate(m)}, ${m.fromName || m.fromAddress} wrote:`,
  };
}

/** A reply to the sender of `m`, with nothing typed yet: an empty line, and the message quoted under it. */
export function replyDraft(m: MessageDetail): Draft {
  return {
    accountId: m.accountId,
    ...replyRecipients(m, false, ""),
    bcc: "",
    subject: prefixed("Re", m.subject),
    html: `<p></p>${quotedText(m)}`,
    quote: "",
    inReplyTo: m.messageIdHeader,
    references: [m.references, m.messageIdHeader].filter(Boolean).join(" ") || null,
    replyTo: { id: m.id, date: m.date, from: m.fromAddress },
    attachments: [],
    isReply: true,
  };
}
