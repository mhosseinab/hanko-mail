import { useRef, useState, type RefObject } from "react";
import { LANGUAGES, languagesFor } from "../../lib/languages";
import { Picker } from "../../patterns/Picker";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { IconButton } from "../../ui/IconButton";
import { MenuItem } from "../../ui/Menu";
import { Popover } from "../../ui/Popover";
import { Text } from "../../ui/Text";

// Translate, beside Summarize on the sender line (or one full-width button in a narrow window).
// With a language saved in Settings it translates at once; otherwise it asks which language.
// Once a message is translated it stays, and asks again, to retry or pick another language.

export function TranslateButton({ messageId, warned, narrow }: { messageId: number; warned: boolean; narrow?: boolean }) {
  const s = useApp();
  const anchor = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  if (s.settings.ai_consent !== "yes" || s.settings.ai_translate === "off" || s.translations[messageId]?.busy) return null;
  const saved = s.translations[messageId] ? "" : (s.settings.ai_translate_to ?? "");
  const go = () => (saved && LANGUAGES.some((l) => l.name === saved) ? void s.translate(messageId, warned, saved) : setOpen(true));
  return (
    <span ref={anchor} className={narrow ? "flex w-full" : "flex"}>
      {narrow ? (
        <Button size={44} wide iconStart="world" label="Translate this message" onClick={go}>Translate</Button>
      ) : (
        <IconButton icon="world" label="Translate this message" onClick={go} />
      )}
      {open && <TranslatePicker anchor={anchor} onClose={() => setOpen(false)} onChoose={(to) => void s.translate(messageId, warned, to)} />}
    </span>
  );
}

interface TranslatePickerProps {
  anchor: RefObject<HTMLElement | null>;
  onClose: () => void;
  onChoose: (to: string) => void;
}

function TranslatePicker({ anchor, onClose, onChoose }: TranslatePickerProps) {
  const setSetting = useApp((s) => s.setSetting);
  const [query, setQuery] = useState("");
  const all = languagesFor(navigator.language);
  const [chosen, setChosen] = useState(all[0]!.name);
  const [always, setAlways] = useState(false);
  const q = query.trim().toLowerCase();
  const shown = all.filter((l) => !q || l.name.toLowerCase().includes(q) || l.own.toLowerCase().includes(q));
  const translate = (to: string) => {
    onClose();
    if (always) void setSetting("ai_translate_to", to);
    onChoose(to);
  };
  const label = `Always translate into ${chosen} without asking`;
  return (
    <Popover anchor={anchor} open onClose={onClose} label="Translate this message" role="dialog" width={400} placement="bottom-end">
      <Picker label="Translate into" placeholder="Search languages" query={query} onQuery={setQuery} onSubmit={() => shown[0] && translate(shown[0].name)} framed={false}>
        {shown.map((l) => (
          <MenuItem key={l.code} label={l.name} detail={l.own === l.name ? undefined : l.own} selected={l.name === chosen} onSelect={() => setChosen(l.name)} />
        ))}
      </Picker>
      <div className="flex flex-col gap-2 p-2">
        <div className="flex items-center gap-2">
          <Checkbox checked={always} onChange={setAlways} label={label} />
          <Text>{label}</Text>
        </div>
        <Text variant="small" tone="muted">You can change this in Settings › AI & privacy.</Text>
        <div className="flex justify-end gap-2">
          <Button variant="subtle" onClick={onClose}>Cancel</Button>
          <Button variant="primary" onClick={() => translate(chosen)}>Translate</Button>
        </div>
      </div>
    </Popover>
  );
}
