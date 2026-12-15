// What the engine tells while it answers a question or writes a reply.
import type { AiLive, AiReview, AiStep } from "./generated";

/** What a question, or a reply that looks facts up, tells on its way: each step, and each request that waits to be allowed. */
export interface AiHear {
  step: (step: AiStep) => void;
  review: (review: AiReview) => void;
  /** What the model has thought and written so far in the request under way; a question tells it, a reply does not. */
  live?: (live: AiLive) => void;
}
