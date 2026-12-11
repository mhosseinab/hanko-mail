import { useState } from "react";
import type { Account } from "../../types";
import { Card } from "../../patterns/Card";
import { useApp } from "../../state";
import { Field } from "../../ui/Field";
import { SettingRow } from "../../ui/SettingRow";

// Settings · Mail: per account, the name recipients see on the mail it sends. Saved on leaving the field.
function SenderName({ account: a }: { account: Account }) {
  const s = useApp();
  const [name, setName] = useState(a.displayName);
  const save = () => {
    if (name.trim() !== a.displayName) void s.saveAccountName(a.id, "displayName", name);
  };
  return (
    <SettingRow title={a.name} description={a.address}>
      <div className="w-[260px]"><Field label={`Name shown to recipients from ${a.name}`} hideLabel value={name} onChange={setName} onBlur={save} /></div>
    </SettingRow>
  );
}

export function SenderNames() {
  const s = useApp();
  return (
    <Card caption="Name shown to recipients">
      {s.accounts.map((a) => <SenderName key={a.id} account={a} />)}
    </Card>
  );
}
