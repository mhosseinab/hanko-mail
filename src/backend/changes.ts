// The order of changes: the engine runs commands side by side, so each change waits for the one before it.
import { whenLong } from "../lib/whenLong";
import type { Unsubscribe } from "./api";

export interface ChangesApi {
  /** True once a change of the user's takes long to be stored, false when none does any more. */
  onSaving(listener: (saving: boolean) => void): Unsubscribe;
}

export function changeQueue() {
  let last: Promise<unknown> = Promise.resolve();
  let slow = 0;
  const listeners = new Set<(saving: boolean) => void>();
  const show = (on: boolean) => {
    const before = slow > 0;
    slow += on ? 1 : -1;
    if (slow > 0 !== before) listeners.forEach((l) => l(slow > 0));
  };
  return {
    change<T>(store: () => Promise<T>): Promise<T> {
      const stored = last.then(store);
      last = stored.catch(() => undefined);
      return whenLong(stored, show);
    },
    onSaving(listener: (saving: boolean) => void): Unsubscribe {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}
