import { useEffect, useState } from "react";
import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import { blankRule, sentence } from "./rule";
import { RuleForm } from "./RuleForm";

// Settings · Rules: each rule as a sentence, on or off, and its form.

export function Rules() {
  const s = useApp();
  const [editing, setEditing] = useState<number | null>(null);
  useEffect(() => void s.loadRules(), []);
  const open = editing === 0 ? blankRule : s.rules.find((r) => r.id === editing);
  return (
    <SettingsPage title="Rules" subtitle="What happens to mail as it arrives. Rules run on this computer, in order.">
      <div className="flex h-10 items-center">
        <span className="flex-1"><Text variant="heading" as="h2">Your rules</Text></span>
        <Button variant="primary" size={40} onClick={() => setEditing(0)}>New rule</Button>
      </div>
      {s.rules.length > 0 && (
        <Card>
          {s.rules.map((r) => (
            <div key={r.id} className="flex h-[76px] items-center gap-4">
              <span className="flex min-w-0 flex-1 flex-col gap-1">
                <Text variant="strong">{r.name}</Text>
                <Text tone="secondary" truncate>{sentence(r)}</Text>
              </span>
              <Switch label={`${r.name}: on`} checked={r.enabled} onChange={(enabled) => void s.saveRule({ ...r, enabled })} />
              <Button onClick={() => setEditing(r.id)}>Edit</Button>
            </div>
          ))}
        </Card>
      )}
      {open && (
        <>
          <div className="flex h-6 items-center"><Text variant="heading" as="h2">{open.id === 0 ? "New rule" : "Edit rule"}</Text></div>
          <RuleForm key={open.id} rule={open} onDone={() => setEditing(-1)} />
        </>
      )}
    </SettingsPage>
  );
}
