import { Dialog } from "../../ui/Dialog";
import { Kbd } from "../../ui/Kbd";
import { IconButton } from "../../ui/IconButton";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { GROUPS, shortcutRows, type ShortcutBinding } from "./rows";

// Keyboard shortcuts, opened by "?". The rows come from the key table.

export function ShortcutList({ open, onClose, bindings, mac = false }: { open: boolean; onClose: () => void; bindings: ShortcutBinding[]; mac?: boolean }) {
  const group = (g: ShortcutBinding["group"], title: string) => (
    <section key={g} aria-label={title} className="flex flex-col gap-1">
      <span className="-mb-1 flex h-5 items-start"><Text variant="caption" tone="muted">{title.toUpperCase()}</Text></span>
      {shortcutRows(bindings, g).map((r) => (
        <div key={r.label} className="flex h-8 items-center gap-2">
          <span className="min-w-0 flex-1 truncate"><Text>{r.label}</Text></span>
          {r.keys.map((k, i) => [
            // "or" only where a chord could run into the next keys ("Shift R or A"); single keys stand apart.
            i > 0 && r.keys.some((x) => x.length > 1) && <Text key={`or${i}`} variant="small" tone="muted">or</Text>,
            <Kbd key={k.join("+")} on="surface" keys={mac ? k.map((x) => (x === "Ctrl" ? "⌘" : x)) : k} />,
          ])}
        </div>
      ))}
    </section>
  );
  const [list, ...rest] = GROUPS;
  return (
    <Dialog open={open} onClose={onClose} label="Keyboard shortcuts" width={680}>
      <div className="flex h-[60px] items-center justify-between px-6">
        <Text variant="title" as="h2">Keyboard shortcuts</Text>
        <IconButton icon="x" label="Close" onClick={onClose} />
      </div>
      <div className="flex gap-10 px-6 pb-6 pt-2">
        <div className="flex w-[295px] flex-col">{group(list[0], list[1])}</div>
        <div className="flex w-[295px] flex-col gap-5">{rest.map(([g, t]) => group(g, t))}</div>
      </div>
      <div className="h-[43px]">
        <Surface tone="surface" line="top">
          <div className="grid size-full items-center px-6">
            <Text variant="small" tone="muted">{mac ? "⌘ stands for the Command key." : "On a Mac, use ⌘ in place of Ctrl."}</Text>
          </div>
        </Surface>
      </div>
    </Dialog>
  );
}
