// The interface to the engine's "Send to": a message's details posted to a web address you
// added in Settings. Part of Backend (api.ts), declared here so api.ts stays within its size.
export {};
interface SendToApi {
  /** Exactly what would be sent, as JSON. */
  sendToPreview(messageId: number, includeText: boolean): Promise<string>;
  /** Post it to the place at `place` in the "send_to_places" setting. */
  sendTo(messageId: number, place: number, includeText: boolean): Promise<void>;
}

declare module "./api" {
  interface Backend extends SendToApi {}
}
