import { useId, useLayoutEffect, useRef, type ReactNode } from "react";
import { ProgressBar } from "./ProgressBar";

/** One setting ("Setting row"): title and description on the left, the control on the right. The
 * controls in the row are described by the description, for assistive tech. */
export function SettingRow({ title, description, dense, stack, progress, children }: { title: string; description?: ReactNode; /** 74 high. */ dense?: boolean; /** The control below the text, for narrow layouts. */ stack?: boolean; /** How far it is, under the description. */ progress?: { value: number; max: number; quiet?: boolean }; children?: ReactNode }) {
  const id = useId();
  const row = useRef<HTMLDivElement>(null);
  // The control comes from the caller, so the link is set on whatever control the row holds now.
  useLayoutEffect(() => {
    for (const control of row.current?.querySelectorAll(":scope > :not(:first-child) :is(button, input, select, textarea), :scope > :is(button, input, select, textarea)") ?? []) {
      if (description) control.setAttribute("aria-describedby", id);
      else control.removeAttribute("aria-describedby");
    }
  });
  return (
    <div ref={row} className={`flex w-full ${stack ? "flex-col items-stretch gap-3" : "items-center gap-6"} ${dense ? "py-[15px]" : "py-4"}`}>
      <div className={`flex min-w-0 flex-col gap-1 ${stack ? "" : "flex-1"}`}>
        <span className="text-strong text-primary">{title}</span>
        {description && <span id={id} className="text-ui text-secondary">{description}</span>}
        {progress && <span className="mt-2 block max-w-[400px]"><ProgressBar label={title} {...progress} /></span>}
      </div>
      {children}
    </div>
  );
}
