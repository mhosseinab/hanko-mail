// The design's content: the accounts, folders and mail drawn in the Figma
// frames (frame 01 inbox, the Lena Meyer thread, frame 26 outbox, frame 27
// newsletter). Exactly what the design shows, so a screen can be laid over it.
import type { Account, Folder, FolderRole, MessageDetail, OutboxItem } from "../../types";
import { ASK_MAIL } from "./askMail";
import { at, sampleSeconds } from "./clock";
import { FILE_MAIL } from "./fileMail";
import { NEWSLETTER_HTML } from "./newsletter";
import { OTHER_MAIL, toOther } from "./otherMail";
import { ROW_CASES } from "./rowCases";

export const PERSONAL = 1;
export const WORK = 2;

export const accounts: Account[] = [
  { id: PERSONAL, address: "alex.morgan@gmail.com", name: "Personal", displayName: "Alex Morgan", kind: "gmail", authServer: "mx.google.com", oauth: true, imap: null, smtp: null },
  { id: WORK, address: "alex@northstar.example", name: "Work", displayName: "Alex Morgan", kind: "outlook", authServer: "outlook.office365.com", oauth: true, imap: null, smtp: null },
];

const roles: [FolderRole, string][] = [
  ["inbox", "Inbox"],
  ["drafts", "Drafts"],
  ["sent", "Sent"],
  ["trash", "Trash"],
  ["junk", "Junk"],
  ["archive", "Archive"],
];

type BareFolder = Omit<Folder, "unread">;
export const folders: BareFolder[] = accounts.flatMap((a) => roles.map(([role, name], i) => ({ id: a.id * 10 + i, accountId: a.id, name, role, favorite: role === "inbox" })));

export const folderId = (accountId: number, role: FolderRole) => folders.find((f) => f.accountId === accountId && f.role === role)!.id;

export interface Seed {
  from: string;
  address: string;
  subject: string;
  preview: string;
  body: string[];
  date: number;
  account: number;
  role?: FolderRole;
  /** Who it went to; "me" unless said (a sent message's recipient). */
  to?: string;
  html?: string;
  unread?: boolean;
  flagged?: boolean;
  labels?: string[];
  files?: [string, number][];
  thread?: string;
  list?: boolean;
}

let nextId = 0;
export function make(s: Seed): MessageDetail {
  nextId += 1;
  return {
    id: nextId,
    accountId: s.account,
    folderId: folderId(s.account, s.role ?? "inbox"),
    folderName: "",
    accountAddress: accounts.find((a) => a.id === s.account)!.address,
    fromName: s.from,
    fromAddress: s.address,
    auth: "id=mx.example.com;spf=pass;dkim=pass;dmarc=pass",
    unsubscribeTo: s.list ? "northstar.example" : null,
    unsubscribe: s.list ? "one-click" : null,
    to: s.to ?? "me",
    cc: "",
    subject: s.subject,
    preview: s.preview,
    html: s.html ?? null,
    plain: s.body.join("\n\n"),
    date: s.date,
    unread: s.unread ?? false,
    pinned: false,
    flagged: s.flagged ?? false,
    focused: !s.list,
    categories: s.labels ?? [],
    snoozedUntil: null,
    messageIdHeader: `sample-${nextId}@hankomail.test`,
    references: s.thread ? `<${s.thread}@hankomail.test>` : null,
    // A sent message went to its recipient; the rest came to Alex.
    toAddresses: s.to ?? "Alex Morgan <alex@northstar.example>",
    ccAddresses: "",
    hasAttachment: (s.files ?? []).length > 0,
    attachments: (s.files ?? []).map(([name, size]) => ({ name, size, mimeType: name.endsWith(".xlsx") ? "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" : "application/pdf" })),
  };
}

