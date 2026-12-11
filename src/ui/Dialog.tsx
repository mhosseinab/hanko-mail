import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";

const FOCUSABLE = 'button:not([disabled]),[href],input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])';

/** Keeps tab inside the window: past the last control it goes to the first, and back. */
function trapTab(e: KeyboardEvent<HTMLDialogElement>) {
  if (e.key !== "Tab") return;
  const items = [...e.currentTarget.querySelectorAll<HTMLElement>(FOCUSABLE)];
  if (items.length === 0) return;
  const first = items[0];
  const last = items[items.length - 1];
  const inside = e.currentTarget.contains(document.activeElement);
  if (e.shiftKey && (document.activeElement === first || !inside)) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && (document.activeElement === last || !inside)) {
    e.preventDefault();
    first.focus();
  }
}

// A modal window (D11, D28, D30, D31): the rest of the app is inert, tab stays inside,
// escape closes, and focus goes back to what opened it. `sheet` rises from the bottom
// on narrow windows (R10, R11) with the same behaviour.
interface DialogProps {
  open: boolean;
  onClose: () => void;
  /** The accessible name. */
  label: string;
  /** Width of the window in px; a sheet takes the full width. */
  width?: number;
  sheet?: boolean;
  /** The whole window, for narrow layouts (R09). */
  full?: boolean;
  node?: string;
  /** A sheet's scrim as an element of its own, for the narrow frames' checks (43:4682). */
  scrimNode?: string;
  children: ReactNode;
}

export function Dialog({ open, onClose, label, width = 640, sheet = false, full = false, node, scrimNode, children }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (!open || !d) return;
    const opener = document.activeElement as HTMLElement | null;
    d.showModal();
    return () => {
      d.close();
      opener?.focus?.();
    };
  }, [open]);
  if (!open) return null;
  const place = full ? "m-0 h-screen max-h-none w-screen max-w-none border-0" : sheet ? "mt-auto mb-0 w-full max-w-none rounded-t-6 border-x-0 border-b-0" : "m-auto rounded-4";
  return (
    <>
    {/* A sheet's scrim is drawn under the dialog's top layer: black at 40 %, as Figma draws it. */}
    {sheet && <div data-node={scrimNode} aria-hidden="true" className="fixed inset-0 z-50 bg-shade opacity-40" />}
    <dialog
      ref={ref}
      data-node={node}
      aria-label={label}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onKeyDown={trapTab}
      onClick={(e) => e.target === e.currentTarget && onClose()}
      className={`overflow-hidden border border-border bg-surface p-0 text-primary shadow-overlay ${sheet ? "backdrop:bg-transparent" : "backdrop:bg-scrim"} ${place}`}
      style={sheet || full ? undefined : { width, maxWidth: "100vw", maxHeight: "100vh" }}
    >
      {children}
    </dialog>
    </>
  );
}

/** The same window from the bottom, for narrow layouts. */
export function Sheet(props: Omit<DialogProps, "sheet" | "width">) {
  return <Dialog {...props} sheet />;
}
