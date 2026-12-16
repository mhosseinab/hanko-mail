// Deadlines in the sample backend: none at first, set from the menu.
import type { Backend } from "../index";
import { changed } from "./state";

type DeadlinesApi = Pick<Backend, "setDeadline" | "listDeadlines">;

const due = new Map<number, number>();

/** Whether a message has a deadline, for the Due view. */
export const hasDeadline = (id: number) => due.has(id);

export const deadlines: DeadlinesApi = {
  setDeadline: async (ids, at) => {
    for (const id of ids) if (at === null) due.delete(id); else due.set(id, at);
    changed(0);
  },
  listDeadlines: async () => [...due].map(([id, dueAt]) => ({ id, dueAt })).sort((a, b) => a.dueAt - b.dueAt),
};
