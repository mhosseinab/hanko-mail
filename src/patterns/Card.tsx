import { Children, Fragment, type ReactNode } from "react";
import { Divider } from "../ui/Divider";

/** A bordered group of rows with a caption (Figma 28:2535): radius 12, padding 24/8, rows divided by a line.
 * `list` is the tighter list of 11:1561: padding 20 all round, scrolling past `maxHeight`. */
export function Card({ caption, list, form, roomy, chosen, maxHeight, node, children }: { /** The chosen one of two (31:3021): AI-tinted, brand border. */ chosen?: boolean; caption?: string; list?: boolean; /** A form (26:2173): padding 24, rows 16 apart, no lines. */ form?: boolean; /** Padding 24 on all sides, rows divided (13:1501). */ roomy?: boolean; maxHeight?: number; node?: string; children: ReactNode }) {
  if (form)
    return (
      <section data-node={node} className={`flex w-full flex-col gap-4 rounded-4 border p-6 ${chosen ? "border-brand bg-ai" : "border-border bg-surface"}`}>
        {children}
      </section>
    );
  const rows = Children.toArray(children);
  return (
    <section data-node={node} aria-label={caption} className={`flex w-full shrink-0 flex-col overflow-y-auto rounded-4 border border-border bg-surface ${list ? "p-5" : roomy ? "p-6" : "px-6 py-2"}`} style={maxHeight ? { maxHeight } : undefined}>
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
