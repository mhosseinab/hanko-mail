import { useApp } from "../state";
import { useKeymap } from "./keymap";

/** Reply, Settings and Ask Hanko keys (scope "app"). The reply letters act on the open message in
 * the mail, not in the calendar, where A is its agenda. */
export function AppKeys({ canAsk }: { canAsk: boolean }) {
  const mail = () => useApp.getState().view !== "calendar" && !!useApp.getState().detail;
  useKeymap("app", {
    reply: () => mail() && useApp.getState().openReply(false),
    replyAll: () => mail() && useApp.getState().openReply(true),
    forward: () => mail() && useApp.getState().forward(),
    settings: () => useApp.getState().setDialog("settings"),
    askHanko: () => canAsk && useApp.getState().toggleAsk(),
  });
  return null;
}
