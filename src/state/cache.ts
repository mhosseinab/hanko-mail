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
/** Each getMessage can need a download. Keep only the next few likely reads. */
export const PREFETCH_LIMIT = 3;
let pending: number[] = [];
let prefetching = false;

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
  pending = ids.slice(0, PREFETCH_LIMIT);
  if (!pending.length || prefetching) return;
  prefetching = true;
  queueMicrotask(next);
}

function next() {
  const id = pending.shift();
  if (id === undefined) {
    prefetching = false;
    return;
  }
  if (opened.has(id)) return next();
  // One background request at a time. A failed read is retried when the user opens it.
  void load(id).then(next, next);
}
