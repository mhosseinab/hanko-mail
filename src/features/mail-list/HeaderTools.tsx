import { useRef, useState } from "react";
import { currentFolder, useApp, type Only } from "../../state";
import { Button } from "../../ui/Button";
import { Field } from "../../ui/Field";
import { IconButton } from "../../ui/IconButton";
import { ChoiceItem, Menu, MenuCaption, MenuDivider, MenuItem } from "../../ui/Menu";
import type { ListSortBy } from "../../types";
import { jumpBound, jumpTarget, type JumpPeriod } from "./jump";

// The mail list's header tools, as in Outlook: Jump to, Filter and Sort, then the "…" menu.

const FILTERS: { value: Only; label: string }[] = [
  { value: "all", label: "All" }, { value: "unread", label: "Unread" }, { value: "flagged", label: "Flagged" }, { value: "to_me", label: "To me" }, { value: "files", label: "Has files" }, { value: "priority", label: "Priority" },
];
const SORTS: { value: ListSortBy; label: string }[] = [
  { value: "date", label: "Date" }, { value: "from", label: "From" }, { value: "subject", label: "Subject" }, { value: "size", label: "Size" }, { value: "flag", label: "Flag status" },
];
const PERIODS: { value: JumpPeriod | "today"; label: string }[] = [
  { value: "today", label: "Today" }, { value: "yesterday", label: "Yesterday" }, { value: "week", label: "Last week" }, { value: "month", label: "Last month" }, { value: "year", label: "Last year" },
];

type Open = "jump" | "filter" | "sort" | "more" | null;

/** "2 minutes ago" for the last check. */
function ago(at: number | null, now: number): string {
  if (at === null) return "Not checked yet";
  const min = Math.floor((now - at) / 60000);
  return `Last checked ${min < 1 ? "just now" : min === 1 ? "a minute ago" : min < 60 ? `${min} minutes ago` : `at ${new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`}`;
}

export function HeaderTools() {
  const s = useApp();
  const folder = currentFolder(s);
  const anchor = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState<Open>(null);
  const [day, setDay] = useState("");
  const close = () => setOpen(null);
  const toggle = (m: Open) => setOpen(open === m ? null : m);
  const jump = (to: JumpPeriod | "today" | string) => {
    close();
    if (to === "today") return void s.jumpTo((items) => items[0]?.id ?? null);
    const bound = jumpBound(to, new Date());
    void s.jumpTo((items) => jumpTarget(items, bound, s.sortBy === "date" ? s.sort : "newest"));
  };
  return (
    <div ref={anchor} className="flex items-center gap-1">
      {s.sortBy === "date" && <IconButton icon="arrow-down" label="Jump to" open={open === "jump"} onClick={() => toggle("jump")} />}
      <IconButton icon="filter" label="Filter" open={open === "filter"} marked={s.only !== "all"} onClick={() => toggle("filter")} />
      <IconButton icon="arrows-sort" label="Sort" open={open === "sort"} onClick={() => toggle("sort")} />
      <IconButton icon="dots" label={`${folder?.name ?? "Folder"} actions`} open={open === "more"} onClick={() => toggle("more")} />

      <Menu anchor={anchor} open={open === "jump"} onClose={close} label="Jump to" title="Jump to" width={240} placement="bottom-end">
        {PERIODS.map((p) => <MenuItem key={p.value} label={p.label} onSelect={() => jump(p.value)} />)}
        <MenuDivider />
        <form className="flex items-end gap-2 px-3 pb-2" onSubmit={(e) => (e.preventDefault(), day && jump(day))}>
          <Field label="Date" type="date" value={day} onChange={setDay} />
          <Button variant="primary" size={36} type="submit" disabled={!day}>Go</Button>
        </form>
      </Menu>

      <Menu anchor={anchor} open={open === "filter"} onClose={close} label="Filter" title="Filter" width={240} placement="bottom-end">
        {FILTERS.map((f) => <ChoiceItem key={f.value} label={f.label} checked={s.only === f.value} onSelect={() => (close(), s.setOnly(f.value))} />)}
      </Menu>

      <Menu anchor={anchor} open={open === "sort"} onClose={close} label="Sort" width={240} placement="bottom-end">
        <MenuCaption text="Sort by" />
        {SORTS.map((x) => <ChoiceItem key={x.value} label={x.label} checked={s.sortBy === x.value} onSelect={() => (close(), s.setSortBy(x.value))} />)}
        <MenuDivider />
        <MenuCaption text="Sort order" />
        <ChoiceItem label="Oldest on top" checked={s.sort === "oldest"} onSelect={() => (close(), s.setSort("oldest"))} />
        <ChoiceItem label="Newest on top" checked={s.sort === "newest"} onSelect={() => (close(), s.setSort("newest"))} />
      </Menu>

      <Menu anchor={anchor} open={open === "more"} onClose={close} label={`${folder?.name ?? "Folder"} actions`} width={300} placement="bottom-end">
        <MenuItem icon="mail" label="Mark all as read" detail={`${(folder?.unread ?? 0).toLocaleString()} unread in ${folder?.name ?? "this folder"}`} onSelect={() => (close(), folder && void s.markFolderRead(folder))} />
        <MenuDivider />
        <MenuItem icon="refresh" label="Check for new mail" hint="F5" detail={ago(s.checkedAt, Date.now())} onSelect={() => (close(), s.syncNow())} />
      </Menu>
    </div>
  );
}
