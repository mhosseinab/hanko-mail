// Reading every message a question matches, not only the best few: confirmed by the user, as it sends
// much more mail, unless assistant.ts may go ahead with a sum, and done in batches. Stopped on the way, what was read is kept.
import { backend, errorText } from "../backend";
import { selectTurn, withTurn } from "./assistant";
import { isLocal } from "./question";
import type { Slice } from "./types";

export interface ReadAllSlice {
  /** Puts in the turn what reading every match would send. Sends nothing; always shown, whatever the review setting. */
  prepareReadAll: (turnId: number) => Promise<void>;
  /** Reads the messages of the confirmation shown. */
  confirmReadAll: (turnId: number) => Promise<void>;
  cancelReadAll: (turnId: number) => void;
  /** Ends every reading; each turn then shows what was read so far. */
  stopReading: () => void;
  /** Ends a turn's reading and its confirmation, without a result. */
  dropReading: (turnId: number) => void;
}

const STOPPED = "Stopped.";

export const createReadAll: Slice<ReadAllSlice> = (set, get) => {
  /** The readings under way: turn to the token that ends its requests. */
  const tokens = new Map<number, string>();
  const stop = (token: string) => void backend.aiStop(token).catch(() => undefined);
  return {
    prepareReadAll: async (id) => {
      const turn = selectTurn(id)(get());
      if (!turn?.plan || turn.busy || turn.reading || isLocal(turn.plan)) return;
      const { question, plan } = turn;
      try {
        const readAll = await backend.aiReadAllPreview(question, plan);
        const now = selectTurn(id)(get());
        if (now?.plan === plan && !now.busy && !now.reading) set(withTurn(id, { readAll }));
      } catch (e) {
        get().showToast(errorText(e));
      }
    },

    confirmReadAll: async (id) => {
      const turn = selectTurn(id)(get());
      if (!turn?.plan || !turn.readAll) return;
      const { ids } = turn.readAll;
      const token = `read-${id}-${Date.now()}`;
      tokens.set(id, token);
      const current = () => tokens.get(id) === token;
      set(withTurn(id, { readAll: null, failed: null, reading: { read: 0, total: ids.length } }));
      const off = backend.onAiProgress((p) => p.token === token && current() && set(withTurn(id, { reading: { read: p.read, total: p.total } })));
      try {
        const result = await backend.aiReadAll(turn.question, turn.plan, ids, token);
        if (current()) set(withTurn(id, { reading: null, result, outdated: false, readEvery: true }));
      } catch (e) {
        // Nothing was read: the first answer stays.
        const failed = errorText(e);
        if (current()) set(withTurn(id, { reading: null, failed: failed === STOPPED ? null : failed }));
      } finally {
        off();
        if (current()) tokens.delete(id);
      }
    },

    cancelReadAll: (id) => set(withTurn(id, { readAll: null })),

    stopReading: () => tokens.forEach(stop),

    dropReading: (id) => {
      const token = tokens.get(id);
      tokens.delete(id);
      if (token) stop(token);
      set(withTurn(id, { reading: null, readAll: null }));
    },
  };
};
