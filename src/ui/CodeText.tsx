import { FOCUS } from "./Button";

/** Text as it was written, in the code style, wrapping long lines (the message source, 41:4119).
 * `words`: lines break between words where they can (the narrow source, 43:4635).
 * `scroll`: it scrolls on its own and takes the keyboard to do so, under this name. */
export function CodeText({ children, words, scroll }: { children: string; words?: boolean; scroll?: string }) {
  const pre = <pre className={`m-0 whitespace-pre-wrap text-code text-primary ${words ? "break-words" : "break-all"}`}>{children}</pre>;
  if (!scroll) return pre;
  return (
    <div tabIndex={0} role="region" aria-label={scroll} className={`min-h-0 flex-1 overflow-auto px-4 py-4 ${FOCUS}`}>
      {pre}
    </div>
  );
}
