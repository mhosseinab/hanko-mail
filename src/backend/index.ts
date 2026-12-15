// The backend the interface uses: the engine in the desktop app, sample mail in a browser.
import type { Backend } from "./api";
import { sampleBackend } from "./sample";
import { inTauri, tauriBackend } from "./tauri";

export type * from "./api";
export type * from "./calendarApi";
export { UNIFIED } from "./api";
export const backend: Backend = inTauri ? tauriBackend : sampleBackend;

/** Rust errors arrive as plain strings; browser errors as Error objects. */
export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return "Something went wrong.";
}
