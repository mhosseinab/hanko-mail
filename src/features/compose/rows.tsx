import { useRef, useState } from "react";
import { useApp } from "../../state";
import { IconButton } from "../../ui/IconButton";
import { LineField } from "../../ui/LineField";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";
import type { Draft } from "../../types";

/** From: the name and address the message goes out with, and a menu of the accounts. */
export function FromRow({ draft, onAccount }: { draft: Draft; onAccount: (id: number) => void }) {
  const accounts = useApp((s) => s.accounts);
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLSpanElement>(null);
  const a = accounts.find((x) => x.id === draft.accountId);
  return (
    <div className="flex h-11 w-full items-center gap-2">
      <span className="w-12 shrink-0"><Text variant="small" tone="secondary">From</Text></span>
      {/* The engine sends the account's name as the From name (lib.rs, from_name: display_name). */}
      <Text variant="label">{a?.displayName ?? ""}</Text>
      <Text variant="small" tone="secondary">{a?.address ?? ""}</Text>
      <span ref={anchor} className="flex">
        <IconButton icon="chevron-down" label="Send from another account" onClick={() => setOpen(true)} />
      </span>
      <Menu anchor={anchor} open={open} onClose={() => setOpen(false)} label="From" width={320}>
        {accounts.map((x) => (
          <MenuItem key={x.id} label={`${x.displayName} · ${x.address}`} selected={x.id === draft.accountId} onSelect={() => (setOpen(false), onAccount(x.id))} />
        ))}
      </Menu>
    </div>
  );
}

export function SubjectRow({ value, onChange, tall }: { value: string; onChange: (v: string) => void; tall?: boolean }) {
  return <LineField label="Subject" value={value} onChange={onChange} tall={tall} />;
}
