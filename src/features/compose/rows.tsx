import { useRef, useState } from "react";
import { useApp } from "../../state";
import { IconButton } from "../../ui/IconButton";
import { LineField } from "../../ui/LineField";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";
import type { Draft } from "../../types";

/** From (10:797): the name and address the message goes out with, and a menu of the accounts. */
export function FromRow({ draft, onAccount, node }: { draft: Draft; onAccount: (id: number) => void; node?: string }) {
  const accounts = useApp((s) => s.accounts);
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLSpanElement>(null);
  const a = accounts.find((x) => x.id === draft.accountId);
  return (
    <div data-node={node} className="flex h-11 w-full items-center gap-2">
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

export function SubjectRow({ value, onChange, node, tall }: { value: string; onChange: (v: string) => void; node?: string; tall?: boolean }) {
  return <LineField label="Subject" value={value} onChange={onChange} node={node} tall={tall} />;
}
