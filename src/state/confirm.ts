// Asking before acting on many messages at once: how many, and what happens to them.
import { backend, errorText } from "../backend";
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
  const prepare = async (ids: number[], sender?: number, group = false) => {
    const s = get();
    const rows = [...s.items, ...s.pinned, ...(s.detail ? [s.detail] : [])];
    const m = rows.find(x => x.id === sender);
    try {
      // The desktop resolves the complete physical folder, even beyond the loaded page.
      const targets: [number,number,boolean][] = backend.real
        ? (await backend.messageMetadata(ids, sender)).map(([id,f,p]) => [id,f,p])
        : (m ? [...new Set(rows.filter(x => x.folderId === m.folderId && x.fromAddress === m.fromAddress).map(x => x.id))] : ids)
          .map(id => {
            const folder = rows.find(x => x.id === id)?.folderId ?? s.folderId!;
            return [id, folder, s.folders.some(f => f.id === folder && f.role === "trash") || (!s.query && currentFolder(s)?.role === "trash")];
          });
      const n = targets.length;
      if (!n) return;
      const permanent = targets.filter(t => t[2]).length;
      const confirmed = targets.map(t => t[0]);
      const run = () => !backend.real && !permanent && !sender
        ? void get().deleteMessages(confirmed)
        : void get().deleteMessages(confirmed, targets, sender);
      if (n === 1 && !permanent && !sender && !group) return run();
      const count = plural(n, "message");
      const from = m ? " from " + (m.fromName || m.fromAddress) : group ? " from this sender" : "";
      const detail = permanent ? `${plural(permanent,"message")} will be deleted for good. This cannot be undone.` +
        (n > permanent ? ` The other ${n-permanent} will go to Trash.` : "") : "They go to Trash.";
      set({ confirming: { title: `Delete ${count}${from}?`, detail, action: "Delete " + count, run } });
    } catch (e) { get().showToast(errorText(e)); }
  };
  const back = "Undo brings them back right after.";
  const folderName = (target: MoveTarget) => ("folderId" in target ? get().folders.find((f) => f.id === target.folderId)?.name : undefined);
  return {
    confirming: null,
    answerConfirm: (yes) => {
      const c = get().confirming;
      set({ confirming: null });
      if (yes) c?.run();
    },
    deleteAsking: ids => prepare(ids),
    sweepAsking: id => prepare([id],id),
    groupDeleteAsking: async key => {
      const ids = await get().groupIds(key);
      if (ids.length) await prepare(ids, undefined, true);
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
      if (!ids.length) return;
      const n = plural(ids.length, "message");
      const run = () => void (action === "archive" ? get().moveMessages(ids, { role: "archive" }) : get().markMany(ids, false));
      if (action === "archive") set({ confirming: { title: `Archive ${n} from this sender?`, detail: back, action: `Archive ${n}`, run } });
      else set({ confirming: { title: `Mark ${n} from this sender as read?`, detail: "You can mark them unread again later.", action: `Mark ${ids.length} as read`, run } });
    },
  };
};
