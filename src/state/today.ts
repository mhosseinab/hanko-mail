// The Today page: what needs you today, gathered from the views it summarises.
import { aiOn } from "../lib/ai";
import { backend, errorText } from "../backend";
import { dayKey, readPlan, sourceKey, type Plan } from "../lib/dayPlan";
import { isSetAside } from "../lib/snooze";
import type { MessageSummary } from "../types";
import { newRun, runQuestion, stopRun, type Progressing } from "./question";
import { composerReply, escapeHtml } from "./quote";
import type { AppState, Slice } from "./types";

interface TodayData {
  /** Recent mail from people to you that nothing has answered yet (Focused): your move. */
  yourMove: MessageSummary[];
  /** Sent mail with an outstanding follow-up reminder: their move. */
  theirMove: (MessageSummary & { waitDays: number; dueAt: number })[];
  /** Messages with a deadline today or overdue. */
  due: { id: number; subject: string; at: number }[];
  /** Snoozed mail coming back later today. */
  returning: MessageSummary[];
  /** Today's meetings that are not cancelled, from the shown calendars. */
  meetings: { id: number; title: string; at: number; end: number; video: string | null; location: string }[];
  guests: { name: string; address: string }[];
  unavailable: boolean;
  recent: MessageSummary[];
  linked: MessageSummary[];
  replies: MessageSummary[];
  covered: Record<string, string>;
  sentReplies: Record<string, number>;
  draftWarnings: Record<number, string>;
  asOf: number;
  reading: { newsletters: MessageSummary[]; notices: MessageSummary[] };
  pile: { newsletters: number; notices: number; aside: number };
  /** Everyone waiting, beyond the rows shown. */
  counts: { yourMove: number; theirMove: number };
}

export interface TodaySlice {
  suggestPriorities: (report: (patch: Partial<Progressing> | null) => void, briefing?: boolean) => () => void;
  replyInSession: (m: MessageSummary, text: string) => Promise<boolean>;
  todayError: boolean;
  today: TodayData | null;
  loadToday: () => Promise<void>;
  /** Show a message from the Today page in the mail. */
  openFromToday: (id: number, reply?: boolean) => Promise<void>;
  /** Show a meeting from the Today page in the calendar. */
  openEventFromToday: (id: number) => void;
}

const endOfToday = () => {
  const d = new Date();
  return Math.floor(new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1).getTime() / 1000);
};

// The engine caps pages at 500. Only load the full rows needed by the small working lists.
async function rows(folder: number, count: number, yours = false) {
  const page = (size: number, offset: number) => backend.listMessages(folder, yours ? true : null, size, offset, yours ? "your_move" : null);
  const items = await page(yours ? 4 : 500, 0);
  while (items.length < count) {
    const next = await page(500, items.length);
    if (!next.length) break;
    items.push(...next);
  }
  return [...new Map(items.map(m => [m.id, m])).values()];
}

async function newMail(since?: number) {
  const result: MessageSummary[] = [];
  if (!since) return result;
  for (;;) {
    const page = await backend.listMessages(-1, null, 500, result.length, null);
    result.push(...page);
    if (page.length < 500 || page[page.length - 1].date <= since) return result.filter(m => m.date > since);
  }
}

async function draftWarnings(get: () => AppState) {
  const warnings: Record<number, string> = {};
  for (const draft of get().drafts.filter(d => d.replyTo && !d.outboxId).slice(0, 5)) {
    const r = draft.replyTo!;
    const thread = await backend.threadMessages(r.id).catch(() => []);
    if (!thread.some(m => m.id === r.id && m.date === r.date && m.fromAddress === r.from && m.accountId === draft.accountId))
      warnings[draft.id] = "Thread unavailable. Check before sending.";
    else if (thread.some(m => m.date > r.date && m.accountId === draft.accountId))
      warnings[draft.id] = "Newer mail in this conversation. Check before sending.";
  }
  return warnings;
}

