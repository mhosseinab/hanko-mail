import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** A message to open, as a card ("Mail link"): the mail icon, the subject, and who sent it when. */
export function MailLink({ subject, detail, onClick }: { subject: string; detail: string; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className={`flex w-full cursor-pointer items-start gap-2.5 rounded-3 border border-border bg-subtle px-3 py-2.5 text-left hover:bg-selected ${FOCUS}`}>
      <Icon name="mail" size={20} tone="secondary" />
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate text-ui text-primary">{subject}</span>
        <span className="truncate text-small text-secondary">{detail}</span>
      </span>
    </button>
  );
}
