// Acting on mail: flags, moves with undo, labels, snooze, senders. Optimistic: the list
// changes at once, and a refresh puts it back when the engine refuses.
import { isSetAside } from "../lib/snooze";
import { backend, errorText } from "../backend";
import type { Flags, MessageDetail, MessageSummary, MoveTarget } from "../types";
import { load } from "./cache";
import { plural, type Slice } from "./types";

/** With "After a few seconds", how long a message stays open before it counts as read. */
export const MARK_READ_DELAY_MS = 3000;

export interface MailActions {
  setFlags: (id: number, flags: Flags) => Promise<void>;
  /** Mark a message that was opened as read, when the setting says so; after the delay only if it is still open. */
  markOpened: (m: MessageDetail, stillOpen: () => boolean) => Promise<void>;
  /** An earlier message of the open conversation, opened under the newest one: the message, or why it cannot be read. */
  readEarlier: (id: number, stillOpen: () => boolean) => Promise<MessageDetail | string>;
  /** Open an attached file (by its position in the message) in the program the computer uses for it. */
  openAttachment: (id: number, index: number, name: string) => Promise<void>;
  /** Save an attached file where the reader chooses. */
  saveAttachment: (id: number, index: number, name: string) => Promise<void>;
  moveMessages: (ids: number[], target: MoveTarget) => Promise<void>;
  deleteMessages: (ids: number[], targets?: [number,number,boolean][], sender?: number) => Promise<void>;
  /** Mark many messages unread (or read) in one call, with Undo. */
  markMany: (ids: number[], unread: boolean) => Promise<void>;
  /** The message as it arrived, from the server. */
  messageSource: (id: number) => Promise<string>;
  setCategories: (id: number, categories: string[]) => Promise<void>;
  /** Add a label to messages (rows dropped on it), with Undo. */
  addLabel: (ids: number[], label: string) => Promise<void>;
  /** Snooze one message or several (one toast, one Undo for all), or end a snooze with null. */
  snooze: (ids: number | number[], until: number | null) => Promise<void>;
  /** End the snooze (or set aside) of these messages now: they return to their folders. */
  wake: (ids: number[]) => Promise<void>;
  setSenderFocus: (id: number, focused: boolean) => Promise<void>;
  /** Send this sender's mail (or their whole domain's) to Junk from now on. */
  blockSender: (id: number, wholeDomain: boolean) => Promise<void>;
  /** Ask the sender of the open mailing to stop writing, or of this message (the sender group, frame 7b). */
  unsubscribe: (m?: Pick<MessageSummary, "id" | "fromName">) => Promise<void>;
  /** Take messages out of the list on screen, opening the one that followed them. */
  leaveMessages: (ids: number[]) => void;
}

