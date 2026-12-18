import { backend } from "../backend";
import { readPlan } from "../lib/dayPlan";
import { isSetAside } from "../lib/snooze";
import type { MessageSummary } from "../types";
import type { AppState } from "./types";
import type { TodayData } from "./today";
import { inBatches, linkedMail, localMail } from "./todayMail";

type Thread = typeof backend.threadMessages;

// Read small views to the end without first asking for every id in the view.
async function rows(folder: number, yours = false) {
  const page = (size: number, offset: number) => backend.listMessages(folder, yours ? true : null, size, offset, yours ? "your_move" : null);
  const limit = yours ? 4 : 500;
  const items = await page(limit, 0);
  if (items.length === limit) {
    for (;;) {
      const next = await page(500, items.length);
      items.push(...next);
      if (next.length < 500) break;
    }
  }
  return [...new Map(items.map(m => [m.id, m])).values()];
}

async function draftWarnings(drafts: AppState["drafts"], threadFor: Thread) {
  const draftWarnings: Record<number, string> = {};
  await Promise.all(drafts.filter(d => d.replyTo && !d.outboxId).slice(0, 5).map(async draft => {
    const r = draft.replyTo!;
    const thread = await threadFor(r.id);
    if (!thread.some(m => m.id === r.id && m.date === r.date && m.fromAddress === r.from && m.accountId === draft.accountId))
      draftWarnings[draft.id] = "Thread unavailable. Check before sending.";
    else if (thread.some(m => m.date > r.date && m.accountId === draft.accountId))
      draftWarnings[draft.id] = "Newer mail in this conversation. Check before sending.";
  }));
  return draftWarnings;
}

async function calendar(start: number, end: number, asOf: number) {
  const [events, calendars] = await Promise.all([
    backend.listEvents(start, end).catch(() => null), backend.listCalendars().catch(() => []),
  ]);
  const meetings = (events ?? []).flatMap(e => e.startUtc !== null && e.startUtc >= start && e.startUtc < end && e.status !== "cancelled" && e.myResponse !== "declined"
    ? [{ accountId: calendars.find(c => c.id === e.calendarId)?.accountId, id: e.id, title: e.title, at: e.startUtc, end: e.endUtc ?? e.startUtc, video: e.videoUrl, location: e.location }] : []).sort((a,b) => a.at - b.at);
  const busy = (events ?? []).flatMap(e => {
    if (e.busy === false || e.status === "cancelled" || e.myResponse === "declined") return [];
    return [{ at: e.startUtc ?? start, end: e.endUtc ?? end }];
  });
  const next = meetings.find(e => e.end > asOf);
  const guests = next ? await backend.getEvent(next.id).then(e => e.attendees ?? []).catch(() => []) : [];
  return { meetings, busy, guests, unavailable: events === null };
}

async function agenda(dates: AppState["deadlines"], end: number, threadFor: Thread, later: Promise<MessageSummary[]>) {
  const followingMonday = new Date(end * 1000);
  followingMonday.setDate(followingMonday.getDate() + 13 - (new Date().getDay() + 6) % 7);
  const dueIds = Object.entries(dates).filter(([, at]) => at < followingMonday.getTime() / 1000);
  const [snoozed, deadlines] = await Promise.all([later, inBatches(dueIds, async ([key, at]) => {
    const id = Number(key);
    const m = (await threadFor(id)).find(m => m.id === id);
    return { id, at, accountId: m?.accountId, subject: m ? m.subject || "(No subject)" : "Message unavailable" };
  })]);
  return {
    deadlines, due: deadlines.filter(d => d.at < end),
    returning: snoozed.filter(m => m.snoozedUntil !== null && !isSetAside(m.snoozedUntil) && m.snoozedUntil < end),
  };
}

async function moves(state: AppState, plan: ReturnType<typeof readPlan>, threadFor: Thread) {
  const [yourIds, fired, yourMove, sent] = await Promise.all([
    backend.listMessageIds(-1, true, "your_move"), backend.listMessageIds(-10, null, null), rows(-1, true), rows(-16),
  ]);
  const [linked, tracked] = await Promise.all([
    linkedMail(plan, yourMove, sent, state.folders, threadFor),
    inBatches(sent, async m => {
      const f = await backend.followUpOf(m.id);
      if (!f) return null;
      return { ...m, dueAt: f.dueAt, waitDays: Math.max(1, Math.round((f.dueAt - m.date) / 86400)) };
    }),
  ]);
  return { ...linked, yourMove, theirMove: tracked.filter(m => m !== null).sort((a,b) => a.dueAt - b.dueAt),
    counts: { yourMove: yourIds.length, theirMove: new Set([...sent.map(m => m.id), ...fired]).size } };
}

async function preview(folder: number) {
  const items = await backend.listMessages(folder, null, 5, 0, null);
  const count = items.length < 5 ? items.length : (await backend.listMessageIds(folder, null, null)).length;
  return { items, count };
}

async function reading(later: Promise<MessageSummary[]>) {
  const [news, notices, snoozed] = await Promise.all([preview(-14), preview(-15), later]);
  return {
    reading: { newsletters: news.items, notices: notices.items },
    pile: { newsletters: news.count, notices: notices.count, aside: snoozed.filter(m => isSetAside(m.snoozedUntil)).length },
  };
}

export function sections(state: AppState, asOf: number) {
  const plan = readPlan(state.settings.today_plan);
  const now = new Date(asOf * 1000);
  const start = new Date(now).setHours(0, 0, 0, 0) / 1000;
  const end = new Date(now).setHours(24, 0, 0, 0) / 1000;
  // A deadline, reply draft and task can all reference the same conversation.
  const threads = new Map<number, Promise<MessageSummary[]>>();
  const threadFor = (id: number) => {
    if (!threads.has(id)) threads.set(id, backend.threadMessages(id).catch(() => []));
    return threads.get(id)!;
  };
  const events = calendar(start, end, asOf);
  const later = rows(-3);
  const line = agenda(state.deadlines, end, threadFor, later);
  return {
    calendar: events, agenda: line, moves: moves(state, plan, threadFor),
    mail: localMail(state.folders, plan.review?.at),
    drafts: draftWarnings(state.drafts, threadFor).then(draftWarnings => ({ draftWarnings })),
    reading: reading(later),
  };
}

export type Section = keyof ReturnType<typeof sections>;

export function emptyToday(asOf: number): TodayData {
  return {
    asOf, meetings: [], busy: [], guests: [], unavailable: false, due: [], deadlines: [], returning: [],
    yourMove: [], theirMove: [], counts: { yourMove: 0, theirMove: 0 }, covered: {}, linked: [], incoming: {},
    replies: [], sentReplies: {}, draftWarnings: {}, local: [], sentKeys: [], recent: [], partial: false,
    reading: { newsletters: [], notices: [] }, pile: { newsletters: 0, notices: 0, aside: 0 },
  };
}
