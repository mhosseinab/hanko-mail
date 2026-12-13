// What goes on in the background, gathered for the one line that shows it.
import { useMemo } from "react";
import { useApp } from "./index";
import type { AppState, Slice } from "./types";

export interface WorkSlice {
  /** A change of the user's takes long to be stored. */
  saving: boolean;
  /** The accounts being deleted from this computer. */
  removing: number[];
  /** A change to search by meaning, such as deleting its index, takes long. */
  meaningChanging: boolean;
}

export const createWork: Slice<WorkSlice> = () => ({ saving: false, removing: [], meaningChanging: false });

export interface Work {
  kind: "saving" | "removing" | "meaning" | "syncing" | "reading" | "downloading" | "indexing";
  /** The name of the account it is for. */
  account: string | null;
  /** How far it is, in messages (bytes for "downloading"). `total` is 0 while that is not known. */
  done: number;
  total: number;
}

type Parts = Pick<AppState, "accounts" | "progress" | "filesProgress" | "meaning" | keyof WorkSlice>;

/** All of it, what the user waits for first. Paused and failed work is not in it. */
export function backgroundWork({ accounts, progress, filesProgress, meaning, saving, removing, meaningChanging }: Parts): Work[] {
  const work: Work[] = [];
  const add = (kind: Work["kind"], account: string | null = null, done = 0, total = 0) => work.push({ kind, account, done, total });
  if (saving) add("saving");
  for (const a of accounts) if (removing.includes(a.id)) add("removing", a.name);
  if (meaningChanging) add("meaning");
  for (const a of accounts) {
    const p = progress[a.id];
    if (p && p.phase !== "idle" && p.phase !== "error" && !removing.includes(a.id)) add("syncing", a.name, p.done, p.total);
  }
  if (filesProgress?.state === "reading") add("reading", null, filesProgress.read, filesProgress.total);
  if (meaning?.state === "downloading") add("downloading", null, meaning.downloaded, meaning.downloadBytes);
  if (meaning?.state === "indexing") add("indexing", null, meaning.indexed, meaning.total);
  return work;
}

export function useBackgroundWork(): Work[] {
  const accounts = useApp((s) => s.accounts);
  const progress = useApp((s) => s.progress);
  const filesProgress = useApp((s) => s.filesProgress);
  const meaning = useApp((s) => s.meaning);
  const saving = useApp((s) => s.saving);
  const removing = useApp((s) => s.removing);
  const meaningChanging = useApp((s) => s.meaningChanging);
  return useMemo(() => backgroundWork({ accounts, progress, filesProgress, meaning, saving, removing, meaningChanging }), [accounts, progress, filesProgress, meaning, saving, removing, meaningChanging]);
}
