// Mail kinds in the sample backend, by the engine's rule (lib/kinds.ts).
import type { Backend } from "../index";
import { kindOf } from "../../lib/kinds";
import { find, settings } from "./state";
import type { MessageDetail } from "../../types";

export const kinds: Pick<Backend, "messageKinds"> = {
  messageKinds: async (ids) =>
    ids.flatMap((id) => {
      const m = find(id);
      return m ? [{ id, kind: kindOf(m.fromAddress, !!m.unsubscribe, m.focused) }] : [];
    }),
};

const VIEW_KIND: Record<number, string> = { [-14]: "newsletter", [-15]: "notice" };
export const isKindView = (id: number) => id in VIEW_KIND;

/** Newsletters and Notifications (frame 7), as the engine: inbox mail of the kind, not from a
 * priority sender; with "kind_views" on, All inboxes keeps the rest. Undefined for other folders. */
export function inKindView(id: number, m: MessageDetail, inbox: boolean, priority: boolean): boolean | undefined {
  const kind = kindOf(m.fromAddress, !!m.unsubscribe, m.focused);
  if (isKindView(id)) return inbox && !priority && kind === VIEW_KIND[id];
  if (id === -1 && settings.get("kind_views") === "on") return inbox && (priority || kind === "person");
  return undefined;
}
