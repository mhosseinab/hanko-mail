import { Children, Fragment, type ReactNode } from "react";
import { Divider } from "../ui/Divider";
import { Icon, type IconName } from "../ui/Icon";
import { Text } from "../ui/Text";

/** The event dialog's rows in a white card (frame 33): radius 12, rows 16 in, a line between them. */
export function DetailCard({ label, children }: { label?: string; children: ReactNode }) {
  const rows = Children.toArray(children);
  return (
    <section aria-label={label} className="flex w-full shrink-0 flex-col rounded-4 border border-border bg-surface px-4">
      {rows.map((row, i) => (
        <Fragment key={i}>
          {i > 0 && <Divider />}
          {row}
        </Fragment>
      ))}
    </section>
  );
}

/** One row ("Detail row"): an icon, then a title or a control, with a line under it;
 * something at the end (a switch, a chevron menu). */
export function DetailRow({ icon, title, detail, muted, end, children }: {
  icon: IconName;
  title?: string;
  detail?: string;
  /** The title is a prompt ("Add location"), not a value. */
  muted?: boolean;
  end?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="flex min-h-14 w-full items-center gap-3 py-2">
      <Icon name={icon} size={20} tone="secondary" />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        {title && <Text tone={muted ? "secondary" : "primary"} truncate>{title}</Text>}
        {children}
        {detail && <Text variant="small" tone="secondary">{detail}</Text>}
      </div>
      {end}
    </div>
  );
}

/** The dialog's grey page the cards sit on, scrolling under a fixed header (frame 33). */
export function DetailPage({ children }: { children: ReactNode }) {
  return <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto bg-subtle px-5 py-5">{children}</div>;
}
