// The requests the sample model was "sent", and the end of one on its way.
import type { AiSent } from "../../types";
import { settings } from "./state";

export const sent: AiSent[] = [];

export const host = () => {
  try {
    return new URL(settings.get("ai_server") ?? "").hostname;
  } catch {
    return "";
  }
};

/** Lists a request. `tookMs` is null for one whose answer has not arrived, see `think`. */
export const log = (kind: AiSent["request"]["kind"], subject: string, text: string, held: string | null, tookMs: number | null = 600) => {
  const id = sent.length + 1;
  sent.push({ request: { id, at: Math.floor(Date.now() / 1000), kind, subject, host: held ? "" : host(), result: held ? "held" : "sent", reason: held ?? "", tookMs: held ? null : tookMs, model: "" }, text: held ? "" : text });
  return id;
};

/** How long the sample model "thinks": none on the design screens that draw its answers (Ask Hanko, rewrite). */
const WAIT = typeof location !== "undefined" && ["ask", "rewrite"].includes(new URLSearchParams(location.search).get("screen") ?? "") ? 0 : 600;

export const STOPPED = "Stopped.";
const waiting = new Map<string, () => void>();

/** Waits as for a model's answer to a listed request. Stopped by its token, it rejects as the engine does. */
export async function think(requestId: number, token?: string): Promise<void> {
  await new Promise<void>((done, stopped) => {
    const timer = setTimeout(done, WAIT); // long enough to see the waiting state
    if (token) waiting.set(token, () => (clearTimeout(timer), stopped(STOPPED)));
  }).finally(() => token && waiting.delete(token));
  sent[requestId - 1].request.tookMs = 600;
}

export const stop = (token: string) => waiting.get(token)?.();
