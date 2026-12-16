// The interface to the engine's mail kinds: newsletter, notification or from a person, for the
// Other tab's groups. Part of Backend (api.ts), declared here so api.ts stays within its size.
import type { MessageKind } from "./generated";

interface KindsApi {
  messageKinds(ids: number[]): Promise<MessageKind[]>;
}

declare module "./api" {
  interface Backend extends KindsApi {}
}
