import { autoUpdate, computePosition, flip, offset, shift } from "@floating-ui/dom";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

// The name of a control, shown after a short pause on hover or focus. Not drawn in Figma:
// the toast's inverse colours at small size, radius 6.
export function Tooltip({ text, children }: { text: string; children: ReactNode }) {
  const anchor = useRef<HTMLSpanElement>(null);
  const tip = useRef<HTMLSpanElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [open, setOpen] = useState(false);
  const show = () => {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setOpen(true), 500);
  };
  const hide = () => {
    clearTimeout(timer.current);
    setOpen(false);
  };
  useLayoutEffect(() => {
    const a = anchor.current;
    const t = tip.current;
    if (!open || !a || !t) return;
    return autoUpdate(a, t, () =>
      void computePosition(a, t, { placement: "bottom", strategy: "fixed", middleware: [offset(6), flip(), shift({ padding: 8 })] }).then(({ x, y }) => Object.assign(t.style, { left: `${x}px`, top: `${y}px` })),
    );
  }, [open]);
  return (
    <span ref={anchor} className="inline-flex" onMouseEnter={show} onMouseLeave={hide} onFocus={show} onBlur={hide}>
      {children}
      {open &&
        createPortal(
          <span ref={tip} role="tooltip" className="pointer-events-none fixed z-50 whitespace-nowrap rounded-2 bg-primary px-2 py-1 text-small text-surface" style={{ left: 0, top: 0 }}>
            {text}
          </span>,
          document.body,
        )}
    </span>
  );
}
