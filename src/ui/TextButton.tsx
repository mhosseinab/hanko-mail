import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";

/** A quiet action in small text, such as the list's sort "Newest ⌄" (7:347). */
/** `big`: the heading size, as the composer's "Aa" (10:858); `title` names it for assistive tech. */
export function TextButton({ label, iconEnd, big, link, title, onClick, node }: { label: string; iconEnd?: IconName; big?: boolean; /** In the brand colour at the ui size, as a link ("Hide original", 49:4336). */ link?: boolean; title?: string; onClick: () => void; node?: string }) {
  return (
    <button data-node={node} type="button" aria-label={title} title={title} onClick={onClick} className={`inline-flex cursor-pointer items-center gap-2 rounded-1 ${big ? "text-heading text-secondary hover:text-primary" : link ? "text-ui text-brand-text hover:underline" : "text-small text-secondary hover:text-primary"} ${FOCUS}`}>
      {label}
      {iconEnd && <Icon name={iconEnd} size={14} />}
    </button>
  );
}
