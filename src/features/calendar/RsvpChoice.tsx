import type { Rsvp } from "../../state";
import { Button } from "../../ui/Button";
import { Text } from "../../ui/Text";

const CHOICES: [Rsvp, string][] = [["accepted", "Yes"], ["tentative", "Maybe"], ["declined", "No"]];

/** "Going?" then Yes, Maybe and No on one row (frame 36a): the current answer is filled and ticked;
 * a choice answers the invitation. */
export function RsvpChoice({ response, onChoose }: { response: string | null; onChoose: (response: Rsvp) => void }) {
  return (
    <div className="flex items-center justify-between gap-3">
      <Text tone="secondary">Going?</Text>
      <div role="group" aria-label="Going?" className="flex gap-2">
        {CHOICES.map(([value, label]) => {
          const chosen = response === value;
          return <Button key={value} size={32} variant={chosen ? "primary" : "neutral"} iconEnd={chosen ? "check" : undefined} pressed={chosen} onClick={() => onChoose(value)}>{label}</Button>;
        })}
      </div>
    </div>
  );
}
