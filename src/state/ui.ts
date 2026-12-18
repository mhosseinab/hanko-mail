// What is on screen around the mail: dialogs, settings page, toasts, welcome, What's new; and start-up.
import type { AppInfo } from "../backend/api";
import { backend, errorText } from "../backend";
import { latestVersion, whatsNew, type WhatsNew } from "../lib/whatsNew";
import type { Account } from "../types";
import type { SettingsPage, Slice, Toast } from "./types";

const TOAST_MS = 7000;
/** The notices of the redesign: six seconds each, at most three, paused while pointed at. */
const NOTICE_MS = 6000;
const MAX_NOTICES = 3;
const noticeTimers = new Map<number, { timer?: ReturnType<typeof setTimeout>; left: number; since: number }>();
/** Sync reports changes in bursts; the list is re-read at most this often. */
export const REFRESH_DELAY_MS = 250;
let refreshTimer: ReturnType<typeof setTimeout> | undefined;
let toastTimer: ReturnType<typeof setTimeout> | undefined;
let toastId = 0;
let started = false;

export interface UiSlice {
  /** False until the first load of accounts and folders has finished. */
  ready: boolean;
  /** The computer says it has a network (the Offline state). */
  online: boolean;
  /** The window shows one pane at a time (below 700 wide). Set by the shell. */
  narrow: boolean;
  dialog: "add-account" | "settings" | null;
  /** Mail or the calendar: what the sidebar and the main area show. Mail when the app starts. */
  view: "mail" | "calendar";
  setView: (view: UiSlice["view"]) => void;
  /** The account being changed in the edit form, shown over Settings. */
  editingAccount: Account | null;
  /** True while the first-run welcome screens are showing. */
  welcome: boolean;
  /** The step the welcome screens open on, when it is not the first. */
  welcomeAt: "ai" | null;
  /** The message whose source is being inspected, if any. */
  sourceOf: number | null;
  settingsPage: SettingsPage;
  toast: Toast | null;
  /** The queue of notices on screen, oldest first. */
  toasts: Toast[];
  /** What changed, shown once after HankoMail was updated, until it is closed. */
  whatsNew: WhatsNew | null;
  /** The Ask Hanko column is open. */
  askOpen: boolean;
  /** The message picker that is open over the reading pane's toolbar. */
  /** The composer fills the window beside the folders (its maximise button). */
  composeMax: boolean;
  /** Ask Hanko takes the place of the reading pane (its maximise button). */
  askMax: boolean;
  toggleAskMax: () => void;
  toggleComposeMax: () => void;
  picker: "snooze" | "move" | "label" | "more" | "followup" | "deadline" | "sendto" | null;
  /** `ids`: the messages a row's menu opened the picker for (all of a folded row's); else the open or ticked ones. */
  setPicker: (picker: UiSlice["picker"], ids?: number[]) => void;
  pickerIds: number[] | null;
  toggleAsk: () => void;
  /** The window buttons of the header. */
  windowAction: (action: "minimise" | "maximise" | "close") => void;
  init: () => Promise<void>;
  /** Follow the engine's events: changed mail, sync progress, updates, failed sends. */
  listen: () => void;
  setDialog: (dialog: UiSlice["dialog"], page?: SettingsPage) => void;
  editAccount: (account: Account | null) => void;
  showSource: (id: number | null) => void;
  setWelcome: (on: boolean, at?: "ai") => void;
  showToast: (text: string, action?: Toast["action"], sendsAt?: number) => void;
  /** Without an id, the single old-style toast; with one, that notice. */
  dismissToast: (id?: number) => void;
  pauseToast: (id: number) => void;
  /** Runs the Undo of the newest notice that has one (ctrl-z). */
  undoLast: () => void;
  resumeToast: (id: number) => void;
  dismissWhatsNew: () => void;
  /** About · What's new: the changes of the running version, again. */
  showWhatsNew: () => Promise<void>;
  appInfo: () => Promise<AppInfo | null>;
  /** Check for a newer version now; the answer comes as a toast and as `update`. */
  checkUpdate: () => Promise<void>;
  installUpdate: () => Promise<void>;
}

export const selectToast = (s: UiSlice) => s.toast;
export const selectDialog = (s: UiSlice) => s.dialog;

