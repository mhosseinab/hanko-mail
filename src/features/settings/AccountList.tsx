import { useEffect, useRef, useState } from "react";
import { Card } from "../../patterns/Card";
import { useApp } from "../../state";
import { needsSignIn } from "../../lib/signIn";
import { Avatar } from "../../ui/Avatar";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { focusHeading, stillFocused } from "../../ui/focus";
import { Tag, type TagTone } from "../../ui/Tag";
import { Text } from "../../ui/Text";
import type { Account } from "../../types";
import { CalendarSwitch } from "./CalendarSwitch";

// The accounts: name, address and provider, the sync status, Edit or Reconnect, Remove
// (asked first), and the account's Calendar switch. Rows can be dragged into another order.

const providerName = (a: Account) => (a.kind === "gmail" ? "Gmail" : a.kind === "outlook" ? "Microsoft 365" : "IMAP");

export function statusOf(s: ReturnType<typeof useApp.getState>, a: Account): { text: string; tone: TagTone; attention: boolean; busy?: boolean } {
  if (s.removing.includes(a.id)) return { text: "Removing…", tone: "neutral", attention: false, busy: true };
  const p = s.progress[a.id];
  if (p?.phase === "error") return needsSignIn(p.message) ? { text: "Sign in again", tone: "warning", attention: true } : { text: "Not syncing", tone: "warning", attention: false };
  if (p && p.phase !== "idle") return { text: "Syncing…", tone: "neutral", attention: false, busy: true };
  return { text: "Up to date", tone: "success", attention: false };
}

export function AccountList({ editing, onEdit }: { editing: number | null; onEdit: (id: number) => void }) {
  const s = useApp();
  const [removing, setRemoving] = useState<Account | null>(null);
  const [dragged, setDragged] = useState<number | null>(null);
  // The removal was confirmed: the focus goes to the account's row, as its buttons are off (after
  // the dialog has closed), and to the page's heading once the row has gone with it.
  const confirmed = useRef<number | null>(null);
  const row = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (removing || confirmed.current === null) return;
    if (s.accounts.some((a) => a.id === confirmed.current)) row.current?.focus();
    else {
      confirmed.current = null;
      if (document.activeElement === document.body) focusHeading();
    }
  }, [removing, s.accounts]);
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
          const gone = s.removing.includes(a.id);
          // The open form says it itself.
          const problem = s.progress[a.id]?.phase === "error" && !gone && editing !== a.id ? s.progress[a.id]?.message : null;
          const touch = s.narrow ? { size: 44, wide: true } as const : {};
          return (
            <div key={a.id} className="flex flex-col">
              <div
                ref={(el) => { if (el && a.id === confirmed.current) row.current = el; }}
                tabIndex={-1}
                onBlur={(e) => { if (!stillFocused(e)) confirmed.current = null; }}
                draggable={!gone}
                onDragStart={() => setDragged(a.id)}
                onDragOver={(e) => e.preventDefault()}
                onDrop={() => drop(a.id)}
                aria-label={`${a.name}, ${a.address}`}
                className={s.narrow ? "flex flex-col items-start gap-3 py-4" : "flex min-h-[76px] items-center gap-4 py-3"}
              >
                <div className={`flex min-w-0 items-center gap-4 ${s.narrow ? "w-full" : "flex-1"}`}>
                  <Avatar initials={(a.kind === "gmail" ? "G" : a.kind === "outlook" ? "M" : a.name[0] ?? "?").toUpperCase()} />
                  <span className="flex min-w-0 flex-1 flex-col gap-1">
                    <Text variant="strong" truncate>{a.name}</Text>
                    <Text tone="secondary" truncate>{`${a.address} · ${providerName(a)}`}</Text>
                    {/* Why it stopped, so a stuck account is not a mystery. */}
                    {problem && <Text variant="small" tone="warning" twoLines>{problem}</Text>}
                  </span>
                </div>
                <Tag tone={st.tone} busy={st.busy}>{st.text}</Tag>
                <div className={s.narrow ? "grid w-full grid-cols-2 gap-2" : "flex gap-4"}>
                  {st.attention ? (
                    <Button {...touch} onClick={() => (a.oauth ? void s.reconnectAccount(a.id) : onEdit(a.id))}>Reconnect</Button>
                  ) : (
                    <Button {...touch} onClick={() => onEdit(a.id)} disabled={gone || editing === a.id}>Edit</Button>
                  )}
                  <Button {...touch} variant="subtle" disabled={gone} onClick={() => setRemoving(a)}>Remove</Button>
                </div>
              </div>
              <CalendarSwitch account={a} />
            </div>
          );
        })}
      </Card>
      <span role="status" className="sr-only">{s.accounts.filter((a) => s.removing.includes(a.id)).map((a) => `Removing ${a.name}`).join(", ")}</span>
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
              <Button variant="primary" onClick={() => (void s.removeAccount(removing.id), (confirmed.current = removing.id), setRemoving(null))}>Remove account</Button>
            </div>
          </div>
        )}
      </Dialog>
    </>
  );
}
