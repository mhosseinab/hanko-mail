// The interface to the engine's "Send to": a message's details posted to a web address you
// added in Settings. Part of Backend (api.ts), declared here so api.ts stays within its size.
export {};
interface SendToApi {
  /** Exactly what would be sent, as JSON. */
  sendToPreview(messageId: number, includeText: boolean): Promise<string>;
  /** Post `shown`, the preview the user saw, to the place with address `url` in the
   * "send_to_places" setting; refused when the place is gone or the message changed. */
  sendTo(messageId: number, url: string, includeText: boolean, shown: string): Promise<void>;
}

declare module "./api" {
  interface Backend extends SendToApi {}
}
