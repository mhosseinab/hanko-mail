import { useEffect, useId, useRef, type ReactNode } from "react";
import { FOCUS } from "./Button";

/** A question in the page that waits for a yes: outlined, and it takes the focus when it appears. */
export function ConfirmCard({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  const box = useRef<HTMLElement>(null);
  useEffect(() => box.current?.focus(), []);
  return (
    <section ref={box} tabIndex={-1} aria-labelledby={id} className={`flex w-full flex-col gap-3 rounded-4 border border-border bg-surface p-4 ${FOCUS}`}>
      <h4 id={id} className="m-0 text-heading text-primary">{title}</h4>
      {children}
    </section>
  );
}