const OLDER: [string, string, string, number, number, boolean][] = [
  ["Nina Park", "Agenda for Monday", "Three points for the weekly sync.", 2, WORK, true],
  ["Papertrail", "Your November receipt", "Your November receipt is ready.", 2, PERSONAL, false],
  ["Theo Grant", "Release candidate 2", "The second release candidate is up.", 2, WORK, true],
  ["Studio North", "Homepage drafts", "Two directions for the homepage.", 3, WORK, false],
  ["Marcus Lee", "Running club", "Saturday at nine, same place.", 3, PERSONAL, true],
  ["Lena Meyer", "Launch date", "We are going with the 15th.", 3, WORK, true],
  ["Atlas Travel", "Your booking", "Your hotel booking is confirmed.", 4, PERSONAL, false],
  ["Northstar Updates", "Product notes for November", "Search got faster.", 4, PERSONAL, false],
  ["Nina Park", "Design system review", "Notes from the review.", 4, WORK, true],
  ["Theo Grant", "Changelog wording", "Can you read the changelog?", 5, WORK, true],
  ["Studio North", "Invoice for October", "Our invoice for October.", 5, WORK, false],
  ["Marcus Lee", "Photos from the trip", "Finally sorted the photos.", 5, PERSONAL, true],
  ["Lena Meyer", "Kick-off notes", "Notes from the launch kick-off.", 6, WORK, true],
  ["Papertrail", "Account update", "We updated our terms.", 6, PERSONAL, false],
  ["Atlas Travel", "Trip ideas", "Three weekends away.", 6, PERSONAL, true],
  ["Theo Grant", "Release checklist v2", "Second pass of the checklist.", 6, WORK, false],
];

const LENA = "lena.meyer@northstar.example";
const THEO = "theo.grant@northstar.example";
const LAUNCH = "launch-checklist";

export const messages: MessageDetail[] = [
  // Frame 01, top to bottom.
  make({
    from: "Lena Meyer",
    address: LENA,
    subject: "Launch checklist — final review",
    preview: "Could you review the open items?",
    body: [
      "Hi Alex,",
      "The updated checklist is ready. Could you review the three open items and send your sign-off by Friday at 15:00?",
      "Theo has approved the release notes. I’ll share the final version once your review is in.",
      "Thanks,\nLena",
    ],
    date: at(0, 10, 24),
    account: WORK,
    labels: ["Work"],
    files: [["launch-checklist-v3.pdf", 248 * 1024]],
    thread: LAUNCH,
  }),
  make({ from: "Nina Park", address: "nina.park@northstar.example", subject: "Design review moved to 14:00", preview: "I’ve updated the invite. See you there.", body: ["Hi Alex,", "I’ve updated the invite. See you there.", "Nina"], date: at(0, 9, 52), account: WORK, unread: true }),
  make({ from: "Papertrail", address: "receipts@papertrail.example", subject: "Your monthly receipt", preview: "Your December receipt is ready.", body: ["Your December receipt is ready.", "Papertrail"], date: at(0, 9, 18), account: PERSONAL, unread: true, labels: ["Receipts"] }),
  make({ from: "Theo Grant", address: THEO, subject: "Release notes are approved", preview: "No blocker on my side. Ready to go.", body: ["Hi Alex,", "No blocker on my side. Ready to go.", "Theo"], date: at(0, 8, 46), account: WORK }),
  make({ from: "Studio North", address: "hello@studionorth.example", subject: "Website feedback", preview: "A few thoughts on the latest version.", body: ["Hi Alex,", "A few thoughts on the latest version.", "Studio North"], date: at(1, 18, 12), account: WORK, labels: ["Projects"] }),
  make({ from: "Marcus Lee", address: "marcus.lee@gmail.example", subject: "Coffee next week?", preview: "Would Tuesday morning work?", body: ["Hey Alex,", "Would Tuesday morning work?", "Marcus"], date: at(1, 17, 30), account: PERSONAL, unread: true }),
  make({
    from: "Northstar Updates",
    address: "updates@northstar.example",
    subject: "Product notes for December",
    preview: "A quieter workspace, a clearer inbox.",
    body: ["A quieter workspace, a clearer inbox.", "December’s release is about attention."],
    html: NEWSLETTER_HTML,
    date: at(1, 16, 40),
    account: PERSONAL,
    labels: ["Personal"],
    list: true,
  }),
  make({ from: "Atlas Travel", address: "trips@atlastravel.example", subject: "Your itinerary is ready", preview: "Everything you need for your trip.", body: ["Everything you need for your trip.", "Atlas Travel"], date: at(1, 9, 15), account: PERSONAL, labels: ["Travel"] }),
  // The two earlier messages of Lena's thread ("2 earlier messages · Alex, Theo").
  make({ from: "Theo Grant", address: THEO, subject: "Re: Launch checklist — final review", preview: "The release notes look good from my side.", body: ["The release notes look good from my side.", "Theo"], date: at(1, 15, 10), account: WORK, role: "archive", thread: LAUNCH }),
  make({ from: "Alex Morgan", address: "alex@northstar.example", subject: "Re: Launch checklist — final review", preview: "I can review the remaining items on Friday morning.", body: ["I can review the remaining items on Friday morning.", "Alex"], date: at(1, 17, 20), account: WORK, role: "sent", thread: LAUNCH, to: `Lena Meyer <${LENA}>` }),
  // Below the fold of frame 01: the rest of the 24 messages of "1 of 24", nine of them unread, so
  // All inboxes counts the drawn "12".
  ...OLDER.map(([from, subject, preview, days, account, unread], i) =>
    make({ from, address: `${from.toLowerCase().replace(/[^a-z]+/g, ".")}@example.com`, subject, preview, body: [preview], date: at(days, 11, 30 - i), account, unread }),
  ),
  // Snoozed until tomorrow morning: hidden from the inbox, counted under Snoozed ("2").
  { ...make({ from: "Nina Park", address: "nina.park@northstar.example", subject: "Quarterly planning notes", preview: "Notes from the planning call.", body: ["Notes from the planning call."], date: at(2, 14, 5), account: WORK }), snoozedUntil: at(-1, 8, 0) },
  { ...make({ from: "Atlas Travel", address: "trips@atlastravel.example", subject: "Check in for your flight", preview: "Check-in opens 24 hours before departure.", body: ["Check-in opens 24 hours before departure."], date: at(2, 9, 40), account: PERSONAL }), snoozedUntil: at(-1, 8, 0) },
];

