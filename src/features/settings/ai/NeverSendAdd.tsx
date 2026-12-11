import { useState } from "react";
import { neverSendEntry } from "../../../lib/ai";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { Field } from "../../../ui/Field";
import { Select } from "../../../ui/Select";
import { Text } from "../../../ui/Text";
import type { NeverSend } from "../../../types";

// Add an exclusion: an account, a folder, a sender or a whole domain that AI requests never include.
type Kind = NeverSend["kind"];

export function NeverSendAdd({ open, onClose, onAdd }: { open: boolean; onClose: () => void; onAdd: (n: NeverSend) => void }) {
  const s = useApp();
  const [kind, setKind] = useState<Kind>("sender");
  const [id, setId] = useState("");
  const [typed, setTyped] = useState("");
  const typedEntry = neverSendEntry(kind === "domain" ? typed.replace(/^.*@/, "") : typed);
  const entry: NeverSend | null =
    kind === "account" || kind === "folder" ? (id ? { kind, value: Number(id) } : null) : typedEntry && typedEntry.kind === kind ? typedEntry : null;
  const choices = kind === "account" ? s.accounts.map((a) => ({ value: String(a.id), label: `${a.displayName} · ${a.address}` })) : s.folders.map((f) => ({ value: String(f.id), label: `${f.name} · ${s.accounts.find((a) => a.id === f.accountId)?.displayName ?? ""}` }));
  return (
    <Dialog open={open} onClose={onClose} label="Add exclusion" width={480}>
      <div className="flex flex-col gap-4 p-6">
        <Text variant="heading" as="h2">Never send</Text>
        <Select label="What" value={kind} options={[{ value: "account", label: "An account" }, { value: "folder", label: "A folder" }, { value: "sender", label: "A sender" }, { value: "domain", label: "A whole domain" }]} onChange={(k) => (setKind(k), setId(""), setTyped(""))} />
        {kind === "account" || kind === "folder" ? (
          <Select label={kind === "account" ? "Account" : "Folder"} value={id} options={[{ value: "", label: "Choose…" }, ...choices]} onChange={setId} />
        ) : (
          <Field label={kind === "sender" ? "Address" : "Domain"} value={typed} onChange={setTyped} placeholder={kind === "sender" ? "name@example.com" : "example.com"} error={typed && !entry ? (kind === "sender" ? "A full address, such as name@example.com." : "A domain, such as example.com.") : undefined} />
        )}
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!entry} onClick={() => entry && (onAdd(entry), onClose())}>Add</Button>
        </div>
      </div>
    </Dialog>
  );
}
