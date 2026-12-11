import { useEffect, useState, type RefObject } from "react";
import { Button } from "../../ui/Button";
import { IconField } from "../../ui/IconField";
import { Popover } from "../../ui/Popover";

// Gmail's link pop-over: the text shown, and the address it opens. A bare "site.example/page"
// becomes https://…, an address with @ becomes mailto:.
const linkHref = (raw: string): string | null => {
  const t = raw.trim();
  if (/^(https?:\/\/\S+\.\S+|mailto:\S+@\S+)$/i.test(t)) return t;
  if (/^[^\s@/]+@[^\s@]+\.[^\s@]+$/.test(t)) return `mailto:${t}`;
  if (/^[^\s@]+\.[a-z]{2,}(\/\S*)?$/i.test(t)) return `https://${t}`;
  return null;
};

export function LinkPopover({ anchor, open, onClose, selected, onApply }: { anchor: RefObject<HTMLElement | null>; open: boolean; onClose: () => void; selected: string; onApply: (text: string, href: string) => void }) {
  const [text, setText] = useState("");
  const [href, setHref] = useState("");
  useEffect(() => {
    if (open) (setText(selected), setHref(""));
  }, [open]);
  const ok = linkHref(href);
  const apply = () => ok && (onApply(text.trim(), ok), onClose());
  return (
    <Popover anchor={anchor} open={open} onClose={onClose} label="Link" width={340} placement="top-start">
      <div className="flex flex-col gap-2 p-1">
        <span className="flex"><IconField icon="list" label="Text" value={text} onChange={setText} autoFocus={!selected} onEnter={apply} /></span>
        <span className="flex items-center gap-2">
          <IconField icon="link" label="Link" placeholder="Type or paste a link" value={href} onChange={setHref} autoFocus={!!selected} onEnter={apply} />
          <Button variant="subtle" size={32} disabled={!ok} onClick={apply}>Apply</Button>
        </span>
      </div>
    </Popover>
  );
}
