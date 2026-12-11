import type { ReactNode } from "react";
import { IconButton } from "../ui/IconButton";

/** The top of a dialog (Figma 41:4094, 49:4363, 14:1892): title, optional tabs and actions, close. */
export function OverlayHeader({ title, tabs, actions, onClose, node, closeNode }: { title: string; tabs?: ReactNode; actions?: ReactNode; onClose: () => void; node?: string; closeNode?: string }) {
  return (
    <div data-node={node} className="flex w-full items-center gap-2 border-b border-border px-4 py-3">
      <h2 className="m-0 mr-3 text-heading text-primary">{title}</h2>
      {tabs}
      <span className="flex-1" />
      {actions}
      <IconButton icon="x" label="Close" onClick={onClose} node={closeNode} />
    </div>
  );
}
