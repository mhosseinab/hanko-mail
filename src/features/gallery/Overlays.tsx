import { useRef, useState } from "react";
import { Button } from "../../ui/Button";
import { Dialog, Sheet } from "../../ui/Dialog";
import { LabelItem, Menu, MenuGroup, MenuItem } from "../../ui/Menu";
import { Popover } from "../../ui/Popover";
import { Stack } from "../../ui/Stack";
import { Text } from "../../ui/Text";
import { Toast, ToastLayer, type ToastData } from "../../ui/Toast";
import { Tooltip } from "../../ui/Tooltip";

// Menus, popovers, dialogs and toasts: the menu items and the toast where page 3:3 draws them
// (25:2047, 25:2032), and working examples below the page's content.
const noop = () => {};

export function Overlays() {
  const menuAnchor = useRef<HTMLSpanElement>(null);
  const popAnchor = useRef<HTMLSpanElement>(null);
  const [menu, setMenu] = useState(false);
  const [pop, setPop] = useState(false);
  const [dialog, setDialog] = useState(false);
  const [sheet, setSheet] = useState(false);
  const [labels, setLabels] = useState(["Work"]);
  const [toasts, setToasts] = useState<ToastData[]>([]);
  const toggle = (l: string) => setLabels((x) => (x.includes(l) ? x.filter((y) => y !== l) : [...x, l]));
  return (
    <>
      <div className="absolute left-[720px] top-[2320px]">
        <Stack direction="row" gap={4}>
          <div className="w-[280px]">
            <MenuItem icon="clock" label="Menu item" hint="Hint" onSelect={noop} node="25:2035" />
          </div>
          <div className="w-[280px]">
            <MenuItem icon="clock" label="Menu item" hint="Hint" selected onSelect={noop} node="25:2041" />
          </div>
        </Stack>
      </div>
      <div className="absolute left-[200px] top-[2300px]">
        <Toast text="Message sent." action="Undo" onAction={noop} node="25:2032" />
      </div>
      <div className="absolute left-[200px] top-[3100px] w-[1200px]">
        <Stack gap={4}>
          <Text variant="heading">Menus, popovers, dialogs, toasts</Text>
          <Stack direction="row" gap={3} align="center">
            <span ref={menuAnchor}>
              <Button iconStart="clock" onClick={() => setMenu(true)}>Snooze menu</Button>
            </span>
            <span ref={popAnchor}>
              <Button iconStart="folder" onClick={() => setPop(true)}>Label as</Button>
            </span>
            <Button onClick={() => setDialog(true)}>Open dialog</Button>
            <Button onClick={() => setSheet(true)}>Open sheet</Button>
            <Button onClick={() => setToasts((t) => [...t, { id: Date.now(), text: `Notice ${t.length + 1}`, action: { label: "Undo", run: noop } }])}>Add toast</Button>
            <Tooltip text="A tooltip">
              <Text tone="secondary">Point here</Text>
            </Tooltip>
          </Stack>
        </Stack>
      </div>
      <Menu anchor={menuAnchor} open={menu} onClose={() => setMenu(false)} label="Snooze" title="Snooze until">
        <MenuItem label="Later today" hint="18:00" onSelect={() => setMenu(false)} />
        <MenuItem label="Tomorrow" hint="Fri 08:00" onSelect={() => setMenu(false)} />
        <MenuItem label="Next week" hint="Mon 08:00" onSelect={() => setMenu(false)} />
      </Menu>
      <Popover anchor={popAnchor} open={pop} onClose={() => setPop(false)} label="Label as" role="dialog" width={400}>
        <MenuGroup title="Labels">
          {(["Work", "Personal", "Receipts"] as const).map((l, i) => (
            <LabelItem key={l} label={l} colour={(["brand", "success", "warning"] as const)[i]} checked={labels.includes(l)} onToggle={() => toggle(l)} />
          ))}
        </MenuGroup>
      </Popover>
      <Dialog open={dialog} onClose={() => setDialog(false)} label="Example dialog" width={520}>
        <div className="flex flex-col gap-4 p-6">
          <Text variant="heading">Example dialog</Text>
          <Stack direction="row" gap={2} justify="end">
            <Button onClick={() => setDialog(false)}>Cancel</Button>
            <Button variant="primary" onClick={() => setDialog(false)}>Got it</Button>
          </Stack>
        </div>
      </Dialog>
      <Sheet open={sheet} onClose={() => setSheet(false)} label="Example sheet">
        <div className="flex flex-col gap-4 p-6">
          <Text variant="heading">Example sheet</Text>
          <Button onClick={() => setSheet(false)}>Close</Button>
        </div>
      </Sheet>
      <ToastLayer toasts={toasts} onDismiss={(id) => setToasts((t) => t.filter((x) => x.id !== id))} onPause={noop} onResume={noop} />
    </>
  );
}
