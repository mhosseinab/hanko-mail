import { Icon } from "./Icon";

// The window's own buttons in the header (Figma "Window controls" 32:3131). macOS shows the
// system's; the dots here are the design's picture of them. Windows: 46×64 buttons. Linux: round 24.
export type Platform = "macos" | "windows" | "linux";

interface WindowControlsProps {
  platform: Platform;
  onMinimise: () => void;
  onMaximise: () => void;
  onClose: () => void;
  node?: string;
  /** Figma node of the macOS close dot, for the visual checks. */
  parts?: { close?: string };
}

const Min = () => <span className="block h-px w-2.5 bg-primary" />;
const Max = () => <span className="block size-[9px] rounded-[1px] border border-primary" />;

export function WindowControls({ platform, onMinimise, onMaximise, onClose, node, parts }: WindowControlsProps) {
  if (platform === "macos")
    return (
      <div data-node={node} className="flex items-center gap-2 pl-5 pr-1" aria-hidden>
        <span data-node={node && parts?.close} className="size-3 rounded-pill bg-danger" />
        <span className="size-3 rounded-pill bg-warning" />
        <span className="size-3 rounded-pill bg-success" />
      </div>
    );
  const win = platform === "windows";
  const btn = win ? "flex h-16 w-[46px] items-center justify-center hover:bg-subtle" : "flex size-6 items-center justify-center rounded-pill bg-subtle hover:bg-selected";
  const closeBtn = win ? `${btn} hover:bg-danger` : btn;
  return (
    <div data-node={node} className={win ? "flex" : "flex items-center gap-2 pl-1 pr-4"}>
      <button type="button" aria-label="Minimise" className={`${btn} cursor-pointer`} onClick={onMinimise}>
        <Min />
      </button>
      <button type="button" aria-label="Maximise" className={`${btn} cursor-pointer`} onClick={onMaximise}>
        <Max />
      </button>
      <button type="button" aria-label="Close" className={`${closeBtn} cursor-pointer`} onClick={onClose}>
        <Icon name="x" size={14} tone="primary" />
      </button>
    </div>
  );
}
