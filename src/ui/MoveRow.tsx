import type { ReactNode } from "react";
import { Icon } from "./Icon";

/** One person in a move card: avatar, name (with the priority icon), subject, and what is on the right. */
export function MoveRow({ initials, name, subject, priority, meta, metaTone = "muted", before, end, onOpen }: { initials: string; name: string; subject: string; priority?: boolean; meta: string; metaTone?: "muted" | "warning"; /** Shown before the meta (the wait dots). */ before?: ReactNode; end?: ReactNode; onOpen: () => void }) {
  return (
    <div className="flex h-16 items-center gap-3">
      <button type="button" onClick={onOpen} className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 text-left">
        <span className="flex size-9 shrink-0 items-center justify-center rounded-pill bg-avatar text-small text-brand-text">{initials}</span>
        <span className="flex min-w-0 flex-col">
          <span className="flex items-center gap-1 text-label text-primary">{priority && <Icon name="user-star" size={16} tone="brand" />}{name}</span>
          <span className="truncate text-small text-secondary">{subject}</span>
        </span>
      </button>
      {before}
      <span className={`shrink-0 text-small ${metaTone === "warning" ? "text-warning" : "text-muted"}`}>{meta}</span>
      {end}
    </div>
  );
}

/** Days since a message was sent, as dots up to the reminder; amber once it fired. */
export function WaitDots({ days, of, fired }: { days: number; of: number; fired: boolean }) {
  // At most a week of dots; a longer wait fills them in proportion (the row's meta has the days).
  const dots = Math.min(of, 7), lit = Math.round((days / Math.max(of, 1)) * dots);
  return (
    <span aria-label={`${days} of ${of} days`} className="flex gap-1.5">
      {Array.from({ length: dots }, (_, i) => <span key={i} className={`size-2 rounded-pill ${i < lit ? (fired ? "bg-warning" : "bg-brand") : "bg-subtle"}`} />)}
    </span>
  );
}
