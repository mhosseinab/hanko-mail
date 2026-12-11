import { useRef, useState } from "react";
import { Picker } from "../../patterns/Picker";
import { useApp } from "../../state";
import { ChoiceField } from "../../ui/ChoiceField";
import { MenuGroup, MenuItem } from "../../ui/Menu";
import { Popover } from "../../ui/Popover";
import { fuzzy } from "../actions/fuzzy";

// A rule's folder, picked as Move to picks one: searchable, grouped by account. A rule names the
// folder, so it moves mail into the folder of that name in whichever account the mail arrives.

const provider = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");

export function FolderSelect({ value, onChange }: { value: string; onChange: (name: string) => void }) {
  const s = useApp();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const anchor = useRef<HTMLButtonElement>(null);
  const groups = s.accounts
    .map((a) => ({
      account: a,
      folders: s.folders
        .filter((f) => f.accountId === a.id && (f.role === "custom" || f.role === "archive") && fuzzy(query, f.name))
        .sort((x, y) => (x.role === y.role ? x.name.localeCompare(y.name, undefined, { numeric: true }) : x.role === "archive" ? -1 : 1)),
    }))
    .filter((g) => g.folders.length > 0);
  const pick = (name: string) => (setOpen(false), setQuery(""), onChange(name));
  const first = groups[0]?.folders[0];
  return (
    <>
      <ChoiceField label="Folder" value={value} placeholder="Choose a folder" expanded={open} onOpen={() => setOpen(true)} buttonRef={anchor} />
      <Popover anchor={anchor} open={open} onClose={() => (setOpen(false), setQuery(""))} label="Folder" role="dialog" width={400}>
        <Picker label="Folder" placeholder="Search folders" query={query} onQuery={setQuery} onSubmit={() => first && pick(first.name)} framed={false}>
          {groups.map((g) => (
            <MenuGroup key={g.account.id} title={`${g.account.name} · ${provider(g.account.kind)}`}>
              {g.folders.map((f) => (
                <MenuItem key={f.id} icon={f.role === "archive" ? "archive" : "folder"} label={f.name} selected={f.name === value} onSelect={() => pick(f.name)} />
              ))}
            </MenuGroup>
          ))}
        </Picker>
      </Popover>
    </>
  );
}
