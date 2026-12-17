import { useEffect, useRef, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import type { Placement } from "@floating-ui/dom";
import { Icon, type IconName } from "./Icon";
import { Popover } from "./Popover";

// A list of choices in a popover ("Menu item", the snooze menu): arrows move,
// enter chooses, escape closes. Items are 40 high, padding 12/8, gap 12, 18 px icons.

const ITEMS = '[role="menuitem"],[role="menuitemcheckbox"],[role="menuitemradio"]';

interface MenuProps {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  label: string;
  /** A heading in the menu ("Snooze until"). */
  title?: string;
  width?: number;
  /** Where it opens against the anchor; below its start by default. */
  placement?: Placement;
  /** Drawn in place (a design frame of the menu alone). */
  inline?: boolean;
  /** As wide as its items need, but never narrower than this (a select's menu); replaces `width`. */
  minWidth?: number;
  /** The gap to the anchor in px; 4 by default, 6 under a select. */
  gap?: number;
  children: ReactNode;
}

export function Menu({ anchor, open, onClose, label, title, width = 360, placement, inline, minWidth, gap, children }: MenuProps) {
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
    <Popover anchor={anchor} open={open} onClose={onClose} label={label} role="menu" width={minWidth === undefined ? width : undefined} minWidth={minWidth} gap={gap} placement={placement} inline={inline}>
      <div ref={list} className="flex flex-col gap-1" onKeyDown={onKey}>
        {title && <span className="flex h-9 items-center px-3 text-strong text-primary">{title}</span>}
        {children}
      </div>
    </Popover>
  );
}

interface MenuItemProps {
  label: string;
  icon?: IconName;
  /** Grey text at the right end ("Mon 08:00"); in the accent colour while active or chosen. */
  hint?: string;
  /** The current choice: accent label and icon, on the accent-subtle fill, ticked at the right. */
  selected?: boolean;
  /** A second, grey line ("12 unread in All inboxes"); the row grows to fit. */
  detail?: string;
  /** Opens a submenu beside it ("Set a deadline", frame 6a): a chevron at the end, and while it is
   * open the row stays active. Its name ends in "…" for screen readers. */
  submenu?: "open" | "closed";
  /** The second line in the muted tone under a regular-weight label (the places of Send to, 12a). */
  quiet?: boolean;
  onSelect: () => void;
}

/** Rows are 40 high, 44 inside a narrow sheet (`TallRows`). The active row (pointer or keyboard)
 * takes the accent-subtle fill with its label, hint and icon in the accent colour (frames 2a, 3a, 5a). */
const ITEM = "group/item flex h-10 group-data-[tall=true]/rows:h-11 w-full cursor-pointer items-center gap-3 rounded-3 px-3 text-left text-primary outline-none hover:bg-selected focus-visible:bg-selected hover:text-brand-text focus-visible:text-brand-text";
const ACTIVE_ICON = "flex shrink-0 group-hover/item:[&_[data-icon]]:text-brand-text group-focus-visible/item:[&_[data-icon]]:text-brand-text";
const HINT = "shrink-0 text-small group-hover/item:text-brand-text group-focus-visible/item:text-brand-text";

export function MenuItem({ label, icon, hint, selected, detail, submenu, quiet, onSelect }: MenuItemProps) {
  const lit = selected || submenu === "open";
  return (
    <button type="button" role="menuitem" aria-current={selected || undefined} aria-label={submenu && `${label}…`} aria-haspopup={submenu && "menu"} aria-expanded={submenu && submenu === "open"} onClick={onSelect} className={`${ITEM} ${lit ? "bg-selected text-brand-text!" : ""} ${detail ? "h-auto! min-h-10 py-2" : ""}`}>
      {icon && <span className={ACTIVE_ICON}><Icon name={icon} size={18} tone={lit ? "brand" : "secondary"} /></span>}
      <span className="flex min-w-0 flex-1 flex-col">
        <span className={`truncate ${selected || (detail && !quiet) ? "text-label" : "text-ui"}`}>{label}</span>
        {detail && <span className={`truncate text-small ${lit ? "text-brand-text" : quiet ? "text-muted group-hover/item:text-brand-text group-focus-visible/item:text-brand-text" : "text-secondary"}`}>{detail}</span>}
      </span>
      {hint && <span className={`${HINT} ${selected ? "text-brand-text" : "text-muted"}`}>{hint}</span>}
      {selected && <Icon name="check" size={18} tone="brand" />}
      {submenu && <span className={ACTIVE_ICON}><Icon name="chevron-right" size={16} tone={lit ? "brand" : "secondary"} /></span>}
    </button>
  );
}

/** One choice of several (Filter: Unread), ticked when it is the current one. */
export function ChoiceItem({ label, checked, onSelect }: { label: string; checked: boolean; onSelect: () => void }) {
  return (
    <button type="button" role="menuitemradio" aria-checked={checked} onClick={onSelect} className={ITEM}>
      <span className={`min-w-0 flex-1 truncate text-primary ${checked ? "text-label" : "text-ui"}`}>{label}</span>
      {checked && <Icon name="check" size={16} tone="brand" />}
    </button>
  );
}

/** A caption over a few choices ("Sort by"), and a line between groups. */
export function MenuCaption({ text }: { text: string }) {
  return <span className="px-3 pt-1 text-small text-secondary">{text}</span>;
}
export function MenuDivider() {
  return <div role="separator" className="my-1 h-px bg-border" />;
}

/** Items under a caption ("PERSONAL · GMAIL"). */
export function MenuGroup({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div role="group" aria-label={title} className="flex flex-col gap-1">
      <span className="px-3 py-2 text-caption uppercase text-muted">
        {title}
      </span>
      {children}
    </div>
  );
}

/** A titled section after a line ("Remind me if no reply", frame 5a): small caps, muted. */
export function MenuSection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div role="group" aria-label={title} className="flex flex-col gap-1 border-t border-border pt-1">
      <span className="px-3 pt-2 pb-1 text-caption uppercase text-muted">{title}</span>
      {children}
    </div>
  );
}

/** A label with its colour, ticked when set. Toggling keeps the menu open. */
interface LabelItemProps {
  label: string;
  /** The label's colour, as a token tone. */
  colour: "brand" | "success" | "warning" | "danger" | "ai" | "muted";
  checked: boolean;
  onToggle: () => void;
}

const dots = { brand: "bg-brand", success: "bg-success", warning: "bg-warning", danger: "bg-danger", ai: "bg-ai-ink", muted: "bg-muted" };

export function LabelItem({ label, colour, checked, onToggle }: LabelItemProps) {
  return (
    <button type="button" role="menuitemcheckbox" aria-checked={checked} onClick={onToggle} className={ITEM}>
      <span className="flex size-[18px] shrink-0 items-center justify-center">
        <span className={`size-2.5 rounded-pill ${dots[colour]}`} />
      </span>
      <span className="min-w-0 flex-1 truncate text-ui text-primary">{label}</span>
      {checked && <Icon name="check" size={16} tone="brand" />}
    </button>
  );
}

/** Menu rows 44 high, for touch-sized sheets in a narrow window. */
export function TallRows({ children }: { children: ReactNode }) {
  return (
    <div data-tall="true" className="group/rows contents">
      {children}
    </div>
  );
}
