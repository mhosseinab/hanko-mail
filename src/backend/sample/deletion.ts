import type { Backend } from "../index";
import { folders, messages } from "./data";
import { find } from "./state";

const permanent = (folder: number) => folders.some(f => f.id === folder && f.role === "trash");

export const messageMetadata: Backend["messageMetadata"] = async (ids, sender) => {
  const m = sender === undefined ? undefined : find(sender);
  const selected = new Set(ids);
  return messages.filter(x => m ? x.folderId === m.folderId && x.fromAddress === m.fromAddress : selected.has(x.id))
    .map(x => [x.id, x.folderId, permanent(x.folderId), x.categories]);
};

export function checkDeletion(targets: [number, number, boolean][]) {
  for (const [id, folder, irreversible] of targets) {
    if (find(id)?.folderId !== folder || permanent(folder) !== irreversible) throw new Error("The message moved. Review the selection again.");
  }
}
