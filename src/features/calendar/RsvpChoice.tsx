import type { Rsvp } from "../../state";
import { PanelSection } from "../../patterns/EventPanel";
import { ChoiceChip } from "../../ui/ChoiceChip";

const CHOICES: [Rsvp, string][] = [["accepted", "Yes"], ["tentative", "Maybe"], ["declined", "No"]];

/** "Going?" with Yes, Maybe and No (frame 35): the current answer is pressed; a choice answers the invitation. */
export function RsvpChoice({ response, onChoose }: { response: string | null; onChoose: (response: Rsvp) => void }) {
  return (
    <PanelSection label="Going?" caption="GOING?">
      <div role="group" aria-label="Going?" className="flex gap-2">
        {CHOICES.map(([value, label]) => <ChoiceChip key={value} label={label} chosen={response === value} onClick={() => onChoose(value)} />)}
      </div>
    </PanelSection>
  );
}
