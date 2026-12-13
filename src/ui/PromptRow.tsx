import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** A question ready to be asked, in an outlined row. */
export function PromptRow({ text, disabled, onClick }: { text: string; disabled?: boolean; onClick: () => void }) {
  return (
    <button type="button" disabled={disabled} onClick={onClick} className={`flex min-h-11 w-full cursor-pointer items-center gap-2 rounded-3 border border-border bg-surface px-3 text-left text-ui text-primary hover:bg-subtle active:bg-selected disabled:cursor-not-allowed disabled:opacity-50 ${FOCUS}`}>
      <span className="flex-1">{text}</span>
      <Icon name="chevron-right" size={16} />
    </button>
  );
}
