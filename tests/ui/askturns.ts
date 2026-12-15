// Made-up turns for Ask Hanko: every state the panel can show, set straight into the store.
const TODAY = 1796894640; // 10 Dec 2026, 10:24, the sample's day
const mail = (id: number, subject: string, fromName: string, minutes = 0) => ({ id, accountId: 2, folderId: 20, folderName: "Inbox", accountAddress: "alex@northstar.example", fromName, fromAddress: `${fromName.split(" ")[0].toLowerCase()}@northstar.example`, to: "me", subject, preview: "", date: TODAY - minutes * 60, unread: false, flagged: false, pinned: false, focused: true, hasAttachment: false, categories: [], snoozedUntil: null, auth: null });
const LENA = mail(1, "Launch checklist — final review", "Lena Meyer");
const THEO = mail(4, "Release notes are approved", "Theo Grant", 98);

const step = (n: number, tool: "sql" | "open" | "remote_search" | "collect" | "skill", about: string, done = true, read = 0, total = 0) => ({ token: "t", n, tool, about, read, total, done });
const SEARCHED = [step(1, "sql", "Lena sign-off"), step(2, "open", "Launch checklist — final review")];
const result = { text: "Lena needs your sign-off by Friday at 15:00. [1]\n\nTheo has approved the release notes, so only your review is open. [2]", subject: null, requestId: 1, held: null as string | null, sources: [LENA, THEO], remembered: [], forgotten: [], tookMs: 600, leftOut: 0, incomplete: null as string | null, html: null as string | null, cut: false, unproven: [] as string[], requests: 3 };
const turn = { id: 1, question: "When does Lena need my sign-off?", messageId: null as number | null, steps: SEARCHED, result: result as object | null, failed: null as string | null, busy: false };
const busy = { ...turn, busy: true, result: null };

export const TURNS = {
  planning: { ...busy, steps: [] },
  searching: { ...busy, steps: [step(1, "sql", "Lena sign-off", false)] },
  opening: { ...busy, steps: [SEARCHED[0], step(2, "open", "Launch checklist — final review", false)] },
  remote: { ...busy, steps: [step(1, "remote_search", "Lena sign-off", false)] },
  collecting: { ...busy, steps: [SEARCHED[0], step(2, "collect", "", false, 24, 1204)] },
  skill: { ...busy, steps: [step(1, "skill", "", false)] },
  answering: busy,
  writing: { ...busy, steps: [{ ...SEARCHED[0], found: "2 rows" }, SEARCHED[1]], live: { round: 3, thought: "The checklist names the day and the hour.", text: "Lena needs your sign-off by Friday" } },
  answer: turn,
  conversation: { ...turn, question: "What do I need to do?", messageId: 1 },
  leftOut: { ...turn, result: { ...result, leftOut: 3 } },
  uncited: { ...turn, result: { ...result, text: "Lena needs your sign-off by Friday at 15:00." } },
  nothing: { ...turn, result: { ...result, text: "", sources: [] } },
  incomplete: { ...turn, result: { ...result, incomplete: "It stopped after 12 requests." } },
  cut: { ...turn, result: { ...result, cut: true, requests: 12 } },
  unproven: { ...turn, result: { ...result, unproven: ["4711", "12.50"] } },
  formatted: { ...turn, result: { ...result, html: "<h3>Open</h3><p>Two <strong>sign-offs</strong>. [1]</p><ul><li>Yours by Friday</li><li>Theo’s is given [2]</li></ul><table><thead><tr><th>Who</th><th>Until</th></tr></thead><tbody><tr><td>You</td><td>Friday 15:00</td></tr></tbody></table>" } },
  failed: { ...turn, result: null, failed: "The AI service could not be reached." },
  failedKept: { ...turn, failed: "The AI service could not be reached." },
};
export type TurnName = keyof typeof TURNS;
