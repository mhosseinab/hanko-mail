import { useEffect, useRef, useState } from "react";
import { currentFolder, useApp } from "../../state";
import { Card } from "../../patterns/Card";
import { EmptyState } from "../../patterns/EmptyState";
import { card, STATES } from "../states/states";
import { Avatar } from "../../ui/Avatar";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { IconTile } from "../../ui/IconTile";
import { Menu, MenuItem } from "../../ui/Menu";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { initialsOf } from "./rows";

// The selection review (plan D06, Figma 11:1513): in the main pane whenever more than one row is
// ticked. Every action applies to all ticked messages in one call, and offers Undo in a toast.

const N = {
  root: "11:1513", bar: "11:1514", count: "11:1515", clear: "11:1516", archive: "11:1523", remove: "11:1533", move: "11:1545",
  badge: "11:1555", title: "11:1559", text: "11:1560", list: "11:1561", actions: "11:1601", undo: "11:1621",
};

const conversations = (n: number) => (n === 1 ? "1 conversation" : `${n.toLocaleString()} conversations`);

export function SelectionReview({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const n = nodes ? N : undefined;
  const moveAnchor = useRef<HTMLSpanElement>(null);
  const [moving, setMoving] = useState(false);
  const ids = s.selected;
  const shown = [...s.pinned, ...s.items.filter((m) => !m.pinned)];
  const rows = ids.map((id) => shown.find((m) => m.id === id)).filter((m) => m !== undefined);
  const folder = currentFolder(s);
  const page = s.visibleMessages();
  // "All N on this page are selected" (46:7269): offer the whole folder when there is more of it.
  const wholePage = page.length > 0 && page.every((m) => ids.includes(m.id));
  const [total, setTotal] = useState(0);
  const folderIds = s.folderIds;
  useEffect(() => {
    let live = true;
    if (wholePage) void folderIds().then((all) => live && setTotal(all.length));
    return () => void (live = false);
  }, [wholePage, folderIds, folder?.id, s.only]);
  const folders = s.folders.filter((f) => f.id >= 0 && f.id !== folder?.id && (!folder || f.accountId === folder.accountId));

  return (
    <Surface tone="surface" node={n?.root}>
      <div data-node={n?.bar} className="h-16 shrink-0">
      <Surface tone="surface" line="bottom" direction="row">
      <div className="flex size-full items-center gap-2 px-6">
        <Text variant="strong" node={n?.count}>{`${ids.length.toLocaleString()} selected`}</Text>
        <Button variant="subtle" onClick={() => useApp.setState({ selected: [] })} node={n?.clear}>Clear</Button>
        <span className="flex-1" />
        <Button iconStart="archive" width={103} onClick={() => void s.moveMessages(ids, { role: "archive" })} node={n?.archive}>Archive</Button>
        <Button variant="subtle" iconStart="trash" onClick={() => void s.deleteMessages(ids)} node={n?.remove}>Delete</Button>
        <span ref={moveAnchor}>
          <Button variant="subtle" iconStart="folder" onClick={() => setMoving(true)} node={n?.move}>Move</Button>
        </span>
      </div>
      </Surface>
      </div>
      <Menu anchor={moveAnchor} open={moving} onClose={() => setMoving(false)} label="Move to" title="Move to" width={260}>
        {folders.map((f) => (
          <MenuItem key={f.id} icon="folder" label={f.name} onSelect={() => (setMoving(false), void s.moveMessages(ids, { folderId: f.id }))} />
        ))}
      </Menu>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-[100px] pb-10 pt-[73px]">
        <div className="flex max-w-[680px] flex-col gap-5">
          <IconTile icon="check" node={n?.badge} />
          <h2 className="m-0 flex">
            <Text variant="title" node={n?.title}>{`${conversations(ids.length)} selected`}</Text>
          </h2>
          <Text variant="body" tone="secondary" node={n?.text}>Apply one action to all selected conversations.</Text>
          {wholePage && total > ids.length && (
            <div className="h-[340px] w-[389px] max-w-full">
              <EmptyState {...card(STATES.allSelected(page.length, total, folder?.name ?? "this folder"), () => void s.selectWholeFolder())} />
            </div>
          )}
          {rows.length > 0 && (
            <Card list maxHeight={301} node={n?.list}>
              {rows.map((m) => (
                <div key={m.id} className="flex h-16 items-center gap-3">
                  <Avatar initials={initialsOf(m.fromName || m.fromAddress)} />
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <Text variant="label" truncate>{m.fromName || m.fromAddress}</Text>
                    <Text variant="small" tone="secondary" truncate>{m.subject || "(no subject)"}</Text>
                  </span>
                  <Icon name="check" size={18} tone="brand" />
                </div>
              ))}
            </Card>
          )}
          <div data-node={n?.actions} className="flex h-10 items-center gap-2">
            <Button variant="primary" size={40} iconStart="archive" onClick={() => void s.moveMessages(ids, { role: "archive" })}>{`Archive ${conversations(ids.length)}`}</Button>
            <Button size={40} iconStart="mail" onClick={() => void s.markMany(ids, true)}>Mark as unread</Button>
          </div>
          <div className="flex">
            <Text variant="small" tone="secondary" node={n?.undo}>You can undo this action.</Text>
          </div>
        </div>
      </div>
    </Surface>
  );
}
