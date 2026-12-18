import { checkDeletion, messageMetadata } from "./deletion";
// Reading and moving mail in the sample backend.
import { parseQuery } from "../../lib/query";
import { searchMessages } from "../../lib/search";
import type { Backend } from "../index";
import type { FolderRole, Label, MessageDetail } from "../../types";
import { UNIFIED, type ListOnly, type ListSort, type ListSortBy } from "../api";
import { folderId, folders, messages } from "./data";
import { sampleSeconds, SAMPLE_NOW } from "./clock";
import { fileText, matchedFile } from "./files";
import { changed, find, named, settings } from "./state";
import { matchesSender, senderList } from "../../lib/senders";
import { tracked, waitingForReply } from "./followUps";
import { hasDeadline } from "./deadlines";
import { isScreened } from "./screening";
import { inKindView, isKindView } from "./kinds";
type MailApi = Pick<
  Backend,
  | "listFolders" | "setFavorite" | "markFolderRead" | "listMessages" | "listPinned" | "search" | "searchServer" | "getMessage" | "threadMessages"
  | "setFlags" | "setFlagsMany" | "listMessageIds" | "moveMessages" | "deleteMessages" | "undoMoves" | "messageMetadata" | "sweep" | "setCategories" | "listLabels" | "createLabel" | "renameLabel" | "setLabelColour" | "snooze" | "blockSender" | "setSenderFocus" | "unsubscribe" | "messageSource"
>;
/** The labels made so far: the design's five, two of them in the navigation. */
const labels: Label[] = [
  { name: "Work", colour: "brand", inNav: false },
  { name: "Personal", colour: "success", inNav: false },
  { name: "Receipts", colour: "warning", inNav: true },
  { name: "Projects", colour: "ai", inNav: true },
  { name: "Travel", colour: "danger", inNav: false },
];
const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
function labelName(raw: string): string {
  const name = raw.trim();
  if (!name || name.length > 60) throw "A label needs a name of 1 to 60 characters.";
  return name;
}
const newestFirst = (a: MessageDetail, b: MessageDetail) => b.date - a.date;
const roleOf = (m: MessageDetail) => folders.find((f) => f.id === m.folderId)?.role;
const isInbox = (m: MessageDetail) => roleOf(m) === "inbox";
const snoozed = (m: MessageDetail) => m.snoozedUntil !== null && m.snoozedUntil > sampleSeconds();
const UNIFIED_ROLES: Record<number, FolderRole> = { [UNIFIED.inbox]: "inbox", [UNIFIED.sent]: "sent", [UNIFIED.drafts]: "drafts", [UNIFIED.archive]: "archive", [UNIFIED.trash]: "trash" };
/** A folder, or one of the unified views across accounts (negative ids, as in the engine). */
function inView(id: number, m: MessageDetail, focused: boolean | null = null): boolean {
  if (id === UNIFIED.flagged) return m.flagged && roleOf(m) !== "trash" && roleOf(m) !== "junk";
  if (id === UNIFIED.snoozed) return snoozed(m);
  if (id === UNIFIED.priority) return roleOf(m) === "inbox" && priorityMail(m);
  if (id === -16) return roleOf(m) === "sent" && tracked(m);
  if (id === UNIFIED.followUp) return roleOf(m) === "sent" && waitingForReply(m);
  if (id === UNIFIED.screener) return roleOf(m) === "inbox" && isScreened(m);
  if (isScreened(m) && roleOf(m) === "inbox") return false;
  const kind = inKindView(id, m, roleOf(m) === "inbox", priorityMail(m), focused);
  if (kind !== undefined) return kind;
  if (id === UNIFIED.due) return hasDeadline(m.id) && roleOf(m) !== "trash" && roleOf(m) !== "junk";
  return id < 0 ? roleOf(m) === UNIFIED_ROLES[id] : m.folderId === id;
}
const size = (m: MessageDetail) => m.plain.length + m.attachments.reduce((n, a) => n + a.size, 0);
/** What a list is sorted by, as the engine: text from A, size and flags largest first. */
const keys: Record<Exclude<ListSortBy, "date">, (m: MessageDetail) => string | number> = {
  from: (m) => (m.fromName || m.fromAddress).toLowerCase(),
  subject: (m) => m.subject.toLowerCase(),
  size: (m) => -size(m),
  flag: (m) => (m.flagged ? 0 : 1),
};
function order(sort: ListSort, by: ListSortBy) {
  return (a: MessageDetail, b: MessageDetail) => {
    if (by === "date") return sort === "oldest" ? -newestFirst(a, b) : newestFirst(a, b);
    const [x, y] = [keys[by](a), keys[by](b)];
    const c = x < y ? -1 : x > y ? 1 : 0;
    return (sort === "oldest" ? -c : c) || newestFirst(a, b);
  };
}
const inFolder = (id: number, focused: boolean | null, sort: ListSort = "newest", by: ListSortBy = "date") =>
  messages
    .filter((m) => inView(id, m, focused))
    .filter((m) => (focused === null || (m.focused || priorityMail(m)) === focused) && (id === -16 || id === UNIFIED.snoozed || !snoozed(m)))
    .sort(order(sort, by))
    .map(named);
