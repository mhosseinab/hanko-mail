import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Text } from "../../ui/Text";

export interface Ask {
  title: string;
  text: string;
  /** What the button that answers nothing says; "Cancel" when not given. */
  cancel?: string;
  /** The answers, the last one the main action; the cancel button comes first and does nothing. */
  choices: { label: string; run: () => void }[];
}

/** A short question over the event dialog or the details: discard the changes, which events of a
 * series a change or a delete reaches, or whether to delete. Escape or Cancel answers nothing. */
export function EventQuestion({ ask, onCancel }: { ask: Ask | null; onCancel: () => void }) {
  return (
    <Dialog open={ask !== null} onClose={onCancel} label={ask?.title ?? ""} width={420}>
      {ask && (
        <div className="flex flex-col gap-4 p-6">
          <Text variant="heading" as="h2">{ask.title}</Text>
          <Text tone="secondary">{ask.text}</Text>
          <div className="flex flex-wrap justify-end gap-2">
            <Button variant="subtle" onClick={onCancel}>{ask.cancel ?? "Cancel"}</Button>
            {ask.choices.map((c, i) => (
              <Button key={c.label} variant={i === ask.choices.length - 1 ? "primary" : "neutral"} onClick={() => (onCancel(), c.run())}>{c.label}</Button>
            ))}
          </div>
        </div>
      )}
    </Dialog>
  );
}

/** "This event" or "All events": what a change to, or the delete of, a repeating event reaches. */
export const scopeAsk = (verb: "Change" | "Delete", run: (scope: "this" | "series") => void): Ask => ({
  title: `${verb} repeating event`,
  text: verb === "Change" ? "Change only this event, or every event in the series?" : "Delete only this event, or every event in the series?",
  choices: [
    { label: "This event", run: () => run("this") },
    { label: "All events", run: () => run("series") },
  ],
});
