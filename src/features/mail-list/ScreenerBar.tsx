import { useApp } from "../../state";
import { NoticeBar } from "../../patterns/NoticeBar";

// Above the inbox list (not in the Other tab): people who wrote for the first time wait in the Screener.
export function ScreenerBar() {
  const s = useApp();
  if (s.screenedCount === 0 || s.folderId === -12) return null;
  if (s.settings.focused_inbox === "on" && s.tab === "other") return null;
  const n = s.screenedCount;
  return <NoticeBar icon="door-enter" text={n === 1 ? "1 new sender is waiting" : `${n} new senders are waiting`} action={{ label: "Review", onClick: () => s.selectFolder(-12) }} />;
}
