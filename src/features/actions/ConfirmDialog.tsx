import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Text } from "../../ui/Text";

/** The question asked before acting on many messages at once: how many, and what happens. */
export function ConfirmDialog() {
  const c = useApp((s) => s.confirming);
  const answer = useApp((s) => s.answerConfirm);
  return (
    <Dialog open={c !== null} onClose={() => answer(false)} label={c?.title ?? "Confirm"} width={440}>
      {c && (
        <div className="flex flex-col gap-4 p-6">
          <Text variant="heading" as="h2">{c.title}</Text>
          <Text tone="secondary">{c.detail}</Text>
          <div className="flex justify-end gap-2">
            <Button onClick={() => answer(false)}>Cancel</Button>
            <Button variant="danger" iconStart="trash" onClick={() => answer(true)}>{c.action}</Button>
          </div>
        </div>
      )}
    </Dialog>
  );
}
