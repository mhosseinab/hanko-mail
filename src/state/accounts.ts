// Accounts, their folders and sync progress.
import { backend, errorText } from "../backend";
import type { Account, AccountUpdate, Draft, Folder, Label, Pop3Settings, Progress, StoredDraft } from "../types";
import { needsSignIn } from "../lib/signIn";
import type { Slice } from "./types";

/** Folder id that stands for the inboxes of every account together. */
export const ALL_INBOXES = -1;

type InboxState = { folders: Folder[]; kindCounts?: { newsletter: number; notice: number } | null; settings?: Record<string, string> };

/** Focused and Other together include every kind, even when it also has its own view. */
export function allInboxes({ folders, kindCounts, settings }: InboxState): Folder {
  const separate = settings?.focused_inbox !== "on" && settings?.kind_views !== "off";
  const total = folders.filter((f) => f.role === "inbox").reduce((n, f) => n + f.unread, 0);
  const unread = separate && kindCounts ? Math.max(0, total - kindCounts.newsletter - kindCounts.notice) : total;
  return { id: ALL_INBOXES, accountId: 0, name: "All inboxes", role: "inbox", favorite: true, unread };
}

/** The unified views across accounts (engine) and the outbox, by their folder ids. */
export const VIEWS: Record<number, { name: string; role: Folder["role"] }> = {
  [-2]: { name: "Flagged", role: "custom" },
  [-3]: { name: "Snoozed", role: "custom" },
  [-4]: { name: "Sent", role: "sent" },
  [-5]: { name: "Drafts", role: "drafts" },
  [-6]: { name: "Archive", role: "archive" },
  [-7]: { name: "Trash", role: "trash" },
  [-8]: { name: "Outbox", role: "custom" },
  [-9]: { name: "Priority", role: "custom" },
  [-10]: { name: "Follow up", role: "sent" },
  [-11]: { name: "Due", role: "custom" },
  [-12]: { name: "Screener", role: "inbox" },
  [-13]: { name: "Today", role: "custom" },
  [-14]: { name: "Newsletters", role: "custom" },
  [-15]: { name: "Notifications", role: "custom" },
};
export const OUTBOX = -8;

/** The folder being shown, which may be "All inboxes" or another unified view. */
export function currentFolder(s: InboxState & { folderId: number | null }): Folder | undefined {
  if (s.folderId === ALL_INBOXES) return allInboxes(s);
  const view = s.folderId === null ? undefined : VIEWS[s.folderId];
  if (view) return { id: s.folderId!, accountId: 0, name: view.name, role: view.role, favorite: true, unread: 0 };
  return s.folders.find((f) => f.id === s.folderId);
}

export interface AccountsSlice {
  accounts: Account[];
  folders: Folder[];
  /** Every label, in the order made. */
  labels: Label[];
  /** Make a label and put it on `messageIds` (the label picker's "Create label"). */
  createLabel: (name: string, messageIds: number[]) => Promise<void>;
  /** Save an account's changes. Resolves with the engine's message when it refuses, else null. */
  saveAccount: (id: number, update: AccountUpdate) => Promise<string | null>;
  removeAccount: (id: number) => Promise<void>;
  reorderAccounts: (ids: number[]) => Promise<void>;
  /** Save one of the account's names: "name" is the app's, "displayName" the one recipients see. */
  saveAccountName: (id: number, field: "name" | "displayName", value: string) => Promise<void>;
  /** Sign in again in the browser (Google, Microsoft). */
  reconnectAccount: (id: number) => Promise<void>;
  /** Latest sync status per account. */
  progress: Record<number, Progress>;
  /** Messages snoozed across accounts, for the navigation's count. */
  snoozedCount: number;
  /** Re-read accounts, folders, drafts and the current list after the mail engine reports a change. */
  refresh: () => Promise<void>;
  setProgress: (p: Progress) => void;
  toggleFavorite: (folder: Folder) => Promise<void>;
  markFolderRead: (folder: Folder) => Promise<void>;
  syncNow: () => void;
  /** When "Check for new mail" last ran (ms), for the "…" menu. */
  checkedAt: number | null;
  /** Ask one account to try again now, after a failed sync. */
  retryAccount: (id: number) => Promise<void>;
  /** A POP3 account's incoming server and delete-on-server choice; null for other accounts. */
  pop3Settings: (id: number) => Promise<Pop3Settings | null>;
  /** Choose whether deleting a POP3 message here also deletes it on the server. */
  setDeleteFromServer: (id: number, on: boolean) => Promise<boolean>;
}

