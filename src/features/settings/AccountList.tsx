import { useState } from "react";
import { Card } from "../../patterns/Card";
import { useApp } from "../../state";
import { Avatar } from "../../ui/Avatar";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Tag, type TagTone } from "../../ui/Tag";
import { Text } from "../../ui/Text";
import type { Account } from "../../types";
import { CalendarSwitch } from "./CalendarSwitch";

// The accounts: name, address and provider, the sync status, Edit or Reconnect, Remove
// (asked first), and the account's Calendar switch. Rows can be dragged into another order.

const providerName = (a: Account) => (a.kind === "gmail" ? "Gmail" : a.kind === "outlook" ? "Microsoft 365" : "IMAP");

export function statusOf(s: ReturnType<typeof useApp.getState>, a: Account): { text: string; tone: TagTone; attention: boolean } {
  const p = s.progress[a.id];
  if (p?.phase === "error") return { text: /sign in/i.test(p.message) ? "Sign in again" : "Not syncing", tone: "warning", attention: true };
  if (p && p.phase !== "idle") return { text: "Syncing…", tone: "neutral", attention: false };
  return { text: "Up to date", tone: "success", attention: false };
}

export function AccountList({ editing, onEdit }: { editing: number | null; onEdit: (id: number) => void }) {
  const s = useApp();
  const [removing, setRemoving] = useState<Account | null>(null);
  const [dragged, setDragged] = useState<number | null>(null);
  const drop = (onto: number) => {
    if (dragged === null || dragged === onto) return;
    const ids = s.accounts.map((a) => a.id).filter((id) => id !== dragged);
    ids.splice(ids.indexOf(onto), 0, dragged);
    void s.reorderAccounts(ids);
  };
  return (
    <>
      <Card>
        {s.accounts.map((a) => {
          const st = statusOf(s, a);
          return (
            <div key={a.id} className="flex flex-col">
              <div
                draggable
                onDragStart={() => setDragged(a.id)}
                onDragOver={(e) => e.preventDefault()}
                onDrop={() => drop(a.id)}
                aria-label={`${a.name}, ${a.address}`}
                className="flex h-[76px] items-center gap-4"
              >
                <Avatar initials={(a.kind === "gmail" ? "G" : a.kind === "outlook" ? "M" : a.name[0] ?? "?").toUpperCase()} />
                <span className="flex min-w-0 flex-1 flex-col gap-1">
                  <Text variant="strong">{a.name}</Text>
                  <Text tone="secondary" truncate>{`${a.address} · ${providerName(a)}`}</Text>
                </span>
                <Tag tone={st.tone}>{st.text}</Tag>
                {st.attention ? (
                  <Button onClick={() => (a.oauth ? void s.reconnectAccount(a.id) : onEdit(a.id))}>Reconnect</Button>
                ) : (
                  <Button onClick={() => onEdit(a.id)} disabled={editing === a.id}>Edit</Button>
                )}
                <Button variant="subtle" onClick={() => setRemoving(a)}>Remove</Button>
              </div>
              <CalendarSwitch account={a} />
            </div>
          );
        })}
      </Card>
      <Dialog open={removing !== null} onClose={() => setRemoving(null)} label="Remove account" width={480}>
        {removing && (
          <div className="flex flex-col gap-4 p-6">
            <Text variant="heading" as="h2">{`Remove ${removing.name}?`}</Text>
            <Text tone="secondary">
              {removing.kind === "pop3"
                ? `Its mail, folders and saved password are removed from this computer. POP3 mail is kept here, not on the server: mail that is no longer on the server is lost for good.`
                : `Its mail, folders and saved password are removed from this computer. Nothing changes on the server: ${removing.address} keeps all its mail.`}
            </Text>
            <div className="flex justify-end gap-2">
              <Button onClick={() => setRemoving(null)}>Keep it</Button>
              <Button variant="primary" onClick={() => (void s.removeAccount(removing.id), setRemoving(null))}>Remove account</Button>
            </div>
          </div>
        )}
      </Dialog>
    </>
  );
}
