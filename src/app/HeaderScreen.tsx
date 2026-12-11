import { ScreenCaption } from "../design/ScreenCaption";
import type { Platform } from "../ui/WindowControls";
import { AppHeader, type AppHeaderProps } from "./AppHeader";

// The screens header-mac, header-windows and header-linux (frame 33:4115): the header per platform.
const CAPTIONS: Record<Platform, [string, string]> = {
  macos: ["macOS", "Close, minimise and zoom at the left, before the brand. Full screen hides them with the system’s own animation."],
  windows: ["Windows", "Minimise, maximise and close at the right edge, full header height, after the account avatar."],
  linux: ["Linux", "At the right by default. Which buttons appear, and on which side, follows the desktop’s setting (GNOME, KDE and others)."],
};

const NODES: Record<Platform, AppHeaderProps["nodes"]> = {
  macos: { header: "33:4123", controls: "33:4137", brand: "33:4124", mark: "33:4125", name: "33:4126", search: "33:4127", searchText: "33:4129", hint: "33:4130", ask: "33:4133", settings: "33:4134", avatar: "33:4136" },
  windows: { header: "33:4151", controls: "33:4165", brand: "33:4152", mark: "33:4153", name: "33:4154", search: "33:4155", searchText: "33:4157", hint: "33:4158", ask: "33:4161", settings: "33:4162", avatar: "33:4164" },
  linux: { header: "33:4182", controls: "33:4196", brand: "33:4183", mark: "33:4184", name: "33:4185", search: "33:4186", searchText: "33:4188", hint: "33:4189", ask: "33:4192", settings: "33:4193", avatar: "33:4195" },
};

const noop = () => {};

export function HeaderScreen({ platform }: { platform: Platform }) {
  const [title, text] = CAPTIONS[platform];
  return (
    <div className="flex w-[1440px] flex-col gap-3">
      <ScreenCaption title={title} text={text} />
      <div className="contents">
        <AppHeader platform={platform} query="" onQuery={noop} onSubmit={noop} onAskHanko={noop} onSettings={noop} onAccount={noop} onWindow={noop} initials="AM" nodes={NODES[platform]} />
      </div>
    </div>
  );
}
