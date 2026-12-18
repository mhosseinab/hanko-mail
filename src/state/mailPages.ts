import { backend } from "../backend";
import type { MessageSummary } from "../types";
import type { MailSlice } from "./mail";

type List = Pick<MailSlice, "items" | "label">;

export const labelled = (messages: MessageSummary[], label: string | null) =>
  label ? messages.filter(m => m.categories.includes(label)) : messages;

/** A label hides rows after paging. A refresh can also retain an open row that
 * the engine didn't return. Neither should shift the next page. */
export function mailPages() {
  let labelOffset = 0;
  let kept: number | null = null;
  return {
    count({ items, label }: List) {
      if (label) return labelOffset;
      return kept !== null && items.some(m => m.id === kept) ? items.length - 1 : items.length;
    },
    replace({ items, label }: List, loaded: MessageSummary[], open: number | null) {
      labelOffset = loaded.length;
      kept = null;
      const shown = labelled(loaded, label);
      if (open === null || shown.some(m => m.id === open)) return shown;
      const at = items.findIndex(m => m.id === open);
      if (at < 0) return shown;
      kept = open;
      return [...shown.slice(0, at), items[at], ...shown.slice(at)];
    },
    append({ items, label }: List, more: MessageSummary[]) {
      labelOffset += more.length;
      const shown = labelled(more, label);
      // New arrivals can push the open row onto a later page. Use its real position.
      if (kept !== null && shown.some(m => m.id === kept)) {
        items = items.filter(m => m.id !== kept);
        kept = null;
      }
      return [...items, ...shown];
    },
    release(id: number) {
      if (kept === id) return null;
      const gone = kept;
      kept = null;
      return gone;
    },
  };
}

// Start at zero so a deletion before an offset cannot hide an older hit.
export async function searchPages(query: string, filters: Parameters<typeof backend.search>[1], depth: number, current: () => boolean) {
  const items: MessageSummary[] = [];
  let revision: number | undefined;
  let next: number | undefined;
  let hasMore = true;
  while (hasMore && items.length < Math.max(300, depth) && current()) {
    const hits = await backend.search(query, filters, items.length);
    if (items.length && (revision !== hits.revision || next !== hits[0]?.id)) {
      throw new Error("Search results changed. Please retry.");
    }
    revision = hits.revision;
    next = hits[300]?.id;
    hasMore = next !== undefined;
    items.push(...hits.slice(0, 300));
  }
  return { items, hasMore };
}
