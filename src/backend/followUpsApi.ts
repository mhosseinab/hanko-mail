// The interface to the engine's follow-up reminders: "remind me if nobody replies". Part of
// Backend (api.ts), declared here so api.ts stays within its size.
import type { FollowUp } from "./generated";

interface FollowUpsApi {
  /** Remind about a message waiting in the outbox (by the Message-ID it will leave with). */
  followUpOutgoing(outboxId: number, at: number): Promise<void>;
  /** Remind about a sent message at `at`, or stop with null. */
  setFollowUp(id: number, at: number | null): Promise<void>;
  /** A message's reminder, unless a reply has come. */
  followUpOf(id: number): Promise<FollowUp | null>;
  /** How many sent messages are past their reminder with no reply. */
  followUpsWaiting(): Promise<number>;
}

declare module "./api" {
  interface Backend extends FollowUpsApi {}
}
