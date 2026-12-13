import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Icon, type IconName } from "../ui/Icon";
import { Text } from "../ui/Text";

export interface Fact {
  icon: IconName;
  text: string;
}

// A question that says what will happen before it does ("Consent"): each fact with its icon, then
// yes or no. Closing it in any way is a no.
interface FactsDialogProps {
  open: boolean;
  title: string;
  intro?: string;
  facts: Fact[];
  confirm: string;
  cancel?: string;
  /** The yes deletes something. */
  danger?: boolean;
  /** Not everything that must be said is known yet. */
  waiting?: boolean;
  /** Buttons for a finger, below each other. */
  narrow?: boolean;
  onConfirm: () => void;
  onClose: () => void;
}

export function FactsDialog({ open, title, intro, facts, confirm, cancel = "Cancel", danger, waiting, narrow, onConfirm, onClose }: FactsDialogProps) {
  return (
    <Dialog open={open} onClose={onClose} label={title} width={narrow ? 358 : 520}>
      <div className={`flex max-h-screen flex-col gap-4 overflow-y-auto ${narrow ? "p-5" : "p-6"}`}>
        <Text variant="heading" as="h2">{title}</Text>
        {intro && <Text variant="body" tone="secondary" as="p">{intro}</Text>}
        <ul className="m-0 flex list-none flex-col gap-3 p-0">
          {facts.map((f) => (
            <li key={f.text} className="flex items-start gap-3">
              <span className="mt-px flex"><Icon name={f.icon} size={18} /></span>
              <span className="min-w-0 flex-1 break-words text-ui text-primary">{f.text}</span>
            </li>
          ))}
        </ul>
        {/* Cancel stays first in the order of the page, so it has the focus when the window opens. */}
        <div className={narrow ? "flex flex-col-reverse gap-2" : "flex justify-end gap-2"}>
          <Button size={narrow ? 44 : 36} wide={narrow} onClick={onClose}>{cancel}</Button>
          <Button size={narrow ? 44 : 36} wide={narrow} variant={danger ? "danger" : "primary"} disabled={waiting} onClick={onConfirm}>{confirm}</Button>
        </div>
      </div>
    </Dialog>
  );
}
