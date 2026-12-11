import type { Ref } from "react";
import { Avatar } from "../ui/Avatar";
import { BrandMark } from "../ui/BrandMark";
import { Button } from "../ui/Button";
import { IconButton } from "../ui/IconButton";
import { SearchField } from "../ui/SearchField";
import { Surface } from "../ui/Surface";
import { Text } from "../ui/Text";
import { WindowControls, type Platform } from "../ui/WindowControls";

// The header, which is also the window's title bar (Figma 7:148; per platform 33:4119, 33:4147,
// 33:4178). Its empty parts drag the window; a double-click maximises (Tauri's drag region).

export interface AppHeaderProps {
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
  /** Below 700 px: the mark without the name, Ask Hanko as an icon (until the narrow header of R6-2). */
  compact?: boolean;
  /** Figma ids of the parts, for the visual checks of each frame. */
  nodes?: Partial<Record<"header" | "controls" | "brand" | "mark" | "name" | "search" | "searchIcon" | "searchText" | "hint" | "ask" | "settings" | "avatar", string>>;
}

export function AppHeader(p: AppHeaderProps) {
  const n = p.nodes ?? {};
  const controls = p.platform !== "none" && (
    <WindowControls platform={p.platform} node={n.controls} onMinimise={() => p.onWindow("minimise")} onMaximise={() => p.onWindow("maximise")} onClose={() => p.onWindow("close")} />
  );
  const mac = p.platform === "macos";
  const right = p.platform === "windows" || p.platform === "linux" ? "" : "pr-5";
  return (
    <div className="h-16 w-full shrink-0">
    <Surface tone="canvas" node={n.header}>
    <header data-tauri-drag-region className={`flex h-16 w-full items-center gap-3 ${right}`}>
      {mac && controls}
      <div data-node={n.brand} data-tauri-drag-region className={`flex h-10 shrink-0 items-center gap-2.5 py-1 ${p.compact ? "pl-4" : mac ? "pl-3 pr-6" : "w-[208px] px-6"}`}>
        <BrandMark size={28} node={n.mark} />
        {!p.compact && <Text variant="heading" node={n.name}>HankoMail</Text>}
      </div>
      <div className={`w-[620px] min-w-0 shrink ${p.compact ? "overflow-hidden" : ""}`}>
        <SearchField ref={p.searchRef} value={p.query} onChange={p.onQuery} onSubmit={p.onSubmit} onEscape={p.onEscape} placeholder="Search mail or ask a question" node={n.search} parts={{ icon: n.searchIcon, text: n.searchText, hint: n.hint }} />
      </div>
      <span data-tauri-drag-region className="min-w-0 flex-1 self-stretch" />
      {p.compact ? (
        <IconButton icon="sparkles" label="Ask Hanko" onClick={p.onAskHanko} />
      ) : (
        <Button variant="subtle" iconStart="sparkles" onClick={p.onAskHanko} node={n.ask} width={124}>Ask Hanko</Button>
      )}
      <IconButton icon="settings" label="Settings" onClick={p.onSettings} node={n.settings} />
      <Avatar initials={p.initials} node={n.avatar} onClick={p.onAccount} label="Account" />
      {!mac && controls}
    </header>
    </Surface>
    </div>
  );
}
