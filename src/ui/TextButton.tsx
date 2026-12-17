import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";

/** A quiet action in small text, such as the list's sort "Newest ⌄". */
/** `big`: the heading size, as the composer's "Aa"; `title` names it for assistive tech; `focusable`
 * false takes it out of the Tab order (in a grid whose arrows reach it). */
export function TextButton({ label, iconEnd, big, link, accent, truncate, title, focusable = true, onClick }: { label: string; iconEnd?: IconName; big?: boolean; /** In the brand colour at the ui size, as a link ("Hide original"). */ link?: boolean; /** In the brand colour at the small size ("Mark all read" on a group heading). */ accent?: boolean; /** Cut with an ellipsis where it does not fit. */ truncate?: boolean; title?: string; focusable?: boolean; onClick: () => void }) {
  return (
    <button type="button" aria-label={title} title={title} tabIndex={focusable ? undefined : -1} onClick={onClick} className={`inline-flex cursor-pointer items-center gap-2 rounded-1 ${truncate ? "min-w-0" : ""} ${big ? "text-heading text-secondary hover:text-primary" : link ? "text-ui text-brand-text hover:underline" : accent ? "text-small text-brand-text hover:underline" : "text-small text-secondary hover:text-primary"} ${FOCUS}`}>
      {truncate ? <span className="truncate">{label}</span> : label}
      {iconEnd && <Icon name={iconEnd} size={14} />}
    </button>
  );
}