export const createMailActions: Slice<MailActions> = (set, get) => {
  /** Run a move-like action, then offer Undo. */
  async function moved(ids: number[], what: string, run: () => Promise<number[]>) {
    if (ids.length === 0) return;
    get().leaveMessages(ids);
    try {
      const ops = await run();
      const undo = ops.length
        ? {
            label: "Undo",
            run: () =>
              void backend.undoMoves(ops).then((n) => {
                get().showToast(n === ops.length ? "Undone" : "Too late to undo: the change has already reached the mail server.");
                void get().refresh();
              }),
          }
        : undefined;
      get().showToast(`${plural(ids.length, "message")} ${what}`, undo);
    } catch (e) {
      get().showToast(errorText(e));
      await get().refresh();
    }
  }

  return {
    leaveMessages: (ids) => {
      const { messageId } = get();
      const order = get().visibleMessages();
      set((s) => ({ selected: s.selected.filter((id) => !ids.includes(id)), items: s.items.filter((m) => !ids.includes(m.id)), pinned: s.pinned.filter((m) => !ids.includes(m.id)) }));
      if (messageId === null || !ids.includes(messageId)) return;
      const from = order.findIndex((m) => m.id === messageId);
      const next = order.slice(from + 1).find((m) => !ids.includes(m.id)) ?? order.slice(0, from).reverse().find((m) => !ids.includes(m.id));
      if (next) void get().selectMessage(next.id);
      else {
        set({ messageId: null });
        get().clearDetail();
      }
    },

    setFlags: async (id, flags) => {
      get().patchMessage(id, flags); // show the change at once; the engine confirms with a refresh
      try {
        await backend.setFlags(id, flags);
      } catch (e) {
        console.error("set_flags failed", e);
        await get().refresh();
      }
    },

    markOpened: async (m, stillOpen) => {
      if (!m.unread) return;
      const read = () => get().setFlags(m.id, { unread: false });
      const when = get().settings.mark_read ?? "open";
      if (when === "open") await read();
      if (when === "delay") setTimeout(() => void (stillOpen() && read()), MARK_READ_DELAY_MS);
    },

    readEarlier: async (id, stillOpen) => {
      try {
        const { detail } = await load(id);
        if (stillOpen()) void get().markOpened(detail, stillOpen);
        return detail;
      } catch (e) {
        return errorText(e);
      }
    },

    openAttachment: async (id, index, name) => {
      try {
        await backend.openAttachment(id, index, name);
      } catch (e) {
        get().showToast(errorText(e));
      }
    },

    saveAttachment: async (id, index, name) => {
      try {
        if (await backend.saveAttachment(id, index, name)) get().showToast(`${name} was saved.`);
      } catch (e) {
        get().showToast(errorText(e));
      }
    },

    moveMessages: (ids, target) => moved(ids, "role" in target && target.role === "archive" ? "archived" : "moved", () => backend.moveMessages(ids, target)),
    deleteMessages: (ids, targets, sender) => backend.real && !targets ? get().deleteAsking(ids) : moved(ids, "deleted", async () => {
      if (sender !== undefined) {
        const current = new Set(await backend.sweep(sender));
        if (ids.some(id => !current.has(id))) throw new Error("The selection changed. Review it again.");
      }
      return backend.real || targets?.some(t => t[2]) ? backend.deleteMessages(ids,targets) : backend.deleteMessages(ids);
    }),
    markMany: async (ids, unread) => {
      if (ids.length === 0) return;
      const shown = [...get().items, ...get().pinned];
      const before = ids.map((id) => [id, shown.find((m) => m.id === id)?.unread ?? !unread] as const);
      for (const id of ids) get().patchMessage(id, { unread });
      try {
        await backend.setFlagsMany(ids, { unread });
        const restore = async () => {
          for (const value of [true, false]) {
            const back = before.filter(([, u]) => u === value).map(([id]) => id);
            if (back.length) await backend.setFlagsMany(back, { unread: value });
          }
          for (const [id, u] of before) get().patchMessage(id, { unread: u });
          get().showToast("Undone");
        };
        get().showToast(`${plural(ids.length, "message")} marked as ${unread ? "unread" : "read"}`, { label: "Undo", run: () => void restore() });
      } catch (e) {
        get().showToast(errorText(e));
        await get().refresh();
      }
    },

    messageSource: (id) => backend.messageSource(id),

    addLabel: async (ids, label) => {
      const shown = new Map([...get().items, ...get().pinned].map(m => [m.id, m.categories]));
      const missing = ids.filter(id => !shown.has(id));
      if (missing.length) for (const [id,,,cats] of await backend.messageMetadata(missing)) shown.set(id,cats);
      const before = ids.filter(id => shown.has(id)).map(id => [id,shown.get(id)!] as const);
      for (const [id, cats] of before) if (!cats.includes(label)) await get().setCategories(id, [...cats, label]);
      get().showToast(`Labelled ${plural(ids.length, "message")} ${label}`, {
        label: "Undo",
        run: () => void Promise.all(before.map(([id, cats]) => get().setCategories(id, [...cats]))),
      });
    },
    setCategories: async (id, categories) => {
      get().patchMessage(id, { categories });
      await backend.setCategories(id, categories);
    },

    snooze: async (ids, until) => {
      const list = Array.isArray(ids) ? ids : [ids];
      if (list.length === 0) return;
      const shown = [...get().items, ...get().pinned, ...(get().detail ? [get().detail!] : [])];
      const before = list.map((id) => [id, shown.find((m) => m.id === id)?.snoozedUntil ?? null] as const);
      await Promise.all(list.map((id) => backend.snooze(id, until)));
      if (until === null) return;
      // In Snoozed the message stays, under its new time; elsewhere it leaves the list.
      if (get().folderId === -3) for (const id of list) get().patchMessage(id, { snoozedUntil: until });
      else get().leaveMessages(list);
      const one = list.length === 1;
      const text = isSetAside(until)
        ? one ? "Set aside. It waits in Snoozed until you bring it back." : `${list.length} messages set aside. They wait in Snoozed until you bring them back.`
        : one ? "Snoozed. It returns to the top of the folder, unread." : `${list.length} messages snoozed. They return to the top of the folder, unread.`;
      // Undo gives each message back the snooze it had, or wakes it.
      const undo = async () => {
        await Promise.all(before.filter(([, was]) => was !== null).map(([id, was]) => backend.snooze(id, was)));
        await get().wake(before.filter(([, was]) => was === null).map(([id]) => id));
      };
      get().showToast(text, { label: "Undo", run: () => void undo() });
    },

    wake: async (ids) => {
      await Promise.all(ids.map((id) => backend.snooze(id, null)));
      if (get().folderId === -3) get().leaveMessages(ids);
      await get().refresh();
    },

    blockSender: async (id, wholeDomain) => {
      const m = get().items.find((x) => x.id === id) ?? get().detail;
      if (!m) return;
      const domain = m.fromAddress.split("@").pop() ?? "";
      const who = wholeDomain ? `everyone at ${domain}` : m.fromAddress;
      // Their mail in the list on screen leaves at once; the engine moves the rest.
      const hostOf = (x: MessageSummary) => (x.fromAddress.split("@").pop() ?? "").toLowerCase();
      const covered = (x: MessageSummary) =>
        wholeDomain ? hostOf(x) === domain.toLowerCase() || hostOf(x).endsWith(`.${domain.toLowerCase()}`) : x.fromAddress.toLowerCase() === m.fromAddress.toLowerCase();
      const inInbox = get().folders.find((f) => f.id === m.folderId)?.role === "inbox";
      if (inInbox) get().leaveMessages(get().visibleMessages().filter(covered).map((x) => x.id));
      try {
        const ops = await backend.blockSender(id, wholeDomain);
        await get().loadPreferences();
        await get().refresh();
        const undo = ops.length ? { label: "Undo move", run: () => void backend.undoMoves(ops).then(() => get().refresh()) } : undefined;
        get().showToast(`Blocked ${who}. Their mail now goes to Junk. Unblock in Settings, Privacy.`, undo);
      } catch (e) {
        get().showToast(errorText(e));
        await get().refresh();
      }
    },

    setSenderFocus: async (id, focused) => {
      await backend.setSenderFocus(id, focused);
      get().showToast(`Mail from this sender now goes to ${focused ? "Focused" : "Other"}.`);
      await get().refresh();
    },

    unsubscribe: async (given) => {
      const m = given ?? get().detail;
      if (!m) return;
      try {
        const done = await backend.unsubscribe(m.id);
        get().showToast(
          done === "posted"
            ? `Unsubscribe request sent to ${m.fromName}.`
            : done === "mailed"
              ? `An unsubscribe message is on its way to ${m.fromName}.`
              : "The sender's unsubscribe page is open in your browser.",
        );
      } catch (e) {
        get().showToast(errorText(e));
      }
    },
  };
};
