import { useRef } from "react";
import { currentFolder, useApp } from "../state";
import { Avatar } from "../ui/Avatar";
import { IconButton } from "../ui/IconButton";
import { SearchField } from "../ui/SearchField";
import { Text } from "../ui/Text";

/** The narrow window's top over the list (R01, 15:1721 and 15:1730): folders, the folder's name, the
 * account; then the search row. */
export function NarrowTop({ typed, onTyped, onSubmit, onEscape, onFolders, initials, nodes }: { typed: string; onTyped: (v: string) => void; onSubmit: (v: string) => void; onEscape: () => void; onFolders: () => void; initials: string; nodes?: boolean }) {
  const title = useApp((s) => currentFolder(s)?.name ?? "Mail");
  const setDialog = useApp((s) => s.setDialog);
  const field = useRef<HTMLInputElement>(null);
  return (
    <header className="flex shrink-0 flex-col">
      <div data-node={nodes ? "15:1721" : undefined} className="flex h-16 items-center gap-2 px-3 py-2.5">
        <IconButton icon="menu" size={44} label="Folders" onClick={onFolders} />
        <h1 className="m-0 flex min-w-0 flex-1">
          <Text variant="subject" truncate>{title}</Text>
        </h1>
        <Avatar initials={initials} size={32} label="Account" onClick={() => setDialog("settings", "accounts")} />
      </div>
      <div data-node={nodes ? "15:1730" : undefined} className="flex h-16 flex-col px-4 pb-3 pt-2">
        <SearchField ref={field} tall value={typed} onChange={onTyped} onSubmit={onSubmit} onEscape={onEscape} placeholder="Search mail or ask a question" node={nodes ? "15:1731" : undefined} />
      </div>
    </header>
  );
}
