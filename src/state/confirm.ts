// Asking before acting on many messages at once: how many, and what happens to them.
import { currentFolder } from "./accounts";
import type { MoveTarget } from "../types";
import { plural, type Slice } from "./types";

interface Confirming {
  title: string;
  detail: string;
  /** The label of the button that goes ahead. */
  action: string;
  run: () => void;
}

export interface ConfirmSlice {
  /** The question on screen, if any. */
  confirming: Confirming | null;
  answerConfirm: (yes: boolean) => void;
  /** Delete these messages; several only once the question is agreed to. */
  deleteAsking: (ids: number[]) => Promise<void>;
  /** Delete all of a sender's mail (from the open message) once agreed to. */
  sweepAsking: (id: number) => Promise<void>;
  /** Delete all of a sender group's mail once agreed to. */
  groupDeleteAsking: (key: string) => Promise<void>;
  /** Archive or move these messages; several only once the question is agreed to. */
  moveAsking: (ids: number[], target: MoveTarget) => Promise<void>;
  /** Archive a sender group's mail, or mark it read, once agreed to. */
  groupAsking: (key: string, action: "read" | "archive") => Promise<void>;
}

export const createConfirm: Slice<ConfirmSlice> = (set, get) => {
  const where = () => (currentFolder(get())?.role === "trash" ? "They are deleted for good: this cannot be undone." : "They go to Trash, and Undo brings them back right after.");
  const ask = (n: number, title: string, run: () => void) =>
    set({ confirming: { title, detail: where(), action: `Delete ${plural(n, "message")}`, run } });
  const back = "Undo brings them back right after.";
  const folderName = (target: MoveTarget) => ("folderId" in target ? get().folders.find((f) => f.id === target.folderId)?.name : undefined);
  return {
    confirming: null,
    answerConfirm: (yes) => {
      const c = get().confirming;
      set({ confirming: null });
      if (yes) c?.run();
    },
    deleteAsking: async (ids) => {
      const run = () => void get().deleteMessages(ids);
      if (ids.length > 1) ask(ids.length, `Delete ${plural(ids.length, "message")}?`, run);
      else run();
    },
    sweepAsking: async (id) => {
      const m = get().visibleMessages().find((x) => x.id === id) ?? get().detail;
      const n = m ? get().visibleMessages().filter((x) => x.fromAddress === m.fromAddress).length : 0;
      ask(Math.max(1, n), `Delete ${plural(Math.max(1, n), "message")} from ${m?.fromName || m?.fromAddress || "this sender"}?`, () => void get().sweep(id));
    },
    groupDeleteAsking: async (key) => {
      const ids = await get().groupIds(key);
      ask(ids.length, `Delete ${plural(ids.length, "message")} from this sender?`, () => void get().deleteMessages(ids));
    },
    moveAsking: async (ids, target) => {
      const run = () => void get().moveMessages(ids, target);
      if (ids.length < 2) return run();
      const n = plural(ids.length, "message");
      const name = folderName(target);
      const [title, action] = "role" in target && target.role === "archive" ? [`Archive ${n}?`, `Archive ${n}`] : [`Move ${n}${name ? ` to ${name}` : ""}?`, `Move ${n}`];
      set({ confirming: { title, detail: back, action, run } });
    },
    groupAsking: async (key, action) => {
      const ids = await get().groupIds(key, action === "read" ? "unread" : undefined);
      const n = plural(ids.length, "message");
      const run = () => void get().actOnGroup(key, action);
      if (action === "archive") set({ confirming: { title: `Archive ${n} from this sender?`, detail: back, action: `Archive ${n}`, run } });
      else set({ confirming: { title: `Mark ${n} from this sender as read?`, detail: "You can mark them unread again later.", action: `Mark ${ids.length} as read`, run } });
    },
  };
};
