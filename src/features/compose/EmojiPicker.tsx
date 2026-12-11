import { useState, type RefObject } from "react";
import { IconField } from "../../ui/IconField";
import { Popover } from "../../ui/Popover";
import { Text } from "../../ui/Text";
import { ToolButton } from "../../ui/ToolButton";

// The emoji pop-over: search by name, the ones used this session first, then the smileys.
const SMILEYS: [string, string][] = [
  ["😀", "grinning face"], ["😃", "grinning face with big eyes"], ["😄", "grinning face with smiling eyes"], ["😁", "beaming face"], ["😆", "grinning squinting face"],
  ["😅", "grinning face with sweat"], ["😂", "face with tears of joy"], ["🤣", "rolling on the floor laughing"], ["😭", "loudly crying face"], ["😉", "winking face"],
  ["😗", "kissing face"], ["😙", "kissing face with smiling eyes"], ["😚", "kissing face with closed eyes"], ["😘", "face blowing a kiss"], ["🥰", "smiling face with hearts"],
  ["😍", "smiling face with heart-eyes"], ["🤩", "star-struck"], ["🥳", "partying face"], ["🙃", "upside-down face"], ["🙂", "slightly smiling face"],
  ["🥲", "smiling face with tear"], ["🥹", "face holding back tears"], ["😊", "smiling face with smiling eyes"], ["☺️", "smiling face"], ["😌", "relieved face"],
  ["😔", "pensive face"], ["🤗", "hugging face"], ["🤔", "thinking face"], ["😐", "neutral face"], ["😴", "sleeping face"],
  ["😮", "face with open mouth"], ["😢", "crying face"], ["😡", "pouting face"], ["😎", "smiling face with sunglasses"], ["🤓", "nerd face"],
  ["👍", "thumbs up"], ["👎", "thumbs down"], ["👏", "clapping hands"], ["🙏", "folded hands"], ["👋", "waving hand"],
  ["🎉", "party popper"], ["❤️", "red heart"], ["🔥", "fire"], ["✅", "check mark button"], ["⭐", "star"],
];
const recent: [string, string][] = [];

export function EmojiPicker({ anchor, open, onClose, onPick }: { anchor: RefObject<HTMLElement | null>; open: boolean; onClose: () => void; onPick: (emoji: string) => void }) {
  const [q, setQ] = useState("");
  const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const found = SMILEYS.filter(([, name]) => words.every((w) => name.includes(w)));
  const pick = (e: [string, string]) => {
    recent.splice(0, recent.length, e, ...recent.filter((r) => r[0] !== e[0]).slice(0, 8));
    onPick(e[0]);
    onClose();
  };
  const grid = (list: [string, string][]) => (
    <div className="grid grid-cols-9">
      {list.map((e) => (
        <ToolButton key={e[0]} label={e[1]} glyph onClick={() => pick(e)}>{e[0]}</ToolButton>
      ))}
    </div>
  );
  return (
    <Popover anchor={anchor} open={open} onClose={onClose} label="Emoji" width={360} placement="top-start">
      <div className="flex flex-col gap-2 p-1">
        <span className="flex">
          <IconField icon="search" type="search" label="Search emoji" autoFocus round value={q} onChange={setQ} />
        </span>
        {!words.length && (<>
          <Text variant="caption" tone="secondary">RECENTLY USED</Text>
          {recent.length ? grid(recent) : <Text variant="ui" tone="secondary">No emoji used yet.</Text>}
          <Text variant="caption" tone="secondary">SMILEYS AND PEOPLE</Text>
        </>)}
        {found.length ? <div className="max-h-[180px] overflow-y-auto">{grid(found)}</div> : <Text variant="ui" tone="secondary">No emoji match.</Text>}
      </div>
    </Popover>
  );
}
