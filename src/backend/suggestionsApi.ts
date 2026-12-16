// The interface to Auto-Drafts: the reply the engine suggested for new mail, in the background.
// Part of Backend (api.ts), declared here so api.ts stays within its size.
import type { AiSuggestion, SuggestionsProgress } from "./generated";
import type { Unsubscribe } from "./api";

interface SuggestionsApi {
  /** The reply suggested for a message, once written. It is kept on this computer only. */
  aiSuggestion(messageId: number): Promise<AiSuggestion | null>;
  discardAiSuggestion(messageId: number): Promise<void>;
  /** How far the suggestions for new mail have come; both 0 once none waits. */
  onSuggestionsProgress(listener: (progress: SuggestionsProgress) => void): Unsubscribe;
}

declare module "./api" {
  interface Backend extends SuggestionsApi {}
}