const narrows: Record<ListOnly, (m: MessageDetail) => boolean> = { unread: (m) => m.unread, flagged: (m) => m.flagged, files: (m) => m.hasAttachment, to_me: (m) => m.to === "me", priority: (m) => priorityMail(m), your_move: (m) => m.to === "me" && !/^(no-?reply|notif)/i.test(m.fromAddress) };
function priorityMail(m: MessageDetail) {
  return matchesSender(senderList(settings.get("priority_senders")), m.fromAddress);
}
const narrowed = (list: MessageDetail[], only: ListOnly | null) => list.filter((m) => only === null || narrows[only](m));
// Moves that can still be undone: operation id -> where the message was.
const undoable = new Map<number, { id: number; folderId: number }>();
let nextOp = 0;
function moveTo(id: number, target: number): number[] {
  const m = find(id);
  if (!m || m.folderId === target) return [];
  const notJunk = roleOf(m) === "junk" && folders.find((f) => f.id === target)?.role === "inbox";
  if (notJunk) settings.set("blocked_senders", JSON.stringify((JSON.parse(settings.get("blocked_senders") ?? "[]") as string[]).filter((e) => e !== m.fromAddress.toLowerCase())));
  undoable.set(++nextOp, { id, folderId: m.folderId });
  (m.folderId = target), (m.pinned = false);
  return [nextOp];
}
export const mail: MailApi = {
  listFolders: async () => folders.map((f) => ({ ...f, unread: messages.filter((m) => m.folderId === f.id && m.unread).length })),
  setFavorite: async (id, favorite) => {
    const f = folders.find((x) => x.id === id);
    if (f) f.favorite = favorite;
    changed(0);
  },
  markFolderRead: async (id) => {
    const ids = new Set(inFolder(id, null).map(m => m.id));
    for (const m of messages) if (ids.has(m.id)) m.unread = false;
    changed(0);
  },
  listMessages: async (id, focused, limit, offset, only, sort, by, peek = false) => narrowed(inFolder(id, focused, sort, by), only).slice(offset, offset + limit + Number(peek)),
  listMessageIds: async (id, focused, only) => narrowed(inFolder(id, focused), only).map((m) => m.id),
  listPinned: async (id, focused, only = null) => (id < UNIFIED.inbox && !isKindView(id) ? [] : narrowed(inFolder(id, focused),only).filter((m) => m.pinned)),
  search: async (query, filters, offset = 0) => searchMessages(messages, query, filters, SAMPLE_NOW, fileText).slice(offset, offset+301).map((m) => ({ ...named(m), matchedFile: matchedFile(m, parseQuery(query).words) })),
  searchServer: async () => 0,
  getMessage: async (id) => {
    const m = find(id);
    if (!m) throw new Error("This message no longer exists.");
    return named(m);
  },
  threadMessages: async (id) => {
    const m = find(id);
    if (!m) return [];
    const key = (x: MessageDetail) => x.references?.split(" ")[0] ?? x.messageIdHeader;
    return messages.filter((x) => x.accountId === m.accountId && key(x) === key(m)).sort((a, b) => a.date - b.date).map(named);
  },
  setFlags: async (id, flags) => {
    const m = find(id);
    if (!m) return;
    Object.assign(m, flags);
    changed(m.accountId);
  },
  setFlagsMany: async (ids, flags) => {
    for (const id of ids) await mail.setFlags(id, flags);
  },
  moveMessages: async (ids, target) => {
    const ops = ids.flatMap((id) => {
      const m = find(id);
      return m ? moveTo(id, "folderId" in target ? target.folderId : folderId(m.accountId, target.role)) : [];
    });
    changed(0);
    return ops;
  },
  messageMetadata,
  deleteMessages: async (ids, targets) => {
    checkDeletion(targets ?? []);
    const ops = ids.flatMap((id) => {
      const m = find(id);
      if (!m) return [];
      const trash = folderId(m.accountId, "trash");
      if (m.folderId === trash) {
        messages.splice(messages.indexOf(m), 1); // already in Trash: gone for good
        return [];
      }
      return moveTo(id, trash);
    });
    changed(0);
    return ops;
  },
  undoMoves: async (ops) => {
    let undone = 0;
    for (const op of ops) {
      const was = undoable.get(op);
      const m = was && find(was.id);
      if (was && m) {
        m.folderId = was.folderId;
        undoable.delete(op);
        undone += 1;
      }
    }
    changed(0);
    return undone;
  },
  sweep: async (id) => {
    const m = find(id);
    if (!m) return [];
    return messages.filter((x) => x.folderId === m.folderId && x.fromAddress === m.fromAddress).map((x) => x.id);
  },
  setCategories: async (id, categories) => {
    const m = find(id);
    if (m) m.categories = categories;
    changed(0);
  },
  // The same rules as src-tauri/src/db.rs (labels).
  listLabels: async () => {
    const carried = [...new Set(messages.flatMap((m) => m.categories))].filter((n) => !labels.some((l) => same(l.name, n)));
    return [...labels.map((l) => ({ ...l })), ...carried.sort().map((name) => ({ name, colour: "muted" as const, inNav: false }))];
  },
  createLabel: async (raw, colour) => {
    const name = labelName(raw);
    if ((await mail.listLabels()).some((l) => same(l.name, name))) throw `There is already a label "${name}".`;
    const label = { name, colour, inNav: true };
    labels.push(label);
    changed(0);
    return { ...label };
  },
  renameLabel: async (from, raw) => {
    const to = labelName(raw);
    if (!same(from, to) && (await mail.listLabels()).some((l) => same(l.name, to))) throw `There is already a label "${to}".`;
    const l = labels.find((x) => same(x.name, from));
    if (l) l.name = to;
    else labels.unshift({ name: to, colour: "muted", inNav: false });
    for (const m of messages) if (m.categories.some((c) => same(c, from))) m.categories = [...m.categories.filter((c) => !same(c, from) && !same(c, to)), to];
    changed(0);
  },
  setLabelColour: async (name, colour) => {
    const l = labels.find((x) => same(x.name, name));
    if (l) l.colour = colour;
    else labels.push({ name: labelName(name), colour, inNav: false });
    changed(0);
  },
  snooze: async (id, until) => {
    const m = find(id);
    if (m) m.snoozedUntil = until;
    changed(0);
  },
  blockSender: async (id, wholeDomain) => {
    const m = find(id);
    if (!m) return [];
    const list: string[] = JSON.parse(settings.get("blocked_senders") ?? "[]");
    const entry = wholeDomain ? `@${m.fromAddress.split("@").pop()}` : m.fromAddress.toLowerCase();
    if (!list.includes(entry)) settings.set("blocked_senders", JSON.stringify([...list, entry]));
    for (const x of messages) {
      const hit = wholeDomain ? x.fromAddress.endsWith(entry) : x.fromAddress.toLowerCase() === entry;
      if (hit && isInbox(x)) x.folderId = folderId(x.accountId, "junk");
    }
    changed(0);
    return [];
  },
  setSenderFocus: async (id, focused) => {
    const m = find(id);
    if (!m) return;
    messages.filter((x) => x.fromAddress === m.fromAddress).forEach((x) => (x.focused = focused));
    changed(0);
  },
  unsubscribe: async () => "posted",
  messageSource: async (id) => {
    const m = find(id);
    if (!m) throw new Error("This message no longer exists.");
    const headers = [
      `Return-Path: <${m.fromAddress}>`,
      `Authentication-Results: ${(m.auth ?? "").replace("id=", "").replace(/;/g, "; ")}`,
      `From: ${m.fromName} <${m.fromAddress}>`,
      `To: ${m.toAddresses}`,
      `Subject: ${m.subject}`,
      `Date: ${new Date(m.date * 1000).toUTCString()}`,
      `Message-ID: <${m.messageIdHeader}>`,
      "MIME-Version: 1.0",
      `Content-Type: ${m.html ? "text/html" : "text/plain"}; charset=utf-8`,
    ];
    return headers.join("\r\n") + "\r\n\r\n" + (m.html ?? m.plain);
  },
};
