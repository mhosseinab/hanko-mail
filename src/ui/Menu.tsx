import { useEffect, useRef, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { Icon, type IconName } from "./Icon";
import { Popover } from "./Popover";

// A list of choices in a popover (Figma "Menu item" 25:2047, the snooze menu 31:3122): arrows move,
// enter chooses, escape closes. Items are 40 high, padding 12/8, gap 12, 18 px icons.

const ITEMS = '[role="menuitem"],[role="menuitemcheckbox"]';

interface MenuProps {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  label: string;
  /** A heading in the menu ("Snooze until", 31:3123). */
  title?: string;
  width?: number;
  node?: string;
  /** Drawn in place (a design frame of the menu alone). */
  inline?: boolean;
  /** Figma id of the title. */
  titleNode?: string;
  children: ReactNode;
}

export function Menu({ anchor, open, onClose, label, title, width = 360, node, inline, titleNode, children }: MenuProps) {
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (open) requestAnimationFrame(() => list.current?.querySelector<HTMLElement>(ITEMS)?.focus());
  }, [open]);
  const onKey = (e: KeyboardEvent) => {
    const items = [...(list.current?.querySelectorAll<HTMLElement>(ITEMS) ?? [])];
    const at = items.indexOf(document.activeElement as HTMLElement);
    const go = (i: number) => {
      e.preventDefault();
      items[(i + items.length) % items.length]?.focus();
    };
    if (e.key === "ArrowDown") go(at + 1);
    else if (e.key === "ArrowUp") go(at - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(items.length - 1);
  };
  return (
    <Popover anchor={anchor} open={open} onClose={onClose} label={label} role="menu" width={width} node={node} inline={inline}>
      <div ref={list} className="flex flex-col gap-1" onKeyDown={onKey}>
        {title && <span data-node={titleNode} className="flex h-9 items-center px-3 text-strong text-primary">{title}</span>}
        {children}
      </div>
    </Popover>
  );
}

interface MenuItemProps {
  label: string;
  icon?: IconName;
  hint?: string;
  selected?: boolean;
  onSelect: () => void;
  node?: string;
}

/** Rows are 40 high, 44 inside a narrow sheet (`TallRows`, R10). */
const ITEM = "flex h-10 group-data-[tall=true]/rows:h-11 w-full cursor-pointer items-center gap-3 rounded-3 px-3 text-left outline-none hover:bg-subtle focus-visible:bg-subtle";

export function MenuItem({ label, icon, hint, selected, onSelect, node }: MenuItemProps) {
  return (
    <button data-node={node} type="button" role="menuitem" aria-current={selected || undefined} onClick={onSelect} className={`${ITEM} ${selected ? "bg-selected" : ""}`}>
      {icon && <Icon name={icon} size={18} tone={selected ? "brand" : "secondary"} />}
      <span className={`min-w-0 flex-1 truncate text-primary ${selected ? "text-label" : "text-ui"}`}>{label}</span>
      {hint && <span className="text-small text-muted">{hint}</span>}
    </button>
  );
}

/** Items under a caption ("PERSONAL · GMAIL", 31:3182). */
export function MenuGroup({ title, node, children }: { title: string; node?: string; children: ReactNode }) {
  return (
    <div role="group" aria-label={title} className="flex flex-col gap-1">
      <span data-node={node} className="px-3 py-2 text-caption uppercase text-muted">
        {title}
      </span>
      {children}
    </div>
  );
}

/** A label with its colour, ticked when set (Figma 41:4136). Toggling keeps the menu open. */
interface LabelItemProps {
  label: string;
  /** The label's colour, as a token tone. */
  colour: "brand" | "success" | "warning" | "danger" | "ai" | "muted";
  checked: boolean;
  onToggle: () => void;
  node?: string;
}

const dots = { brand: "bg-brand", success: "bg-success", warning: "bg-warning", danger: "bg-danger", ai: "bg-ai-ink", muted: "bg-muted" };

export function LabelItem({ label, colour, checked, onToggle, node }: LabelItemProps) {
  return (
    <button data-node={node} type="button" role="menuitemcheckbox" aria-checked={checked} onClick={onToggle} className={ITEM}>
      <span className="flex size-[18px] shrink-0 items-center justify-center">
        <span className={`size-2.5 rounded-pill ${dots[colour]}`} />
      </span>
      <span className="min-w-0 flex-1 truncate text-ui text-primary">{label}</span>
      {checked && <Icon name="check" size={16} tone="brand" />}
    </button>
  );
}

/** Menu rows 44 high, for touch-sized sheets in a narrow window (R10, 43:4688). */
export function TallRows({ children }: { children: ReactNode }) {
  return (
    <div data-tall="true" className="group/rows contents">
      {children}
    </div>
  );
}
