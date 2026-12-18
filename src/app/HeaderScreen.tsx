import { ScreenCaption } from "../design/ScreenCaption";
import type { Platform } from "../ui/WindowControls";
import { AppHeader } from "./AppHeader";

// The screens header-mac, header-windows and header-linux: the header per platform.
const CAPTIONS: Record<Platform, [string, string]> = {
  macos: ["macOS", "Close, minimise and zoom at the left, before the brand. Full screen hides them with the system’s own animation."],
  windows: ["Windows", "Minimise, maximise and close at the right edge, full header height, after the account avatar."],
  linux: ["Linux", "At the right by default. Which buttons appear, and on which side, follows the desktop’s setting (GNOME, KDE and others)."],
};


const noop = () => {};

export function HeaderScreen({ platform }: { platform: Platform }) {
  const [title, text] = CAPTIONS[platform];
  return (
    <div className="flex w-[1440px] flex-col gap-3">
      <ScreenCaption title={title} text={text} />
      <div className="contents">
        <AppHeader canAsk platform={platform} query="" onQuery={noop} onSubmit={noop} onAskHanko={noop} onSettings={noop} onAccount={noop} onWindow={noop} initials="AM" />
      </div>
    </div>
  );
}
