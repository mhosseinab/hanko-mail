import { backend } from "../backend";
import type { AppState } from "./types";

export async function patchLabel(get: () => AppState, id: number, label: string, add: boolean) {
  if (backend.patchLabel) {
    const categories = await backend.patchLabel(id, label, add);
    if (!categories) return false;
    get().patchMessage(id, { categories });
  } else {
    const row = (await backend.messageMetadata([id]))[0];
    if (!row || row[3].includes(label) === add) return false;
    await get().setCategories(id, add ? [...row[3], label] : row[3].filter(c => c !== label));
  }
  return true;
}
