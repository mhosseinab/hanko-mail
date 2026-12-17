import { FOCUS } from "./Button";

/** Text as it was written, in the code style, wrapping long lines (the message source).
 * `words`: lines break between words where they can (the narrow source).
 * `scroll`: it scrolls on its own and takes the keyboard to do so, under this name.
 * `filled`: on the subtle fill with rounded corners (what Send to posts, frame 12b). */
export function CodeText({ children, words, scroll, filled }: { children: string; words?: boolean; scroll?: string; filled?: boolean }) {
  const pre = <pre className={`m-0 whitespace-pre-wrap text-code text-primary ${words ? "break-words" : "break-all"}`}>{children}</pre>;
  if (!scroll) return pre;
  return (
    <div tabIndex={0} role="region" aria-label={scroll} className={`min-h-0 flex-1 overflow-auto px-4 py-4 ${filled ? "rounded-3 bg-subtle" : ""} ${FOCUS}`}>
      {pre}
    </div>
  );
}