export const selectAccounts = (s: AccountsSlice) => s.accounts;
export const selectFolders = (s: AccountsSlice) => s.folders;
export const selectProgress = (s: AccountsSlice) => s.progress;

function refreshAccounts(set: Parameters<Slice<AccountsSlice>>[0], get: Parameters<Slice<AccountsSlice>>[1]) {
  let latest = 0;
  return async () => {
    const request = ++latest;
    const [accounts, folders, saved, snoozed] = await Promise.all([backend.listAccounts(), backend.listFolders(), backend.listDrafts(), backend.listMessageIds(-3, null, null).catch(() => [])]);
    const labels = await backend.listLabels().catch(() => get().labels);
    const outbox = await backend.listOutbox().catch(() => get().outbox);
    if (request !== latest) return;
    const current = get().folderId;
    const kept = current !== null && current < 0 ? accounts.length > 0 : folders.some((f) => f.id === current);
    const folderId = kept ? current : accounts.length > 0 ? ALL_INBOXES : null;
    const drafts = saved.flatMap((d): StoredDraft[] => {
      try {
        return [{ ...(JSON.parse(d.content) as Draft), id: d.id, accountId: d.accountId, updatedAt: d.updatedAt }];
      } catch { return []; } // An unreadable draft must not break the list.
    });
    const sending = drafts.filter((d) => d.outboxId !== undefined);
    if (!backend.real) for (const gone of sending.filter((d) => !outbox.some((o) => o.id === d.outboxId))) void backend.deleteDraft(gone.id);
    set({ accounts, folders, folderId, drafts: drafts.filter((d) => d.outboxId === undefined), sending: sending.filter((d) => outbox.some((o) => o.id === d.outboxId)), outbox, labels, snoozedCount: snoozed.length });
    await get().reloadList(true);
  };
}