export const createUi: Slice<UiSlice> = (set, get) => ({
  ready: false,
  narrow: false,
  online: typeof navigator === "undefined" ? true : navigator.onLine,
  dialog: null,
  view: "mail",
  setView: (view) => set({ view }),
  editingAccount: null,
  welcome: false,
  welcomeAt: null,
  sourceOf: null,
  settingsPage: "accounts",
  toast: null,
  toasts: [],
  whatsNew: null,
  askOpen: false,
  picker: null,
  pickerIds: null,
  composeMax: false,
  askMax: false,
  toggleAskMax: () => set((s) => ({ askMax: !s.askMax })),
  toggleComposeMax: () => set((s) => ({ composeMax: !s.composeMax })),
  setPicker: (picker, ids) => set({ picker, pickerIds: ids ?? null }),
  toggleAsk: () => set((s) => ({ askOpen: !s.askOpen })),
  windowAction: (action) => void backend.windowAction(action).catch((e) => console.error("window", e)),

  listen: () => {
    backend.onChanged(() => {
      clearTimeout(refreshTimer);
      refreshTimer = setTimeout(() => void get().refresh(), REFRESH_DELAY_MS);
    });
    backend.onSaving((saving) => set({ saving }));
    backend.onProgress((p) => get().setProgress(p));
    backend.onUpdate((update) => set({ update }));
    backend.onFilesProgress((filesProgress) => set({ filesProgress }));
    backend.onSuggestionsProgress((p) => get().setSuggestionsProgress(p));
    backend.onSendFailed((f) => {
      void get().loadOutbox();
      get().showToast(`Couldn’t send “${f.subject || "(no subject)"}”. It is kept in Outbox.`, { label: "Open Outbox", run: () => get().selectFolder(-8) });
    });
    backend.onNoticeOpened((id) => (get().setView("mail"), void get().openFromToday(id)));
    backend.onOutboxChanged(() => void get().loadOutbox());
    backend.onSentCopyFailed((f) => get().showToast(`"${f.subject || "(no subject)"}" was sent, but no copy could be saved in Sent. ${f.error}`));
  },

  init: async () => {
    if (started) return; // React's strict mode runs effects twice in development
    started = true;
    get().listen();
    window.addEventListener("online", () => (set({ online: true }), get().syncNow()));
    window.addEventListener("offline", () => set({ online: false }));
    void backend.updateStatus().then((update) => set({ update })).catch(() => {});
    void get().loadFilesProgress();
    const info = backend.appInfo().catch((e) => (console.error("app_info failed", e), null));
    void info.then((i) => i && set({ systemFont: { family: i.systemFont, light: i.systemFontLight } }));
    await Promise.all([get().refresh(), get().loadPreferences()]);
    // A first start (no account yet, welcome never finished) opens on the welcome screens.
    // In the browser preview, "?welcome" shows the welcome screens although the sample has accounts.
    const firstStart = (get().accounts.length === 0 && get().settings.onboarded !== "yes") || (!backend.real && location.search.includes("welcome"));
    set({ ready: true, welcome: firstStart });
    if (!firstStart) void get().restoreHanko();
    // An installation with accounts never sees the welcome screen. Record it as done: the usage count waits for that.
    if (!firstStart && get().settings.onboarded !== "yes") void get().setSetting("onboarded", "yes");
    // After an update, say what is new. The preview has no version: add ?whatsnew to see it.
    const version = (await info)?.version ?? (!backend.real && location.search.includes("whatsnew") ? latestVersion : null);
    if (version) {
      // The preview starts as if updated from 0.1.3, then remembers what it showed, as the app does.
      const seen = get().settings.seen_version ?? (backend.real ? null : "0.1.3");
      const news = whatsNew(version, seen, firstStart);
      if (news) set({ whatsNew: news });
      else if (seen !== version) void get().setSetting("seen_version", version);
    }
    // Two frames later the first list is on screen; the engine may be timing that.
    requestAnimationFrame(() => requestAnimationFrame(() => void backend.markReady().catch(() => undefined)));
  },

  setDialog: (dialog, page) => set((s) => ({ dialog, settingsPage: page ?? s.settingsPage })),
  editAccount: (editingAccount) => set({ editingAccount }),
  showSource: (sourceOf) => set({ sourceOf }),
  setWelcome: (welcome, at) => set({ welcome, welcomeAt: at ?? null, dialog: null }),

  showToast: (text, action, sendsAt) => {
    clearTimeout(toastTimer);
    toastId += 1;
    const toast = { id: toastId, text, action, sendsAt };
    const kept = get().toasts.slice(-(MAX_NOTICES - 1));
    for (const gone of get().toasts.filter((t) => !kept.includes(t))) clearTimeout(noticeTimers.get(gone.id)?.timer), noticeTimers.delete(gone.id);
    set({ toast, toasts: [...kept, toast] });
    noticeTimers.set(toastId, { left: NOTICE_MS, since: 0 });
    get().resumeToast(toastId);
    const delay = Number(get().settings.undo_seconds ?? "10") * 1000;
    toastTimer = setTimeout(() => set({ toast: null }), action ? Math.max(TOAST_MS, delay) : TOAST_MS);
  },

  dismissToast: (id) => {
    if (id === undefined) {
      clearTimeout(toastTimer);
      set({ toast: null });
      return;
    }
    clearTimeout(noticeTimers.get(id)?.timer);
    noticeTimers.delete(id);
    set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id), toast: s.toast?.id === id ? null : s.toast }));
  },

  undoLast: () => {
    const last = [...get().toasts].reverse().find((t) => t.action?.label.startsWith("Undo"));
    if (!last?.action) return;
    last.action.run();
    get().dismissToast(last.id);
  },

  pauseToast: (id) => {
    const t = noticeTimers.get(id);
    if (!t?.timer) return;
    clearTimeout(t.timer);
    noticeTimers.set(id, { left: t.left - (Date.now() - t.since), since: 0 });
  },

  resumeToast: (id) => {
    const t = noticeTimers.get(id);
    if (!t || t.timer) return;
    noticeTimers.set(id, { left: t.left, since: Date.now(), timer: setTimeout(() => get().dismissToast(id), Math.max(0, t.left)) });
  },

  showWhatsNew: async () => {
    const version = (await get().appInfo())?.version ?? (backend.real ? null : latestVersion);
    const news = version ? whatsNew(version, null, false) : null;
    if (news) set({ whatsNew: news });
    else get().showToast("No notes for this version.");
  },
  appInfo: () => backend.appInfo().catch(() => null),
  checkUpdate: async () => {
    try {
      const update = await backend.checkUpdate();
      set({ update });
      get().showToast(update ? `HankoMail ${update.version} is available.` : "This is the newest version.");
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
  installUpdate: async () => {
    try {
      await backend.installUpdate();
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
  dismissWhatsNew: () => {
    const news = get().whatsNew;
    set({ whatsNew: null });
    if (news) void get().setSetting("seen_version", news.version);
  },
});
