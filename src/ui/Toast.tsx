import type { ReactNode } from "react";

// A short notice at the bottom centre (Figma "Toast" 25:2032, frame 25): the inverse colours,
// radius 12, padding 16/12, gap 16; one optional action. At most three are shown.
export interface ToastData {
  id: number;
  text: string;
  action?: { label: string; run: () => void };
  node?: string;
}

export function Toast({ text, action, onAction, node, children }: { text: string; action?: string; onAction?: () => void; node?: string; children?: ReactNode }) {
  return (
    <div data-node={node} role="status" className="flex w-fit items-center gap-4 rounded-4 bg-primary px-4 py-3">
      <span className="text-ui text-surface">{text}</span>
      {children}
      {action && (
        <button type="button" onClick={onAction} className="cursor-pointer text-strong text-surface outline-none hover:underline focus-visible:underline">
          {action}
        </button>
      )}
    </div>
  );
}

interface ToastLayerProps {
  toasts: ToastData[];
  onDismiss: (id: number) => void;
  /** The pointer is over a toast: its timer stops until `onResume`. */
  onPause: (id: number) => void;
  onResume: (id: number) => void;
  /** Where the stack sits: the window's bottom centre, or a pane's (px from the window's edges). */
  place?: { left: number; right: number; bottom: number };
}

export function ToastLayer({ toasts, onDismiss, onPause, onResume, place }: ToastLayerProps) {
  return (
    <div aria-live="polite" className="pointer-events-none fixed inset-x-0 bottom-6 z-50 flex flex-col items-center gap-2" style={place}>
      {toasts.slice(-3).map((t) => (
        <div key={t.id} className="pointer-events-auto" onMouseEnter={() => onPause(t.id)} onMouseLeave={() => onResume(t.id)}>
          <Toast
            text={t.text}
            node={t.node}
            action={t.action?.label}
            onAction={() => {
              t.action?.run();
              onDismiss(t.id);
            }}
          />
        </div>
      ))}
    </div>
  );
}
