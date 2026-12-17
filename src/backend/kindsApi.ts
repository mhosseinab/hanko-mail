// The interface to the engine's mail kinds: newsletter, notification or from a person, for the
// Other tab's groups, and a sender's mail in a view for a sender group's actions. Part of Backend
// (api.ts), declared here so api.ts stays within its size.
import type { ListOnly } from "./api";
import type { MessageKind } from "./generated";

interface KindsApi {
  messageKinds(ids: number[]): Promise<MessageKind[]>;
  /** Every message id from `sender` in a folder or view under a filter, as the list shows them,
   * beyond the loaded page: what a sender group's actions cover (frame 7c). */
  listSenderIds(folderId: number, focused: boolean | null, only: ListOnly | null, sender: string): Promise<number[]>;
}

declare module "./api" {
  interface Backend extends KindsApi {}
}
