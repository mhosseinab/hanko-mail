// The Today page: what needs you today, gathered from the views it summarises.
import { emptyToday, sections, type Section } from "./todayData";
import { aiOn } from "../lib/ai";
import { backend, errorText } from "../backend";
import { dayKey, readPlan, sourceKey } from "../lib/dayPlan";
import type { MessageSummary } from "../types";
import { newRun, runQuestion, stopRun, type Progressing } from "./question";
import { composerReply, escapeHtml } from "./quote";
import type { AppState, Slice } from "./types";

export interface TodayData {
  local: MessageSummary[];
  sentKeys: string[];
  partial: boolean;
  incoming: Record<string, number>;
  busy: { at: number; end: number }[];
  deadlines: { id: number; at: number; subject: string; accountId?: number }[];
  /** Recent mail from people to you that nothing has answered yet (Focused): your move. */
  yourMove: MessageSummary[];
  /** Sent mail with an outstanding follow-up reminder: their move. */
  theirMove: (MessageSummary & { waitDays: number; dueAt: number })[];
  /** Messages with a deadline today or overdue. */
  due: { id: number; subject: string; at: number }[];
  /** Snoozed mail coming back later today. */
  returning: MessageSummary[];
  /** Today's meetings that are not cancelled, from the shown calendars. */
  meetings: { accountId?: number; id: number; title: string; at: number; end: number; video: string | null; location: string }[];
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
  packFiles: (m: MessageSummary) => Promise<{ source: string; index: number; name: string }[]>;
  suggestPriorities: (report: (patch: Partial<Progressing> | null) => void, briefing?: boolean | "week" | "discover") => () => void;
  replyInSession: (m: MessageSummary, text: string) => Promise<boolean>;
  todayError: boolean;
  todayLoading: boolean;
  todayReady: Section[];
  today: TodayData | null;
  loadToday: () => Promise<void>;
  /** Show a message from the Today page in the mail. */
  openFromToday: (id: number, reply?: boolean) => Promise<void>;
  /** Show a meeting from the Today page in the calendar. */
  openEventFromToday: (id: number) => void;
}

export const createToday: Slice<TodaySlice> = (set, get) => {
  let active: { input: AppState; day: string; done: Promise<void> } | undefined;

  const gather = async (input: AppState) => {
    const data = emptyToday(Math.floor(Date.now() / 1000));
    const jobs = sections(input, data.asOf);
    const names = Object.keys(jobs) as Section[];
    const ready: Section[] = [];
    // Fill an empty page incrementally. A refresh keeps the last complete
    // snapshot together, including its review timestamp, until it succeeds.
    const preview = input.todayReady.length < names.length;
    const errors: unknown[] = [];
    await Promise.all(names.map(async name => {
      try {
        const part = await jobs[name];
        Object.assign(data, part);
        ready.push(name);
        if (preview && active?.input === input && ready.length < names.length)
          set({ today: { ...data }, todayReady: [...ready] });
      } catch (error) {
        errors.push(error);
      }
    }));
    if (active?.input !== input) return;
    active = undefined;
    if (errors.length) {
      set({ todayError: true, todayLoading: false });
      get().showToast(errorText(errors[0]));
    } else set({ today: data, todayReady: names, todayLoading: false, todayError: false });
  };

  return {
    today: null, todayError: false, todayLoading: false, todayReady: [],
    loadToday: () => {
      const input = get();
      const day = dayKey(new Date());
      const previous = active?.input;
      if (active && previous && active.day === day && previous.settings.today_plan === input.settings.today_plan &&
        previous.drafts === input.drafts && previous.deadlines === input.deadlines && previous.folders === input.folders &&
        previous.followUp === input.followUp)
        return active.done;
      const done = gather(input);
      active = { input, day, done };
      set({ todayLoading: true, todayError: false });
      return done;
    },
    packFiles: async m => {
      const detail = await backend.getMessage(m.id).catch(() => null);
      if (!detail?.attachments.length || sourceKey(detail) !== sourceKey(m)) {
        get().showToast("Documents unavailable.");
        return [];
      }
      return detail.attachments.map(({ name }, index) => ({ name, index, source: sourceKey(m) }));
    },
    suggestPriorities: (report, briefing) => {
      const { settings } = get();
      if (!aiOn(settings, "ask")) return () => {};
      const run = newRun();
      // Start a fresh question. No chat history, task text, calendar or preparation notes.
      const since = readPlan(settings.today_plan).review?.at;
      const question = briefing === "discover"
        ? "Find explicit promises in my recent sent mail and urgent automated notices and deadlines in this week's inbox. For each, cite the source, quote the evidence and suggest an action. Check for later replies. Do not infer missing dates."
        : briefing === "week"
        ? "Prepare a weekly mail review of the past seven days. Cite the messages for commitments I made, outstanding requests, overdue deadlines and replies that changed next steps. Separate confirmed facts from suggestions."
        : briefing ? `Give me a short daily mail briefing for ${dayKey(new Date())}. ` +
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