// A task can outlive its inbox row. Resolve using local summaries, checking the full
// identity before offering an old link, since SQLite may reuse a deleted message id.
async function linkedMail(plan: Plan, yours: MessageSummary[], sent: MessageSummary[], folders: AppState["folders"]) {
  const linked: MessageSummary[] = [], replies = new Map<number, MessageSummary>();
  const waiting = new Set(plan.review?.waiting ?? []);
  const keys = new Set([
    ...plan.tasks.flatMap(a => !a.done && a.source ? [a.source] : []),
    ...Object.keys(plan.actions).filter(k => plan.actions[k] === "Waiting" || plan.references?.[k] === dayKey(new Date())),
    ...waiting,
  ]);
  const covered: Record<string, string> = {}, sentReplies: Record<string, number> = {};
  const present = new Set([...yours, ...sent].map(sourceKey));
  const reminders = new Set(sent.map(sourceKey));
  const manual = new Set(Object.keys(plan.actions).filter(k => plan.actions[k] === "Waiting"));
  const active = new Set(plan.tasks.flatMap(a => !a.done && a.source ? [a.source] : []));
  for (const key of present) if (!manual.has(key) && !active.has(key) && !waiting.has(key)) keys.delete(key);
  for (const key of keys) {
    let id: number;
    try { id = JSON.parse(key)[1]; } catch { continue; }
    if (!Number.isSafeInteger(id)) continue;
    const thread = await backend.threadMessages(id).catch(() => []);
    const original = thread.find(m => sourceKey(m) === key);
    if (!original) continue;
    if (!present.has(key)) linked.push(original);
    const same = thread.filter(m => m.accountId === original.accountId);
    if (manual.has(key)) {
      const group = same.map(sourceKey);
      const primary = group.find(k => reminders.has(k)) ?? group.filter(k => manual.has(k)).sort()[0];
      if (primary && primary !== key) covered[key] = primary;
    }
    for (const m of same) {
      if (m.date > original.date && folders.some(f => f.id === m.folderId && f.accountId === m.accountId && f.role === "sent"))
        sentReplies[key] = Math.max(sentReplies[key] ?? 0, m.date);
    }
    if (waiting.has(key)) {
      for (const m of same) {
        if (m.date > Math.max(plan.review!.at, original.date) && m.fromAddress.toLowerCase() !== m.accountAddress.toLowerCase())
          replies.set(m.id, m);
      }
    }
  }
  return { linked, covered, sentReplies, replies: [...replies.values()] };
}

async function gather(get: () => AppState): Promise<TodayData> {
  const plan = readPlan(get().settings.today_plan);
  const asOf = Math.floor(Date.now() / 1000);
  const start = Math.floor(new Date().setHours(0, 0, 0, 0) / 1000);
  const end = endOfToday();
  const ids = (folder: number) => backend.listMessageIds(folder, null, null);
  const [events, yourIds, fired, tracked, later, news, notices, recent, warnings] = await Promise.all([
    backend.listEvents(start, end).catch(() => null),
    backend.listMessageIds(-1, true, "your_move"), ids(-10), ids(-16), ids(-3), ids(-14), ids(-15),
    newMail(plan.review?.at), draftWarnings(get),
  ]);
  const [yourMove, sent, snoozed, newsletters, updates] = await Promise.all([
    rows(-1, yourIds.length, true), rows(-16, tracked.length), rows(-3, later.length),
    backend.listMessages(-14, null, 5, 0, null), backend.listMessages(-15, null, 5, 0, null),
  ]);
  const theirMove = (await Promise.all(sent.map(async m => {
    const f = await backend.followUpOf(m.id);
    if (!f) return null;
    const dueAt = f.dueAt;
    return { ...m, dueAt, waitDays: Math.max(1, Math.round((dueAt - m.date) / 86400)) };
  }))).filter(m => m !== null);
  const dueIds = Object.entries(get().deadlines).filter(([, at]) => at < end);
  const due = await Promise.all(dueIds.map(async ([key, at]) => {
    const id = Number(key);
    const m = await backend.threadMessages(id).then(rows => rows.find(m => m.id === id)).catch(() => null);
    return { id, at, subject: m ? m.subject || "(No subject)" : "Message unavailable" };
  }));
  const meetings = (events ?? []).flatMap(e => e.startUtc !== null && e.startUtc >= start && e.startUtc < end && e.status !== "cancelled" && e.myResponse !== "declined"
    ? [{ id: e.id, title: e.title, at: e.startUtc, end: e.endUtc ?? e.startUtc, video: e.videoUrl, location: e.location }] : []).sort((a,b) => a.at - b.at);
  const next = meetings.find(e => e.end > asOf);
  const guests = next ? await backend.getEvent(next.id).then(e => e.attendees ?? []).catch(() => []) : [];
  return {
    ...await linkedMail(plan, yourMove, sent, get().folders),
    meetings, guests, asOf, recent, draftWarnings: warnings, unavailable: events === null,
    yourMove, theirMove: theirMove.sort((a,b) => a.dueAt - b.dueAt), due,
    returning: snoozed.filter(m => m.snoozedUntil !== null && !isSetAside(m.snoozedUntil) && m.snoozedUntil < end),
    reading: { newsletters, notices: updates },
    pile: { newsletters: news.length, notices: notices.length, aside: snoozed.filter(m => isSetAside(m.snoozedUntil)).length },
    counts: { yourMove: yourIds.length, theirMove: new Set([...tracked, ...fired]).size },
  };
}

