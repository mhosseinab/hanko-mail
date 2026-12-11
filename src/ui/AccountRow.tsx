import { Avatar } from "./Avatar";
import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** An account in the navigation: avatar, name and provider, a chevron that opens its folders. */
interface AccountRowProps {
  initials: string;
  name: string;
  provider: string;
  expanded: boolean;
  onToggle: () => void;
  tone?: "avatar" | "soft";
}

export function AccountRow({ initials, name, provider, expanded, onToggle, tone }: AccountRowProps) {
  return (
    <button type="button" aria-expanded={expanded} onClick={onToggle} className={`flex h-12 w-full cursor-pointer items-center gap-2.5 rounded-3 px-3 text-left hover:bg-subtle ${FOCUS}`}>
      <Avatar initials={initials} size={24} tone={tone} />
      <span className="flex w-[112px] shrink-0 flex-col">
        <span className="truncate text-label text-primary">{name}</span>
        <span className="truncate text-small text-secondary">{provider}</span>
      </span>
      <span className="inline-flex">
        <Icon name={expanded ? "chevron-down" : "chevron-right"} size={14} />
      </span>
    </button>
  );
}
