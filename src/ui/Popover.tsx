import { autoUpdate, computePosition, flip, offset, shift, size, type Placement } from "@floating-ui/dom";
import { useEffect, useLayoutEffect, useRef, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";

// A surface that floats beside the control that opened it: bordered, radius 12, padding 8,
// the overlay shadow. Closed by escape or a click outside; focus goes back.
interface PopoverProps {
  /** The element it is placed against. */
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  placement?: Placement;
  /** Width in px; the design's popovers are 342 to 400 wide inside their padding. */
  width?: number;
  /** With no width: as wide as its content, but at least this. */
  minWidth?: number;
  /** The gap to the anchor in px (4). */
  gap?: number;
  label: string;
  role?: "dialog" | "menu" | "listbox";
  /** Drawn where it stands instead of floating (the design's frames of a popover on its own). */
  inline?: boolean;
  /** Centred over the dimmed window instead of beside the anchor (the event preview), its height
   * capped by the window; the anchor still counts as inside and gets the focus back. */
  centred?: boolean;
  /** No padding of its own: what it holds sets its own (the event summary, frame 36a). */
  flush?: boolean;
  children: ReactNode;
}

/** The open popovers, oldest first: Escape and a click outside reach only the newest one, so a menu
 * opened from a popover closes alone, and a click in it is not outside the popover beneath. */
const layers: HTMLElement[] = [];

export function Popover({ anchor, open, onClose, placement = "bottom-start", width, minWidth, gap = 4, label, role = "dialog", inline, centred, flush, children }: PopoverProps) {
  const panel = useRef<HTMLDivElement>(null);
  // Who had the focus before it opened, read while rendering: a field inside that takes the focus
  // on mount (autoFocus) does so before any effect runs.
  const opener = useRef<HTMLElement | null>(null);
  const wasOpen = useRef(false);
  if (open && !wasOpen.current && typeof document !== "undefined") opener.current = document.activeElement as HTMLElement | null;
  wasOpen.current = open;
  // The latest onClose, read when it fires: a new function on each render must not re-run the
  // effect below, which would put this popover back on top of one opened from it.
  const close = useRef(onClose);
  close.current = onClose;

  useLayoutEffect(() => {
    const a = anchor.current;
    const p = panel.current;
    if (!open || inline || centred || !a || !p) return;
    return autoUpdate(a, p, () =>
      void computePosition(a, p, { placement, strategy: "fixed", middleware: [
        offset(gap),
        flip(),
        // Slid sideways too: beside an anchor as wide as the window, it stays in the window.
        shift({ padding: 8, crossAxis: true }),
        // Never taller than the window has room for; a long list scrolls inside it.
        size({ padding: 8, apply: ({ availableHeight }) => {
          const max = Math.max(160, availableHeight);
          p.style.maxHeight = `${max}px`;
          // Only a list that really does not fit scrolls: a sub-pixel overflow would draw a track.
          p.style.overflowY = p.scrollHeight > max + 1 ? "auto" : "hidden";
        } }),
      ] }).then(({ x, y }) => {
        Object.assign(p.style, { left: `${x}px`, top: `${y}px` });
      }),
    );
  }, [open, anchor, placement, inline, centred, gap]);

  useEffect(() => {
    if (!open) return;
    const back = opener.current;
    // WebKitGTK draws the app's scrollbars above anything floating over them, so they fade while
    // one is open (counted: a popover can open from another).
    const html = document.documentElement;
    html.dataset.overlays = String(Number(html.dataset.overlays ?? 0) + 1);
    const own = panel.current;
    if (own) layers.push(own);
    const newest = () => !own || layers[layers.length - 1] === own;
    const onClose = () => close.current();
    // A window opened over this popover (asking first, or the event dialog) takes its own keys and clicks.
    const overUs = (t: EventTarget | null) => {
      const window = t instanceof Element ? t.closest("dialog[open]") : null;
      return !!window && !!own && !window.contains(own);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && newest() && !overUs(e.target)) {
        e.stopPropagation();
        // Inside a window, Escape would also close the window (its cancel is the key's default).
        if (own?.closest("dialog")) e.preventDefault();
        onClose();
      }
    };
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (overUs(t)) return;
      const above = own ? layers.slice(layers.indexOf(own) + 1) : [];
      if (!panel.current?.contains(t) && !anchor.current?.contains(t) && !above.some((p) => p.contains(t))) onClose();
    };
    document.addEventListener("keydown", onKey, true);
    document.addEventListener("mousedown", onDown, true);
    // A click inside the mail's frame never reaches this document; the window losing focus shows it.
    window.addEventListener("blur", onClose);
    return () => {
      const left = Number(html.dataset.overlays) - 1;
      if (left > 0) html.dataset.overlays = String(left);
      else delete html.dataset.overlays;
      if (own && layers.includes(own)) layers.splice(layers.indexOf(own), 1);
      window.removeEventListener("blur", onClose);
      document.removeEventListener("keydown", onKey, true);
      document.removeEventListener("mousedown", onDown, true);
      // Only once it has really gone (React's development double run also calls this cleanup).
      requestAnimationFrame(() => {
        // …and only when the focus went with it: another popover opened from this one keeps it.
        const lost = !document.activeElement || document.activeElement === document.body;
        if (!panel.current?.isConnected && lost && back?.isConnected) back.focus();
      });
    };
  }, [open, anchor]);

  if (!open) return null;
  const box = (
    <div
      ref={panel}
      role={role}
      aria-label={label}
      className={centred
        ? "fixed inset-0 z-50 m-auto flex h-fit max-h-[calc(100vh-48px)] max-w-[calc(100vw-48px)] flex-col overflow-hidden rounded-4 border border-border bg-surface shadow-overlay"
        : `${inline ? "relative" : "fixed z-50 max-w-[calc(100vw-16px)] [transform:translateZ(0)]"} flex flex-col ${flush ? "" : "gap-1 p-2"} rounded-4 border border-border bg-surface shadow-overlay`}
      style={inline || centred ? { width, minWidth } : { width, minWidth, left: 0, top: 0 }}
    >
      {children}
    </div>
  );
  // Inside a modal window the rest of the page is inert and drawn below it, so it opens there.
  if (inline) return box;
  // The dimmed window under a centred one: a click on it is a click outside.
  const shown = centred ? <><div aria-hidden="true" className="fixed inset-0 z-50 bg-scrim" />{box}</> : box;
  return createPortal(shown, anchor.current?.closest("dialog") ?? document.body);
}
