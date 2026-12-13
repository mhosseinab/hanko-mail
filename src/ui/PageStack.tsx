import { useEffect, useRef, type ReactNode } from "react";
import { FOCUS } from "./Button";

interface PageStackProps {
  /** The pages so far, as PNG in Base64. An empty one cannot be shown. */
  pictures: string[];
  /** How many pages there are in all. */
  total: number;
  /** The reader came near the last of `pictures`. Called once for each number of pictures. */
  onNearEnd: () => void;
  /** Shown after the pages: that more is coming, or why not. */
  children?: ReactNode;
}

/** The pages of a document one under the other. They scroll on their own and take the keyboard to do so. */
export function PageStack({ pictures, total, onNearEnd, children }: PageStackProps) {
  const box = useRef<HTMLDivElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const near = useRef(onNearEnd);
  near.current = onNearEnd;
  useEffect(() => {
    // One window's height ahead, so that the next page is there when the reader is.
    const look = new IntersectionObserver((seen) => {
      if (!seen.some((e) => e.isIntersecting)) return;
      look.disconnect();
      near.current();
    }, { root: box.current, rootMargin: "0px 0px 100% 0px" });
    look.observe(end.current!);
    return () => look.disconnect();
  }, [pictures.length]);
  return (
    <div ref={box} tabIndex={0} role="region" aria-label="Pages" className={`min-h-0 flex-1 overflow-auto bg-subtle p-4 ${FOCUS}`}>
      <div className="flex flex-col gap-4">
        {pictures.map((picture, i) =>
          picture ? (
            <img key={i} src={`data:image/png;base64,${picture}`} alt={`Page ${i + 1} of ${total}`} className="block w-full border border-border" />
          ) : (
            <p key={i} className="m-0 border border-border bg-surface p-4 text-ui text-muted">{`Page ${i + 1} cannot be shown.`}</p>
          ),
        )}
        <div ref={end}>{children}</div>
      </div>
    </div>
  );
}
