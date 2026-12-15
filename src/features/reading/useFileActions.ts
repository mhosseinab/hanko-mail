import { useState } from "react";
import { useApp } from "../../state";
import type { AttachedFile } from "../../state/files";

/** Opening an attached file in the default app and saving it. `doing` says which of the two is under way. */
export function useFileActions({ messageId, index, name }: AttachedFile) {
  const open = useApp((s) => s.openAttachment);
  const save = useApp((s) => s.saveAttachment);
  const [doing, setDoing] = useState<"Opening…" | "Saving…" | null>(null);
  const run = async (what: "Opening…" | "Saving…", action: typeof open) => {
    setDoing(what);
    await action(messageId, index, name);
    setDoing(null);
  };
  return { doing, open: () => void run("Opening…", open), save: () => void run("Saving…", save) };
}
