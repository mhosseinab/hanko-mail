import { useApp } from "../../state";
import { Icon } from "../../ui/Icon";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { WorkLine } from "../../ui/WorkLine";
import { IDLE, useWork } from "./useWork";
import { WorkPopover } from "./WorkPopover";

/** The foot of a navigation: an account that needs attention, what goes on in the background (which opens as a list), or up to date (nothing, when `quiet`). Its height never changes. */
export function SyncStatus({ quiet }: { quiet?: boolean }) {
  const setDialog = useApp((s) => s.setDialog);
  const work = useWork();
  const { items, attention, said } = work;
  const first = items[0];
  return (
    <div ref={work.anchor} {...work.focus} className="relative flex h-11 shrink-0 flex-col justify-center">
      <span role="status" className="sr-only">{said || (quiet ? "" : IDLE)}</span>
      {attention && (
        <div className="flex h-[22px] items-center gap-2 px-3">
          <Icon name="info-circle" size={14} tone="danger" />
          <TextButton label={attention} truncate onClick={() => setDialog("settings", "accounts")} />
        </div>
      )}
      {first && <WorkLine title={first.title} count={first.count} others={items.length - 1} tight={!!attention} expanded={work.open} onClick={work.toggle} />}
      {!first && !attention && !quiet && (
        <div aria-hidden="true" className="flex items-center gap-2 px-3">
          <Icon name="check" size={14} />
          <Text variant="small" tone="secondary">{IDLE}</Text>
        </div>
      )}
      <WorkPopover work={work} placement="top-start" />
    </div>
  );
}
