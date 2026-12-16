// Mail kinds in the sample backend, by the engine's rule (lib/kinds.ts).
import type { Backend } from "../index";
import { kindOf } from "../../lib/kinds";
import { find } from "./state";

export const kinds: Pick<Backend, "messageKinds"> = {
  messageKinds: async (ids) =>
    ids.flatMap((id) => {
      const m = find(id);
      return m ? [{ id, kind: kindOf(m.fromAddress, !!m.unsubscribe, m.focused) }] : [];
    }),
};
