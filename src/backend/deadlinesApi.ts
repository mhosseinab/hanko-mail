// The interface to the engine's deadlines on messages. Part of Backend (api.ts), declared here so
// api.ts stays within its size.
import type { Deadline } from "./generated";

interface DeadlinesApi {
  /** Set the deadline of these messages, or clear it with null. */
  setDeadline(ids: number[], at: number | null): Promise<void>;
  /** Every deadline, soonest first. */
  listDeadlines(): Promise<Deadline[]>;
}

declare module "./api" {
  interface Backend extends DeadlinesApi {}
}
