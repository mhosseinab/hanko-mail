import { Dialog } from "../../ui/Dialog";
import { Kbd } from "../../ui/Kbd";
import { IconButton } from "../../ui/IconButton";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { GROUPS, shortcutRows, type ShortcutBinding } from "./rows";

// Keyboard shortcuts (plan D31, Figma 49:4362), opened by "?". The rows come from the key table.

const N = { title: "49:4363", list: "49:4370", first: "49:4372", writing: "49:4420", everywhere: "49:4459", note: "49:4483", noteText: "49:4484" };

export function ShortcutList({ open, onClose, bindings, mac = false, nodes = false }: { open: boolean; onClose: () => void; bindings: ShortcutBinding[]; mac?: boolean; nodes?: boolean }) {
  const n = nodes ? N : undefined;
  const group = (g: ShortcutBinding["group"], title: string, node?: string) => (
    <section key={g} data-node={node} aria-label={title} className="flex flex-col gap-1">
      <span className="-mb-1 flex h-5 items-start"><Text variant="caption" tone="muted">{title.toUpperCase()}</Text></span>
      {shortcutRows(bindings, g).map((r, i) => (
        <div key={r.label} data-node={g === "list" && i === 0 ? n?.first : undefined} className="flex h-8 items-center gap-2">
          <span className="min-w-0 flex-1 truncate"><Text>{r.label}</Text></span>
          {r.keys.map((k) => <Kbd key={k.join("+")} on="surface" keys={mac ? k.map((x) => (x === "Ctrl" ? "⌘" : x)) : k} />)}
        </div>
      ))}
    </section>
  );
  const nodeOf = { list: n?.list, writing: n?.writing, everywhere: n?.everywhere };
  const [list, ...rest] = GROUPS;
  return (
    <Dialog open={open} onClose={onClose} label="Keyboard shortcuts" width={680}>
      <div data-node={n?.title} className="flex h-[60px] items-center justify-between px-6">
        <Text variant="title" as="h2">Keyboard shortcuts</Text>
        <IconButton icon="x" label="Close" onClick={onClose} />
      </div>
      <div className="flex gap-10 px-6 pb-6 pt-2">
        <div className="flex w-[295px] flex-col">{group(list[0], list[1], nodeOf[list[0]])}</div>
        <div className="flex w-[295px] flex-col gap-5">{rest.map(([g, t]) => group(g, t, nodeOf[g]))}</div>
      </div>
      <div className="h-[43px]">
        <Surface tone="surface" line="top" node={n?.note}>
          <div className="grid size-full items-center px-6">
            <Text variant="small" tone="muted" node={n?.noteText}>{mac ? "⌘ stands for the Command key." : "On a Mac, use ⌘ in place of Ctrl."}</Text>
          </div>
        </Surface>
      </div>
    </Dialog>
  );
}
