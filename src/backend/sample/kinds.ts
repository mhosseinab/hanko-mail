// Mail kinds in the sample backend, by the engine's rule (lib/kinds.ts).
import type { Backend } from "../index";
import { kindOf } from "../../lib/kinds";
import { find, settings } from "./state";
import { mail } from "./mail";
import type { MessageDetail } from "../../types";

export const kinds: Pick<Backend, "messageKinds" | "listSenderIds"> = {
  messageKinds: async (ids) =>
    ids.flatMap((id) => {
      const m = find(id);
      return m ? [{ id, kind: kindOf(m.fromAddress, !!m.unsubscribe, m.focused) }] : [];
    }),
  // The view's mail, as listed, from that sender (frame 7c).
  listSenderIds: async (id, focused, only, sender) => (await mail.listMessageIds(id, focused, only)).filter((x) => find(x)?.fromAddress.toLowerCase() === sender.toLowerCase()),
};

const VIEW_KIND: Record<number, string> = { [-14]: "newsletter", [-15]: "notice" };
export const isKindView = (id: number) => id in VIEW_KIND;

/** Newsletters and Notifications (frame 7), as the engine: inbox mail of the kind, not from a
 * priority sender. Only an unsplit inbox separates out this mail.
 * Undefined for other folders. */
export function inKindView(id: number, m: MessageDetail, inbox: boolean, priority: boolean, focused: boolean | null = null): boolean | undefined {
  const kind = kindOf(m.fromAddress, !!m.unsubscribe, m.focused);
  if (isKindView(id)) return inbox && !priority && kind === VIEW_KIND[id];
  if (id === -1 && focused === null && settings.get("focused_inbox") !== "on" && settings.get("kind_views") !== "off")
    return inbox && (priority || kind === "person");
  return undefined;
}
