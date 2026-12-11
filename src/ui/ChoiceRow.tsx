import { Avatar } from "./Avatar";
import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** A bordered row to choose and go on (Figma "Provider", 14:1848): a sign, title, text, chevron. 84 high. */
export function ChoiceRow({ sign, title, text, onClick, disabled, node }: { sign: string; title: string; text: string; onClick: () => void; disabled?: boolean; node?: string }) {
  return (
    <button
      data-node={node}
      type="button"
      disabled={disabled}
      onClick={onClick}
      className={`flex h-[84px] w-full items-center gap-4 rounded-4 border border-border bg-surface px-5 text-left ${FOCUS} ${disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer hover:bg-subtle"}`}
    >
      <Avatar initials={sign} size={36} />
      <span className="flex min-w-0 flex-1 flex-col gap-1">
        <span className="text-strong text-primary">{title}</span>
        <span className="text-small text-secondary">{text}</span>
      </span>
      <Icon name="chevron-right" size={18} />
    </button>
  );
}
