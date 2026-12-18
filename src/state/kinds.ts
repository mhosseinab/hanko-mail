// Mail kinds for the Other tab's groups, read for the rows on screen; each group over all of Other;
// and the unread counts of the Newsletters and Notifications views.
import { backend } from "../backend";
import { closedKinds, type Kind } from "../lib/kinds";
import { currentFolder } from "./accounts";
import type { Slice } from "./types";

export interface KindsSlice {
  kinds: Record<number, Kind>;
  /** The last reading of kinds failed: the Other tab shows its plain date list. */
  kindsFailed: boolean;
  /** Reads the kinds of these messages that are not known yet. */
  loadKinds: (ids: number[]) => Promise<void>;
  /** Every message of the Other tab by kind, and the unread ones, for the group headings. */
  otherGroups: { ids: Record<Kind, number[]>; unread: number[] } | null;
  loadOtherGroups: () => Promise<void>;
  /** Unread mail in Newsletters and Notifications, with "kind_views" on; else null (frame 7). */
  kindCounts: { newsletter: number; notice: number } | null;
  loadKindCounts: () => Promise<void>;
  /** Senders whose group is opened (frame 7d), by address in lower case. */
  openSenders: string[];
  toggleSender: (key: string) => void;
  /** Senders whose long open group shows all its mail ("Show all", frame 7e). */
  allSenders: string[];
  showAll: (key: string) => void;
  /** Closes an Other tab section (Newsletters, Notifications) to its heading, or opens it again;
   * kept in "closed_kinds". */
  toggleKindSection: (kind: Kind) => Promise<void>;
}

// The groups belong to one folder and filter; an answer for another, or an older one, is dropped.
let groupsRequest = 0;
let groupsKey = "";

export const createKinds: Slice<KindsSlice> = (set, get) => ({
  kinds: {},
  kindsFailed: false,
  otherGroups: null,
  kindCounts: null,
  loadKindCounts: async () => {
    if (get().settings.kind_views === "off") return void (get().kindCounts && set({ kindCounts: null }));
    try {
      const [newsletter, notice] = await Promise.all([backend.listMessageIds(-14, null, "unread"), backend.listMessageIds(-15, null, "unread")]);
      set({ kindCounts: { newsletter: newsletter.length, notice: notice.length } });
    } catch (e) {
      console.error("list_message_ids failed", e);
    }
  },
  openSenders: [],
  allSenders: [],
  toggleKindSection: async (kind) => {
    const closed = closedKinds(get().settings);
    await get().setSetting("closed_kinds", (closed.has(kind) ? [...closed].filter((k) => k !== kind) : [...closed, kind]).join(","));
  },
  showAll: (key) => set((s) => ({ allSenders: s.allSenders.includes(key) ? s.allSenders : [...s.allSenders, key] })),
  toggleSender: (key) => set((s) => ({ openSenders: s.openSenders.includes(key) ? s.openSenders.filter((k) => k !== key) : [...s.openSenders, key] })),
  loadKinds: async (ids) => {
    const missing = ids.filter((id) => !(id in get().kinds));
    if (!missing.length) return;
    try {
      const found = await backend.messageKinds(missing);
      // A message the engine has no kind for goes with the rest, and is not asked about again.
      const known: Record<number, Kind> = Object.fromEntries(missing.map((id) => [id, "person"]));
      for (const k of found) known[k.id] = k.kind;
      set((s) => ({ kinds: { ...s.kinds, ...known }, kindsFailed: false }));
    } catch (e) {
      console.error("message_kinds failed", e);
      set({ kindsFailed: true });
    }
  },
  loadOtherGroups: async () => {
    const folder = currentFolder(get());
    if (!folder) return;
    const { only, label } = get();
    const request = ++groupsRequest;
    const key = JSON.stringify([folder.id, only, label]);
    if (key !== groupsKey) set({ otherGroups: null });
    groupsKey = key;
    const current = () => request === groupsRequest;
    try {
      const [matches, unread] = await Promise.all([backend.listMessageIds(folder.id, false, only === "all" ? null : only), backend.listMessageIds(folder.id, false, "unread")]);
      if (!current()) return;
      const all = label ? (await backend.messageMetadata(matches)).filter(r => r[3].includes(label)).map(r => r[0]) : matches;
      await get().loadKinds(all);
      if (!current()) return;
      if (get().kindsFailed) return set({ otherGroups: null });
      const ids: Record<Kind, number[]> = { newsletter: [], notice: [], person: [] };
      for (const id of all) ids[get().kinds[id] ?? "person"].push(id);
      set({ otherGroups: { ids, unread } });
    } catch (e) {
      console.error("list_message_ids failed", e);
      if (current()) set({ otherGroups: null });
    }
  },
});