// "?many=50000" adds that many older messages, for the long-list tests.
const many = Number(typeof location === "undefined" ? 0 : (new URLSearchParams(location.search).get("many") ?? 0));
for (let i = 0; i < many; i++) {
  messages.push(make({ from: `Sender ${i}`, address: `sender${i}@example.com`, subject: `Older message ${i}`, preview: "An older message.", body: ["An older message."], date: at(3, 9, 0) - i * 60, account: PERSONAL, unread: i % 3 === 0 }));
}

// Last, so the ids of the mail above stay as they are.
messages.push(...[...ASK_MAIL, ...FILE_MAIL].map(make));

// "?other" fills the Other tab as frame 7b draws it (otherMail.ts).
if (typeof location !== "undefined" && new URLSearchParams(location.search).has("other")) {
  toOther(messages);
  messages.push(...OTHER_MAIL.map((seed) => ({ ...make(seed), focused: false })));
}

// "?rows" adds the row layout cases to Archive (rowCases.ts).
if (typeof location !== "undefined" && new URLSearchParams(location.search).has("rows")) messages.push(...ROW_CASES.map(make));

/** The outbox: empty, as frame 01 draws no Outbox in the navigation. The outbox screen adds OUTBOX_FRAME. */
export const outbox: OutboxItem[] = [];

/** Frame 26: one failed, one sending, one waiting for the network. */
export const OUTBOX_FRAME: OutboxItem[] = [
  { id: 901, accountId: WORK, to: `Lena Meyer <${LENA}>`, subject: "Re: Launch checklist — final review", sendAt: at(0, 10, 32), attempts: 1, lastError: "Work needs you to sign in again." },
  { id: 902, accountId: WORK, to: "Nina Park <nina.park@northstar.example>", subject: "Re: Design review moved to 14:00", sendAt: sampleSeconds() + 8, attempts: 0, lastError: null },
  { id: 903, accountId: PERSONAL, to: "Marcus Lee <marcus.lee@gmail.example>", subject: "Re: Coffee next week?", sendAt: at(0, 10, 20), attempts: 1, lastError: "Could not connect to the mail server: the network is unreachable." },
];
