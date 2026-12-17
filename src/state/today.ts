// The Today page: what needs you today, gathered from the views it summarises.
import { backend, errorText } from "../backend";
import { isSetAside } from "../lib/snooze";
import type { MessageSummary } from "../types";
import type { AppState, Slice } from "./types";

interface TodayData {
  /** Unread mail from people (Focused): your move. */
  yourMove: MessageSummary[];
  /** Sent mail past its follow-up reminder with no reply: their move. */
  theirMove: (MessageSummary & { waitDays: number })[];
  /** Messages with a deadline today or overdue. */
  due: { id: number; subject: string; at: number }[];
  /** Snoozed mail coming back later today. */
  returning: MessageSummary[];
  pile: { newsletters: number; notices: number; aside: number };
}

export interface TodaySlice {
  today: TodayData | null;
  loadToday: () => Promise<void>;
  /** Show a message from the Today page in the mail. */
  openFromToday: (id: number, reply?: boolean) => Promise<void>;
}

const endOfToday = () => {
  const d = new Date();
  return Math.floor(new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1).getTime() / 1000);
};

async function gather(get: () => AppState): Promise<TodayData> {
  const split = get().settings.focused_inbox === "on";
  const [yourMove, theirMove, snoozed, otherIds] = await Promise.all([
    backend.listMessages(-1, split ? true : null, 4, 0, "unread"),
    backend.listMessages(-10, null, 4, 0, null),
    backend.listMessages(-3, null, 200, 0, null),
    backend.listMessageIds(-1, split ? false : null, null),
  ]);
  const kinds = await backend.messageKinds(otherIds.slice(0, 500));
  const end = endOfToday();
  const dueIds = Object.entries(get().deadlines).filter(([, at]) => at < end).map(([id, at]) => ({ id: Number(id), at }));
  const due = (await Promise.all(dueIds.map(async (d) => ({ ...d, subject: (await backend.getMessage(d.id).catch(() => null))?.subject ?? "" })))).filter((d) => d.subject);
  return {
    yourMove: yourMove.filter((m) => m.focused !== false),
    theirMove: await Promise.all(theirMove.map(async (m) => {
      const f = await backend.followUpOf(m.id).catch(() => null);
      return { ...m, waitDays: f ? Math.max(1, Math.round((f.dueAt - m.date) / 86_400)) : 3 };
    })),
    due,
    returning: snoozed.filter((m) => m.snoozedUntil !== null && !isSetAside(m.snoozedUntil) && m.snoozedUntil < end),
    pile: { newsletters: kinds.filter((k) => k.kind === "newsletter").length, notices: kinds.filter((k) => k.kind === "notice").length, aside: snoozed.filter((m) => isSetAside(m.snoozedUntil)).length },
  };
}

export const createToday: Slice<TodaySlice> = (set, get) => ({
  today: null,
  // A failed read says so, and keeps what the page showed.
  loadToday: () => gather(get).then((today) => set({ today }), (e: unknown) => get().showToast(errorText(e))),
  openFromToday: async (id, reply) => {
    get().selectFolder(-1);
    await get().selectMessage(id);
    if (reply) get().openReply();
  },
});
