import type { ReactNode, Ref } from "react";
import { Avatar } from "../ui/Avatar";
import { BrandMark } from "../ui/BrandMark";
import { Button } from "../ui/Button";
import { IconButton } from "../ui/IconButton";
import { SearchField } from "../ui/SearchField";
import { Surface } from "../ui/Surface";
import { Text } from "../ui/Text";
import { WindowControls, type Platform } from "../ui/WindowControls";
import { backend } from "../backend";

// The header, which is also the window's title bar. Its empty parts drag the window; a double-click maximises (Tauri's drag region).

interface AppHeaderProps {
  canAsk: boolean;
  /** "none" draws no window buttons (the design's generic frames). */
  platform: Platform | "none";
  query: string;
  onQuery: (q: string) => void;
  onSubmit: (q: string) => void;
  onEscape?: () => void;
  onAskHanko: () => void;
  onSettings: () => void;
  onAccount: () => void;
  initials: string;
  onWindow: (action: "minimise" | "maximise" | "close") => void;
  searchRef?: Ref<HTMLInputElement>;
  /** Below 700 px: the mark without the name, Ask Hanko as an icon (until the narrow header of). */
  compact?: boolean;
  /** The Mail | Calendar switch, when no sidebar shows it (two panes). */
  viewSwitch?: ReactNode;
  /** Background work, where the folders that show it are not on screen. */
  work?: ReactNode;
}

export function AppHeader(p: AppHeaderProps) {
  const controls = p.platform !== "none" && (
    <WindowControls platform={p.platform} native={backend.real} onMinimise={() => p.onWindow("minimise")} onMaximise={() => p.onWindow("maximise")} onClose={() => p.onWindow("close")} />
  );
  const mac = p.platform === "macos";
  const right = p.platform === "windows" || p.platform === "linux" ? "" : "pr-5";
  // With the switch beside it, the mark drops the name as in a narrow window, so the search keeps its room.
  const markOnly = p.compact || !!p.viewSwitch;
  return (
    <div className="h-16 w-full shrink-0">
    <Surface tone="canvas">
    <header data-tauri-drag-region className={`flex h-16 w-full items-center gap-3 ${right}`}>
      {mac && controls}
      <div data-tauri-drag-region className={`flex h-10 shrink-0 items-center gap-2.5 py-1 ${markOnly ? "pl-4" : mac ? "pl-3 pr-6" : "w-[208px] px-6"}`}>
        <BrandMark size={28} />
        {!markOnly && <Text variant="heading">HankoMail</Text>}
      </div>
      {p.viewSwitch}
      <div className={`w-[620px] shrink ${p.viewSwitch ? "min-w-[120px]" : "min-w-0"} ${p.compact ? "overflow-hidden" : ""}`}>
        <SearchField ref={p.searchRef} value={p.query} onChange={p.onQuery} onSubmit={p.onSubmit} onEscape={p.onEscape} placeholder={p.canAsk ? "Search mail or ask a question" : "Search mail"} />
      </div>
      <span data-tauri-drag-region className="min-w-0 flex-1 self-stretch" />
      {p.work}
      {/* With the switch beside the mark, Ask Hanko keeps only its icon to leave the search room. */}
      {p.compact || p.viewSwitch ? (
        <IconButton icon="sparkles" label="Ask Hanko" onClick={p.onAskHanko} />
      ) : (
        <Button variant="subtle" iconStart="sparkles" onClick={p.onAskHanko} width={124}>Ask Hanko</Button>
      )}
      <IconButton icon="settings" label="Settings" onClick={p.onSettings} />
      <Avatar initials={p.initials} onClick={p.onAccount} label="Account" />
      {!mac && controls}
    </header>
    </Surface>
    </div>
  );
}
