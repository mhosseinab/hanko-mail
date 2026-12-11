import { EmptyState } from "../../patterns/EmptyState";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { card, STATES } from "./states";

const noop = () => {};

/** The design's sheet of the twelve states, drawn with the wording the app uses. */
const CARDS: ReturnType<typeof card>[] = [
  card(STATES.inboxClear(), noop),
  card(STATES.aiOff(), noop),
  card(STATES.aiUnavailable(), noop),
  card(STATES.noAnswer(), noop),
  card(STATES.attention("Work"), noop),
  card(STATES.completed(4), noop),
  card(STATES.working("Summarizing 3 messages…"), noop),
  card(STATES.sent(10), noop),
  card(STATES.offline(), noop),
  card(STATES.nothingSelected(), noop),
  card(STATES.allSelected(50, 1284, "All inboxes"), noop),
  card(STATES.noResults("launch budget"), noop),
];

export function StatesBoard() {
  return (
    <Surface tone="canvas" scroll>
      <div className="flex w-[1280px] flex-col gap-6 p-9">
        <Text variant="title" as="h1">Small states, clear next steps</Text>
        <Text variant="body" tone="secondary" as="p">Mail stays usable when a list is empty, AI is off, or a connection needs attention.</Text>
        <div className="grid grid-cols-[389px_389px_389px] gap-x-5 gap-y-6">
          {CARDS.map((props, i) => (
            <div key={i} className="h-[340px]">
              <EmptyState {...props} />
            </div>
          ))}
        </div>
      </div>
    </Surface>
  );
}