export const createAccounts: Slice<AccountsSlice> = (set, get) => ({
  accounts: [], folders: [], labels: [],
  progress: {},
  snoozedCount: 0,
  checkedAt: null,
  refresh: refreshAccounts(set, get),
  createLabel: async (name, messageIds) => {
    // A new label takes the next colour of the design's five, in turn.
    const colours = ["brand", "success", "warning", "ai", "danger"] as const;
    try {
      const label = await backend.createLabel(name, colours[get().labels.length % colours.length]);
      set((s) => ({ labels: [...s.labels, label] }));
      const shown = [...get().items, ...get().pinned];
      for (const id of messageIds) {
        const now = shown.find((m) => m.id === id)?.categories ?? get().detail?.categories ?? [];
        await get().setCategories(id, [...now.filter((c) => c !== label.name), label.name]);
      }
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
  saveAccount: async (id, update) => {
    try {
      const saved = await backend.updateAccount(id, update);
      set((s) => ({ accounts: s.accounts.map((a) => (a.id === id ? saved : a)) }));
      return null;
    } catch (e) {
      return errorText(e);
    }
  },
  removeAccount: async (id) => {
    set((s) => ({ removing: [...s.removing, id] }));
    try {
      await backend.removeAccount(id);
      set((s) => ({ progress: Object.fromEntries(Object.entries(s.progress).filter(([of]) => Number(of) !== id)) }));
      await get().refresh();
    } catch (e) {
      get().showToast(errorText(e));
    } finally {
      set((s) => ({ removing: s.removing.filter((r) => r !== id) }));
    }
  },
  reorderAccounts: async (ids) => {
    set((s) => ({ accounts: ids.map((id) => s.accounts.find((a) => a.id === id)!).filter(Boolean) }));
    await backend.reorderAccounts(ids).catch((e) => get().showToast(errorText(e)));
  },
  saveAccountName: async (id, field, value) => {
    try {
      await (field === "name" ? backend.renameAccount(id, value) : backend.setSenderName(id, value));
      await get().refresh();
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
  reconnectAccount: async (id) => {
    const account = get().accounts.find((a) => a.id === id);
    if (!account || get().removing.includes(id)) return;
    // The account may have been removed or replaced while the browser was open.
    const sameMailbox = (other: Account) => other.id === id && other.kind === account.kind && other.oauth === account.oauth
      && other.address?.toLowerCase() === account.address?.toLowerCase()
      && other.imap?.username.toLowerCase() === account.imap?.username.toLowerCase();
    const stillPresent = () => !get().removing.includes(id) && get().accounts.some(sameMailbox);
    const previous = get().progress[id];
    try {
      const provider = account.kind === "gmail" ? "google" : "microsoft";
      const signedIn = await backend.oauthSignIn(provider, account.address, account.displayName, `reconnect-${id}-${Date.now()}`, id);
      if (!stillPresent() || !sameMailbox(signedIn)) return;
      const { signInGeneration } = signedIn;
      // Sync may have already reported progress or a new error before the command returned.
      const current = get().progress[id];
      const superseded = signInGeneration !== undefined
        ? (current?.signInGeneration ?? -1) < signInGeneration
        : previous?.phase === "error" && current?.phase === "error"
          && (current === previous || needsSignIn(current.message));
      if (superseded) {
        get().setProgress({ accountId: id, phase: "folders", done: 0, total: 0, message: "", signInGeneration });
      }
      await get().refresh();
    } catch (e) {
      if (stillPresent()) get().showToast(errorText(e));
    }
  },
  setProgress: (p) => set((s) => {
    const generation = s.progress[p.accountId]?.signInGeneration;
    if (generation !== undefined && p.signInGeneration !== undefined && p.signInGeneration < generation) return s;
    // A local "Sync now" update must preserve the current sign-in generation.
    const next = generation !== undefined && p.signInGeneration === undefined ? { ...p, signInGeneration: generation } : p;
    return { progress: { ...s.progress, [p.accountId]: next } };
  }),

  toggleFavorite: async (folder) => {
    const favorite = !folder.favorite;
    set((s) => ({ folders: s.folders.map((f) => (f.id === folder.id ? { ...f, favorite } : f)) }));
    try {
      await backend.setFavorite(folder.id, favorite);
    } catch (e) {
      get().showToast(errorText(e));
      await get().refresh();
    }
  },

  markFolderRead: async (folder) => {
    try {
      // A view of one kind marks its own unread mail, not every inbox.
      if (folder.id === -14 || folder.id === -15) await backend.setFlagsMany(await backend.listMessageIds(folder.id, null, "unread"), { unread: false });
      else await backend.markFolderRead(folder.id);
      get().showToast(`Everything in ${folder.name} is marked as read.`);
      await get().refresh();
    } catch (e) {
      get().showToast(errorText(e));
    }
  },

  syncNow: () => {
    set({ checkedAt: Date.now() });
    void backend.syncNow().catch((e) => get().showToast(errorText(e)));
  },

  retryAccount: async (id) => {
    // Show that the attempt has started: a server that does not answer takes a while to say so.
    get().setProgress({ accountId: id, phase: "folders", done: 0, total: 0, message: "" });
    try {
      await backend.retryAccount(id);
    } catch (e) {
      get().showToast(errorText(e));
    }
  },

  pop3Settings: (id) => backend.pop3Settings(id).catch(() => null),

  setDeleteFromServer: async (id, on) => {
    try {
      await backend.setDeleteFromServer(id, on);
      return true;
    } catch (e) {
      get().showToast(errorText(e));
      return false;
    }
  },
});
