// Mail kinds for the Other tab's groups, read for the rows on screen.
import { backend } from "../backend";
import type { Kind } from "../lib/kinds";
import type { Slice } from "./types";

export interface KindsSlice {
  kinds: Record<number, Kind>;
  /** Reads the kinds of these messages that are not known yet. */
  loadKinds: (ids: number[]) => Promise<void>;
}

export const createKinds: Slice<KindsSlice> = (set, get) => ({
  kinds: {},
  loadKinds: async (ids) => {
    const missing = ids.filter((id) => !(id in get().kinds));
    if (!missing.length) return;
    const found = await backend.messageKinds(missing);
    set((s) => ({ kinds: { ...s.kinds, ...Object.fromEntries(found.map((k) => [k.id, k.kind])) } }));
  },
});