export const createToday: Slice<TodaySlice> = (set, get) => {
  let request = 0;
  return {
    today: null, todayError: false,
    // A failed read says so, and keeps what the page showed.
    loadToday: async () => {
      const id = ++request;
      try {
        const today = await gather(get);
        if (id === request) set({ today, todayError: false });
      } catch (e) {
        if (id === request) {
          set({ todayError: true });
          get().showToast(errorText(e));
        }
      }
    },
    suggestPriorities: (report, briefing) => {
      const { settings } = get();
      if (!aiOn(settings, "ask")) return () => {};
      const run = newRun();
      // Start a fresh question. No chat history, task text, calendar or preparation notes.
      const since = readPlan(settings.today_plan).review?.at;
      const question = briefing ? `Give me a short daily mail briefing for ${dayKey(new Date())}. ` +
        (since ? `What changed since ${new Date(since * 1000).toISOString()}? ` : "What changed in the last day? ") +
        "Group new replies, outstanding requests and overdue commitments. Check later replies. " +
        "Cite the message for each fact, use only explicit deadlines and say when evidence is missing."
        : "Which messages in my recent inbox need my attention first today? " +
        "Rank up to three outstanding requests for a reply, review or decision. Check later replies for work already handled. " +
        "For each, cite the message, give one next step and explain why it matters now. " +
        "Only mention explicit deadlines. If nothing needs action, say so.";
      let pending = true;
      void runQuestion(get, run, { question, messageId: null, earlier: [] }, report).then(shown => {
        if (pending && !shown) report(null);
        pending = false;
      });
      return () => { if (pending) { pending = false; stopRun(get, run); } };
    },
    replyInSession: async (m, text) => {
      if (!text.trim() || get().draft) return false;
      try {
        const original = await backend.getMessage(m.id);
        const thread = await backend.threadMessages(m.id);
        if (sourceKey(original) !== sourceKey(m) || !thread.some(x => sourceKey(x) === sourceKey(m)) ||
            thread.some(x => x.date > m.date) || get().drafts.some(d => d.replyTo?.id === m.id)) {
          get().showToast("Check the conversation and saved drafts before replying.");
          return false;
        }
        const draft = composerReply(original, false, m.accountAddress);
        if (!draft.to || draft.to !== m.fromAddress && !draft.to.endsWith("<" + m.fromAddress + ">")) {
          get().showToast("Open the conversation to confirm the recipient.");
          return false;
        }
        draft.html = "<p>" + escapeHtml(text.trim()).replace(/\n/g, "<br>") + "</p>";
        const signature = get().signatureDefaults.find(d => d.accountId === m.accountId)?.replyId;
        await get().send(draft, get().signatures.find(x => x.id === signature));
        return true;
      } catch (e) {
        get().showToast(errorText(e));
        return false;
      }
    },
    openFromToday: async (id, reply) => {
      get().selectFolder(-1);
      if (get().settings.focused_inbox === "on") get().setTab("focused");
      await get().selectMessage(id);
      if (reply && get().detail?.id === id) get().openReply();
    },
    openEventFromToday: (id) => (get().setView("calendar"), get().selectEvent(id)),
  };
};
