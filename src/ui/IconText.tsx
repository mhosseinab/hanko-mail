import { Icon, type IconName } from "./Icon";

/** A quiet line of small text after its icon. `truncate` keeps it on one line. */
export function IconText({ icon, text, truncate }: { icon: IconName; text: string; truncate?: boolean }) {
  return (
    <span className={`flex min-w-0 gap-1.5 text-small text-secondary ${truncate ? "items-center" : "items-start"}`}>
      <span className={truncate ? "flex" : "mt-0.5 flex"}><Icon name={icon} size={14} /></span>
      <span className={`min-w-0 ${truncate ? "truncate" : "break-words"}`}>{text}</span>
    </span>
  );
}
