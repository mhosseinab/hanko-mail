// Messages already read from the mail engine. Their text never changes; flags come from the list.
import { backend } from "../backend";
import type { MessageDetail, MessageSummary } from "../types";

const CACHE_SIZE = 300;

interface Opened {
  detail: MessageDetail;
  thread: MessageSummary[];
}

export const opened = new Map<number, Opened>();
const loading = new Map<number, Promise<Opened>>();
/** Prefetching runs one message at a time, so it never competes with a click. */
let prefetching: Promise<unknown> = Promise.resolve();
let prefetchRound = 0;

/** A message and its conversation, read once. */
export function load(id: number): Promise<Opened> {
  const running = loading.get(id);
  if (running) return running;
  const request = Promise.all([backend.getMessage(id), backend.threadMessages(id)])
    .then(([detail, thread]) => {
      opened.delete(id);
      opened.set(id, { detail, thread });
      if (opened.size > CACHE_SIZE) opened.delete(opened.keys().next().value!);
      return { detail, thread };
    })
    .finally(() => loading.delete(id));
  loading.set(id, request);
  return request;
}

/** Get messages ready in advance, so they open at once when clicked. A newer call replaces an older one. */
export function prefetch(ids: number[]) {
  const round = ++prefetchRound;
  for (const id of ids) {
    if (opened.has(id)) continue;
    prefetching = prefetching.then(() => (round === prefetchRound && !opened.has(id) ? load(id).catch(() => undefined) : undefined));
  }
}
