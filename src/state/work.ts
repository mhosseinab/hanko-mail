// What goes on in the background, gathered for the one line that shows it.
import { useMemo } from "react";
import { useApp } from "./index";
import type { AppState, Slice } from "./types";

export interface WorkSlice {
  /** A change of the user's takes long to be stored. */
  saving: boolean;
  /** The accounts being deleted from this computer. */
  removing: number[];
}

export const createWork: Slice<WorkSlice> = () => ({ saving: false, removing: [] });

export interface Work {
  kind: "saving" | "removing" | "syncing" | "reading" | "suggesting";
  /** The name of the account it is for. */
  account: string | null;
  /** How far it is, in messages. `total` is 0 while that is not known. */
  done: number;
  total: number;
}

type Parts = Pick<AppState, "accounts" | "progress" | "filesProgress" | keyof WorkSlice> & Partial<Pick<AppState, "suggestionsProgress">>;

/** All of it, what the user waits for first. Paused and failed work is not in it. */
export function backgroundWork({ accounts, progress, filesProgress, saving, removing, suggestionsProgress }: Parts): Work[] {
  const work: Work[] = [];
  const add = (kind: Work["kind"], account: string | null = null, done = 0, total = 0) => work.push({ kind, account, done, total });
  if (saving) add("saving");
  for (const a of accounts) if (removing.includes(a.id)) add("removing", a.name);
  for (const a of accounts) {
    const p = progress[a.id];
    if (p && p.phase !== "idle" && p.phase !== "error" && !removing.includes(a.id)) add("syncing", a.name, p.done, p.total);
  }
  if (filesProgress?.state === "reading") add("reading", null, filesProgress.read, filesProgress.total);
  if (suggestionsProgress?.total) add("suggesting", null, suggestionsProgress.done, suggestionsProgress.total);
  return work;
}

export function useBackgroundWork(): Work[] {
  const accounts = useApp((s) => s.accounts);
  const progress = useApp((s) => s.progress);
  const filesProgress = useApp((s) => s.filesProgress);
  const saving = useApp((s) => s.saving);
  const removing = useApp((s) => s.removing);
  const suggestionsProgress = useApp((s) => s.suggestionsProgress);
  return useMemo(() => backgroundWork({ accounts, progress, filesProgress, saving, removing, suggestionsProgress }), [accounts, progress, filesProgress, saving, removing, suggestionsProgress]);
}
