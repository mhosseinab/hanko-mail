import { useCallback, useLayoutEffect, useRef, useState, type FocusEvent } from "react";
import { useApp, useBackgroundWork, type Work } from "../../state";
import { focusBefore, stillFocused } from "../../ui/focus";
import { count, megabytes } from "../settings/ai/meaningWords";
import { pageOf } from "../settings/pages";

export const IDLE = "All accounts up to date";

const titleOf = ({ kind, account }: Work) =>
  ({
    saving: "Saving your change",
    removing: `Removing ${account}`,
    meaning: "Changing search by meaning",
    syncing: `Syncing ${account}`,
    reading: "Reading attached files",
    downloading: "Downloading the model",
    indexing: "Preparing your mail",
  })[kind];

function item(w: Work) {
  const amount = w.kind === "downloading" ? megabytes : count;
  return { title: titleOf(w), count: w.total ? `${amount(w.done)} of ${amount(w.total)}` : undefined, value: w.done, max: w.total };
}

/** What goes on in the background, in words, and its list, for each place that shows it. `box` holds the control that opens the list: give it `anchor` and `focus`. */
export function useWork() {
  const progress = useApp((s) => s.progress);
  const accounts = useApp((s) => s.accounts);
  const removing = useApp((s) => s.removing);
  const onAccounts = useApp((s) => s.dialog === "settings" && pageOf(s.settingsPage) === "accounts");
  const [open, setOpen] = useState(false);
  const close = useCallback(() => setOpen(false), []);
  const anchor = useRef<HTMLDivElement>(null);
  const work = useBackgroundWork();
  const items = work.map(item);
  const failed = Object.values(progress).find((p) => p.phase === "error" && !removing.includes(p.accountId));
  const attention = failed && `${accounts.find((a) => a.id === failed.accountId)?.name ?? "An account"} needs attention`;
  // The Accounts page says itself that it removes one.
  const first = work[0]?.kind === "removing" && onAccounts ? undefined : items[0]?.title;

  // The control goes away when the work ends. Had it the focus, or its list, that is not lost.
  const focused = useRef(false);
  const idle = !items.length;
  useLayoutEffect(() => {
    if (open || !focused.current || document.activeElement !== document.body) return;
    focused.current = false;
    if (idle && anchor.current) focusBefore(anchor.current);
  }, [open, idle]);
  const focus = { onFocus: () => void (focused.current = true), onBlur: (e: FocusEvent) => void (focused.current = stillFocused(e)) };

  return { items, attention, /** Read out when the work changes; the counts, which change all the time, are not in it. */ said: [attention, first].filter(Boolean).join(". "), open, toggle: () => setOpen(!open), close, anchor, focus };
}
