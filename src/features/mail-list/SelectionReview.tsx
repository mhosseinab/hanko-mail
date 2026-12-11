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

// The selection review: in the main pane whenever more than one row is
// ticked. Every action applies to all ticked messages in one call, and offers Undo in a toast.

const conversations = (n: number) => (n === 1 ? "1 conversation" : `${n.toLocaleString()} conversations`);

export function SelectionReview() {
  const s = useApp();
  const moveAnchor = useRef<HTMLSpanElement>(null);
  const [moving, setMoving] = useState(false);
  const ids = s.selected;
  const shown = [...s.pinned, ...s.items.filter((m) => !m.pinned)];
  const rows = ids.map((id) => shown.find((m) => m.id === id)).filter((m) => m !== undefined);
  const folder = currentFolder(s);
  const page = s.visibleMessages();
  // "All N on this page are selected": offer the whole folder when there is more of it.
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
    <Surface tone="surface">
      <div className="h-16 shrink-0">
      <Surface tone="surface" line="bottom" direction="row">
      <div className="flex size-full items-center gap-2 px-6">
        <Text variant="strong">{`${ids.length.toLocaleString()} selected`}</Text>
        <Button variant="subtle" onClick={() => useApp.setState({ selected: [] })}>Clear</Button>
        <span className="flex-1" />
        <Button iconStart="archive" width={103} onClick={() => void s.moveMessages(ids, { role: "archive" })}>Archive</Button>
        <Button variant="subtle" iconStart="trash" onClick={() => void s.deleteMessages(ids)}>Delete</Button>
        <span ref={moveAnchor}>
          <Button variant="subtle" iconStart="folder" onClick={() => setMoving(true)}>Move</Button>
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
          <IconTile icon="check" />
          <h2 className="m-0 flex">
            <Text variant="title">{`${conversations(ids.length)} selected`}</Text>
          </h2>
          <Text variant="body" tone="secondary">Apply one action to all selected conversations.</Text>
          {wholePage && total > ids.length && (
            <div className="h-[340px] w-[389px] max-w-full">
              <EmptyState {...card(STATES.allSelected(page.length, total, folder?.name ?? "this folder"), () => void s.selectWholeFolder())} />
            </div>
          )}
          {rows.length > 0 && (
            <Card list maxHeight={301}>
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
          <div className="flex h-10 items-center gap-2">
            <Button variant="primary" size={40} iconStart="archive" onClick={() => void s.moveMessages(ids, { role: "archive" })}>{`Archive ${conversations(ids.length)}`}</Button>
            <Button size={40} iconStart="mail" onClick={() => void s.markMany(ids, true)}>Mark as unread</Button>
          </div>
          <div className="flex">
            <Text variant="small" tone="secondary">You can undo this action.</Text>
          </div>
        </div>
      </div>
    </Surface>
  );
}
