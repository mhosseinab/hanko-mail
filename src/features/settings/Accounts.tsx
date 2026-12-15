import { useEffect, useState } from "react";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Text } from "../../ui/Text";
import { AccountForm } from "./AccountForm";
import { AccountList, statusOf } from "./AccountList";

// Settings · Accounts.
export function Accounts() {
  const s = useApp();
  const [chosen, setChosen] = useState<number | null>(null);
  // Unless one is chosen, the form shows the account that needs attention, or the first; once
  // shown it stays, so a test that changes the status does not swap the form under the reader.
  // An account being removed has no form.
  const usable = s.accounts.filter((a) => !s.removing.includes(a.id));
  const editing = usable.find((a) => a.id === chosen) ?? usable.find((a) => statusOf(s, a).attention) ?? usable[0];
  useEffect(() => {
    if (chosen === null && editing) setChosen(editing.id);
  }, [chosen, editing]);
  // Each account's Calendar switch shows whether Calendar is on and how it last synced.
  useEffect(() => void useApp.getState().loadCalendarAccounts(), []);
  return (
    <SettingsPage title="Accounts" subtitle="The mail accounts HankoMail keeps in sync on this computer.">
      <div className="flex h-10 items-center">
        <span className="flex-1"><Text variant="heading" as="h2">Your accounts</Text></span>
        <Button variant="primary" size={40} onClick={() => s.setDialog("add-account")}>Add account</Button>
      </div>
      <AccountList editing={editing?.id ?? null} onEdit={setChosen} />
      {editing && (
        <>
          <div className="flex h-6 items-center"><Text variant="heading" as="h2">{`Edit account · ${editing.name}`}</Text></div>
          <AccountForm key={editing.id} account={editing} />
        </>
      )}
    </SettingsPage>
  );
}
