// Whether a message carries a warning, for a request made without it on screen. The reading pane
// shows the same reasons in words (src/features/reading/warnings.ts).
import type { MessageDetail } from "../types";
import { authProblem, cleanMail, nameProblem } from "./privacy";

export function carriesWarning(m: MessageDetail, authServer: string | null | undefined): boolean {
  if (authProblem(m.auth, authServer) || nameProblem(m.fromName, m.fromAddress)) return true;
  if (!m.html) return false;
  const { mismatches, lookAlikes } = cleanMail(m.html);
  return mismatches.length > 0 || lookAlikes.length > 0;
}
