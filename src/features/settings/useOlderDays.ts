import { useRef, useState } from "react";
import { useApp } from "../../state";

// The two optional dates for reading files in older mail. What is stored is never wider than what was asked for:
// a date is kept back while it is typed, and while From is later than To.

export type End = "from" | "to";
interface Day {
  text: string;
  /** Typed in part: the field then says "", or a year such as 0002. */
  unfinished: boolean;
}
type Days = Record<End, Day>;
const ENDS: End[] = ["from", "to"];

const day = (text: string, unfinished = false): Day => ({ text, unfinished: unfinished || (text !== "" && !/^(19[789]|[2-9]\d\d)\d-\d\d-\d\d$/.test(text)) });
const stored = (end: End) => useApp.getState().settings[`files_older_${end}`] ?? "";
/** What the fields show: what was typed, else what is stored. */
const shown = (typed: Partial<Days>): Days => ({ from: typed.from ?? day(stored("from")), to: typed.to ?? day(stored("to")) });
const isCrossed = ({ from, to }: Days) => !from.unfinished && !to.unfinished && !!from.text && !!to.text && from.text > to.text;
const isUsable = (d: Days) => !d.from.unfinished && !d.to.unfinished && !isCrossed(d);

export function useOlderDays() {
  useApp((s) => s.settings);
  // Typed and not stored yet. In a ref too, for what runs later than the render that started it.
  const typed = useRef<Partial<Days>>({});
  const [, count] = useState(0);
  const redraw = () => count((n) => n + 1);
  const [edited, setEdited] = useState<End>("from");
  const [refused, setRefused] = useState<End | null>(null);
  /** A date was refused, and the switch was not pressed since. */
  const failed = useRef<End | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  /** One write after the other. */
  const writing = useRef(Promise.resolve());

  const store = async () => {
    const tried = { ...typed.current };
    const { from, to } = shown(tried);
    // A date that is being typed is stored by its own turn, with this one.
    if (timer.current || !isUsable({ from, to })) return;
    // The one that makes the range smaller goes first, so that it is not wider in between, nor when the second is refused.
    const order = from.text > stored("from") ? ENDS : [...ENDS].reverse();
    for (const end of order) {
      const { text } = { from, to }[end];
      if (stored(end) === text || (await useApp.getState().setSetting(`files_older_${end}`, text))) continue;
      failed.current = end;
      setRefused(end);
      break;
    }
    // The fields show what is stored again, except what was typed meanwhile.
    for (const end of ENDS) if (typed.current[end] === tried[end]) delete typed.current[end];
    redraw();
  };
  const flush = () => {
    if (!timer.current) return;
    clearTimeout(timer.current);
    timer.current = null;
    writing.current = writing.current.then(store);
  };
  const change = (end: End, text: string, unfinished: boolean) => {
    typed.current = { ...typed.current, [end]: day(text, unfinished) };
    redraw();
    setEdited(end);
    if (refused === end) setRefused(null);
    if (failed.current === end) failed.current = null;
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(flush, 600);
  };
  /** Stores what is waiting. Resolves with whether both dates are stored as they were asked for; a refused one is told once. */
  const settled = async () => {
    do {
      flush();
      await writing.current;
    } while (timer.current);
    const refusedSince = failed.current !== null;
    failed.current = null;
    return !refusedSince && isUsable(shown(typed.current));
  };

  const days = shown(typed.current);
  const error = (end: End, left: boolean) => {
    if (days[end].unfinished) return left ? "This date is not complete, so it is not used. Finish it or clear it." : undefined;
    if (refused === end) return "This change could not be stored.";
    if (!isCrossed(days) || edited !== end) return undefined;
    return `${end === "from" ? "From is later than To" : "To is earlier than From"}. This date is not used.`;
  };
  return { text: (end: End) => days[end].text, change, flush, settled, error };
}
