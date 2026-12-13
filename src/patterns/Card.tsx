import { Children, Fragment, type ReactNode } from "react";
import { Divider } from "../ui/Divider";

/** A bordered group of rows with a caption: radius 12, padding 24/8, rows divided by a line.
 * `list` is the tighter list: padding 20 all round, scrolling past `maxHeight`. */
export function Card({ caption, name, list, form, roomy, chosen, maxHeight, children }: { /** The chosen one of two: AI-tinted, brand border. */ chosen?: boolean; caption?: string; /** What a form is, for assistive tech: its heading is in `children`. */ name?: string; list?: boolean; /** A form: padding 24, rows 16 apart, no lines. */ form?: boolean; /** Padding 24 on all sides, rows divided. */ roomy?: boolean; maxHeight?: number; children: ReactNode }) {
  if (form)
    return (
      <section aria-label={name} className={`flex w-full flex-col gap-4 rounded-4 border p-6 ${chosen ? "border-brand bg-ai" : "border-border bg-surface"}`}>
        {children}
      </section>
    );
  const rows = Children.toArray(children);
  return (
    <section aria-label={caption} className={`flex w-full shrink-0 flex-col overflow-y-auto rounded-4 border border-border bg-surface ${list ? "p-5" : roomy ? "p-6" : "px-6 py-2"}`} style={maxHeight ? { maxHeight } : undefined}>
      {caption && <h3 className="m-0 py-2 text-caption uppercase text-muted">{caption}</h3>}
      {rows.map((row, i) => (
        <Fragment key={i}>
          {i > 0 && <Divider />}
          {row}
        </Fragment>
      ))}
    </section>
  );
}
