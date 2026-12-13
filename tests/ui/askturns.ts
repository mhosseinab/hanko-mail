// Made-up turns for Ask Hanko: every state the panel can show, set straight into the store.
const TODAY = 1796894640; // 10 Dec 2026, 10:24, the sample's day
const mail = (id: number, subject: string, fromName: string, minutes = 0) => ({ id, accountId: 2, folderId: 20, folderName: "Inbox", accountAddress: "alex@northstar.example", fromName, fromAddress: `${fromName.split(" ")[0].toLowerCase()}@northstar.example`, to: "me", subject, preview: "", date: TODAY - minutes * 60, unread: false, flagged: false, pinned: false, focused: true, hasAttachment: false, categories: [], snoozedUntil: null, auth: null });
const LENA = mail(1, "Launch checklist — final review", "Lena Meyer");
const THEO = mail(4, "Release notes are approved", "Theo Grant", 98);
const MAIL = [LENA, mail(2, "Design review moved to 14:00", "Nina Park", 32), mail(3, "Your monthly receipt", "Papertrail", 66), THEO, mail(5, "Website feedback", "Studio North", 1100), mail(6, "Coffee next week?", "Marcus Lee", 1300), mail(8, "Your itinerary is ready", "Atlas Travel", 1500)];

const plan = { operation: "answer", words: [] as string[], from: "", to: "", after: "", before: "", unread: false, flagged: false, hasAttachment: false, messageId: null as number | null, earlier: [] as string[] };
const found = { plan, total: 84, messages: MAIL, heldBack: 2, withoutText: 0, loosened: [] as string[] };
const result = { text: "Lena needs your sign-off by Friday at 15:00. [1]\n\nTheo has approved the release notes, so only your review is open. [2]", subject: null, requestId: 1, held: null as string | null, sources: [LENA, THEO], remembered: [], forgotten: [], tookMs: 600, checks: [{ source: 1, quote: "send your sign-off by Friday at 15:00", confirmed: true }, { source: 2, quote: "everything is signed off", confirmed: false }], rows: [] as object[], totals: [] as object[], read: 6, matching: 82, requests: 1, incomplete: null as string | null };
const turn = { id: 1, question: "When does Lena need my sign-off?", messageId: null as number | null, step: null as string | null, plan: { ...plan, from: "Lena", words: ["sign-off", "review"], after: "2026-12-01" }, found: found as object | null, result: result as object | null, failed: null as string | null, outdated: false, busy: false, reading: null as object | null, readAll: null as object | null };

const row = (source: number, what: string, amount: string | null, due: string | null, confirmed = true) => ({ source, what, amount, currency: amount ? "EUR" : null, due, quote: what, confirmed });
const bills = { ...turn, question: "Which invoices are due?", plan: { ...plan, operation: "extract", words: ["invoice", "bill", "receipt"], after: "2026-11-01" } };
const table = { ...result, text: "", checks: [], sources: [MAIL[2], MAIL[4], MAIL[6], MAIL[3]], rows: [row(1, "Papertrail, December", "49.00", "2026-12-18"), row(2, "Studio North, website", "1200.00", "2026-12-20"), row(3, "Atlas Travel, booking", "310.50", "2026-12-22"), row(4, "Cloud hosting", "85.00", null, false)], totals: [{ currency: "EUR", amount: "1559.50" }] };
const here = { ...turn, question: "What do I need to do?", messageId: 1, plan: { ...plan, messageId: 1 }, found: { ...found, total: 3, heldBack: 0 }, result: { ...result, read: 3, matching: 3 } };
const readAll = { host: "api.example.com", instruction: "Find the amounts.", ids: Array.from({ length: 82 }, (_, i) => i + 1), requests: 14, heldBack: 2, withoutText: 0, text: "From: [Person 1]\nSubject: Your monthly receipt", hidden: [{ placeholder: "[Person 1]", value: "Papertrail" }] };

export const TURNS = {
  planning: { ...turn, busy: true, step: "planning", plan: null, found: null, result: null },
  searching: { ...turn, busy: true, step: "searching", found: null, result: null },
  answering: { ...turn, busy: true, step: "answering", result: null },
  answer: turn,
  conversation: here,
  count: { ...turn, question: "How many mails did Lena send this month?", plan: { ...plan, operation: "count", from: "Lena", after: "2026-12-01" }, found: { ...found, total: 1204, heldBack: 0 }, result: null },
  list: { ...turn, question: "What came in this week?", plan: { ...plan, operation: "list", after: "2026-12-06" }, found: { ...found, total: 24, heldBack: 0 }, result: null },
  latest: { ...turn, question: "What was the last mail from Theo?", plan: { ...plan, operation: "latest", from: "Theo" }, found: { ...found, total: 9, heldBack: 0, messages: [THEO] }, result: null },
  amounts: { ...bills, result: table },
  amountsAll: { ...bills, result: { ...table, read: 82, matching: 82, requests: 14, rows: table.rows.slice(0, 3) } },
  unknown: { ...bills, result: { ...table, rows: [row(1, "Papertrail, December", "120.50", "2026-12-18"), row(0, "Office chairs", "300.00", null, false)].map((r) => ({ ...r, currency: null })), totals: [{ currency: "", amount: "120.50" }] } },
  uncited: { ...turn, result: { ...result, text: "Lena needs your sign-off by Friday at 15:00.", checks: [] } },
  nothing: { ...turn, found: { ...found, total: 0, heldBack: 0, messages: [], withoutText: 3, loosened: ["from", "dates"] }, result: { ...result, text: "", held: "No mail on this computer that may be sent matches this question, so nothing was sent.", sources: [], checks: [], read: 0, matching: 0, requests: 0 } },
  loosened: { ...turn, found: { ...found, loosened: ["from"], withoutText: 1 } },
  filters: { ...turn, plan: { ...plan, from: "Lena", to: "Alex", words: ["sign-off"], after: "2026-12-01", before: "2026-12-05", unread: true, flagged: true, hasAttachment: true }, outdated: true },
  filtersUnanswered: { ...turn, outdated: true, result: null },
  held: { ...here, found: { ...found, total: 1, heldBack: 1 }, result: { ...result, text: "", sources: [], checks: [], held: "contoso.example is on your never-send list, so AI features are disabled.", read: 0, matching: 0, requests: 0 } },
  confirm: { ...bills, result: table, readAll },
  confirmAnswer: { ...turn, readAll },
  reading: { ...bills, result: table, reading: { read: 24, total: 82 } },
  stopped: { ...bills, result: { ...table, read: 24, matching: 82, requests: 4, incomplete: "Stopped." } },
  broke: { ...bills, result: { ...table, read: 12, matching: 82, requests: 2, incomplete: "The AI service could not be reached." } },
  failed: { ...turn, result: null, failed: "The AI service could not be reached." },
  failedKept: { ...turn, failed: "The AI service could not be reached." },
};
export type TurnName = keyof typeof TURNS;
