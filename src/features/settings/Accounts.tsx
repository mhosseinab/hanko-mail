import { useEffect, useState } from "react";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Text } from "../../ui/Text";
import { AccountForm } from "./AccountForm";
import { AccountList, statusOf } from "./AccountList";

// Settings · Accounts (plan D12, Figma 26:1937).
export function Accounts({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const [chosen, setChosen] = useState<number | null>(null);
  // Unless one is chosen, the form shows the account that needs attention, or the first; once
  // shown it stays, so a test that changes the status does not swap the form under the reader.
  const editing = s.accounts.find((a) => a.id === chosen) ?? s.accounts.find((a) => statusOf(s, a).attention) ?? s.accounts[0];
  useEffect(() => {
    if (chosen === null && editing) setChosen(editing.id);
  }, [chosen, editing]);
  return (
    <SettingsPage title="Accounts" subtitle="The mail accounts HankoMail keeps in sync on this computer.">
      <div data-node={nodes ? "26:2121" : undefined} className="flex h-10 items-center">
        <span className="flex-1"><Text variant="heading" as="h2">Your accounts</Text></span>
        <Button variant="primary" size={40} onClick={() => s.setDialog("add-account")} node={nodes ? "26:2113" : undefined}>Add account</Button>
      </div>
      <AccountList editing={editing?.id ?? null} onEdit={setChosen} nodes={nodes} />
      {editing && (
        <>
          <div className="flex h-6 items-center"><Text variant="heading" as="h2">{`Edit account · ${editing.displayName}`}</Text></div>
          <AccountForm key={editing.id} account={editing} nodes={nodes} />
        </>
      )}
    </SettingsPage>
  );
}
