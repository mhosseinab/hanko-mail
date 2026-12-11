import { EmptyState } from "../../patterns/EmptyState";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { card, STATES } from "./states";

const noop = () => {};

/** The design's sheet of the twelve states (Figma 16:2031), drawn with the wording the app uses. */
const CARDS: [string, ReturnType<typeof card>, string][] = [
  ["16:2035", card(STATES.inboxClear(), noop), "16:2046"],
  ["16:2054", card(STATES.aiOff(), noop), "16:2064"],
  ["16:2070", card(STATES.aiUnavailable(), noop), "16:2081"],
  ["16:2088", card(STATES.noAnswer(), noop), "16:2099"],
  ["16:2105", card(STATES.attention("Work"), noop), "16:2116"],
  ["16:2122", card(STATES.completed(4), noop), "16:2134"],
  ["37:3979", card(STATES.working("Summarizing 3 messages…"), noop), "37:3987"],
  ["37:3997", card(STATES.sent(10), noop), "37:4005"],
  ["37:3988", card(STATES.offline(), noop), "37:3996"],
  ["46:7242", card(STATES.nothingSelected(), noop), "46:7250"],
  ["46:7269", card(STATES.allSelected(50, 1284, "All inboxes"), noop), "46:7277"],
  ["46:7278", card(STATES.noResults("launch budget"), noop), "46:7286"],
];

/** The tag, tile, title and text follow the card's id in the frame: +1, +3, then the two texts. */
const partsOf = (id: string, action: string) => {
  const [page, n] = id.split(":").map(Number);
  const a = Number(action.split(":")[1]);
  return { tag: `${page}:${n + 1}`, tile: `${page}:${n + 3}`, title: `${page}:${a - 3}`, text: `${page}:${a - 2}`, action };
};

export function StatesBoard() {
  return (
    <Surface tone="canvas" scroll node="16:2031">
      <div className="flex w-[1280px] flex-col gap-6 p-9">
        <Text variant="title" as="h1" node="16:2032">Small states, clear next steps</Text>
        <Text variant="body" tone="secondary" as="p" node="16:2033">Mail stays usable when a list is empty, AI is off, or a connection needs attention.</Text>
        <div className="grid grid-cols-[389px_389px_389px] gap-x-5 gap-y-6">
          {CARDS.map(([id, props, action]) => (
            <div key={id} className="h-[340px]">
              <EmptyState {...props} node={id} parts={partsOf(id, action)} />
            </div>
          ))}
        </div>
      </div>
    </Surface>
  );
}
