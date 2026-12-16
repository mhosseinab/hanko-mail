// The interface to the engine's Gatekeeper: screening first-time senders. Part of Backend
// (api.ts), declared here so api.ts stays within its size.
export {};
interface ScreeningApi {
  /** Switch screening on (everyone known so far is allowed) or off (waiting mail moves in). */
  setScreening(on: boolean): Promise<void>;
  /** Let this person reach the inbox; their waiting mail moves in. */
  allowSender(address: string): Promise<void>;
  /** How many people wait in the Screener. */
  screenedSenders(): Promise<number>;
}

declare module "./api" {
  interface Backend extends ScreeningApi {}
}
