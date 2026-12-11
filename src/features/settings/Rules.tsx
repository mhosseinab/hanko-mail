import { useEffect, useState } from "react";
import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import { blankRule, sentence } from "./rule";
import { RuleForm } from "./RuleForm";

// Settings · Rules (plan D16, Figma 29:2410): each rule as a sentence, on or off, and its form.
const ROWS = ["29:2607", "29:2620", "29:2634"];

export function Rules({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const [editing, setEditing] = useState<number | null>(null);
  useEffect(() => void s.loadRules(), []);
  const n = (id: string) => (nodes ? id : undefined);
  const open = editing === 0 ? blankRule : (s.rules.find((r) => r.id === editing) ?? (editing === null && nodes ? s.rules[0] : undefined));
  return (
    <SettingsPage title="Rules" subtitle="What happens to mail as it arrives. Rules run on this computer, in order.">
      <div data-node={n("29:2593")} className="flex h-10 items-center">
        <span className="flex-1"><Text variant="heading" as="h2">Your rules</Text></span>
        <Button variant="primary" size={40} onClick={() => setEditing(0)} node={n("29:2585")}>New rule</Button>
      </div>
      {s.rules.length > 0 && (
        <Card node={n("29:2596")}>
          {s.rules.map((r, i) => (
            <div key={r.id} data-node={n(ROWS[i] ?? "")} className="flex h-[76px] items-center gap-4">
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
          <RuleForm key={open.id} rule={open} onDone={() => setEditing(-1)} nodes={nodes} />
        </>
      )}
    </SettingsPage>
  );
}
