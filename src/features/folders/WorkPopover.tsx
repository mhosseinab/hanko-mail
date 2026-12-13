import { WorkList } from "../../patterns/WorkList";
import { Popover } from "../../ui/Popover";
import { IDLE, type useWork } from "./useWork";

/** All that goes on in the background, opened from its line or its ring. */
export function WorkPopover({ work, placement }: { work: ReturnType<typeof useWork>; placement: "top-start" | "bottom-end" }) {
  return (
    <Popover anchor={work.anchor} open={work.open} onClose={work.close} placement={placement} width={320} label="In the background">
      <WorkList title="In the background" items={work.items} none={work.attention ?? IDLE} />
    </Popover>
  );
}
