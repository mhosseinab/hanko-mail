import { useEffect, useRef, type ReactNode } from "react";
import { FOCUS } from "./Button";

interface ScrollStackProps {
  label: string;
  /** How many parts are shown so far. */
  count: number;
  /** The reader came near the end of them. Called once for each count. */
  onNearEnd: () => void;
  children?: ReactNode;
  /** Shown after the parts: that more is coming, or why not. */
  end?: ReactNode;
}

/** The parts of a document one under the other. They scroll on their own and take the keyboard to do so. */
export function ScrollStack({ label, count, onNearEnd, children, end }: ScrollStackProps) {
  const box = useRef<HTMLDivElement>(null);
  const last = useRef<HTMLDivElement>(null);
  const near = useRef(onNearEnd);
  near.current = onNearEnd;
  useEffect(() => {
    // One window's height ahead, so that the next part is there when the reader is.
    const look = new IntersectionObserver((seen) => {
      if (!seen.some((e) => e.isIntersecting)) return;
      look.disconnect();
      near.current();
    }, { root: box.current, rootMargin: "0px 0px 100% 0px" });
    look.observe(last.current!);
    return () => look.disconnect();
  }, [count]);
  return (
    <div ref={box} tabIndex={0} role="region" aria-label={label} className={`min-h-0 flex-1 overflow-auto bg-subtle p-4 ${FOCUS}`}>
      <div className="flex flex-col gap-4">
        {children}
        <div ref={last}>{end}</div>
      </div>
    </div>
  );
}
