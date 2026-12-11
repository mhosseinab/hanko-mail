import { useState } from "react";
import { Card } from "../../patterns/Card";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Field } from "../../ui/Field";
import { Select } from "../../ui/Select";
import type { Rule } from "../../types";
import { FolderSelect } from "./FolderSelect";
import { ACTIONS, whenOf, type When } from "./rule";

// Edit a rule: name, the condition and the action, as rules.rs runs them. "Matches" has
// one choice, "contains", because that is the only comparison the engine makes.

export function RuleForm({ rule, onDone }: { rule: Rule; onDone: (id: number | null) => void }) {
  const s = useApp();
  const [r, setR] = useState(rule);
  const [when, setWhen] = useState<When>(whenOf(rule));
  const folders = [...new Set(s.folders.filter((f) => f.role === "custom" || f.role === "archive").map((f) => f.name))];
  const labels = s.labels.map((l) => l.name);
  const targets = r.action === "move" ? folders : r.action === "category" ? labels : [];
  const set = (patch: Partial<Rule>) => setR((x) => ({ ...x, ...patch }));
  const text = when === "subject" ? r.subjectContains : r.fromContains;
  const valid = r.name.trim() && (r.fromContains.trim() || r.subjectContains.trim()) && (targets.length === 0 ? !["move", "category"].includes(r.action) : r.target);
  const save = async () => {
    const clean: Rule = { ...r, fromContains: when === "subject" ? "" : r.fromContains, subjectContains: when === "from" ? "" : r.subjectContains, target: ["move", "category"].includes(r.action) ? r.target : "" };
    const id = await s.saveRule(clean);
    if (id !== null) onDone(id);
  };
  return (
    <Card form>
      <Field label="Name" value={r.name} onChange={(name) => set({ name })} />
      <div className="flex gap-4">
        <div className="w-50 shrink-0"><Select label="When" value={when} options={[{ value: "from", label: "From" }, { value: "subject", label: "Subject" }, { value: "both", label: "From and subject" }]} onChange={setWhen} /></div>
        <div className="w-50 shrink-0"><Select label="Matches" value="contains" options={[{ value: "contains", label: "contains" }]} onChange={() => {}} /></div>
        <div className="min-w-0 flex-1">
          <Field label={when === "both" ? "From contains" : "Text"} value={text} onChange={(v) => set(when === "subject" ? { subjectContains: v } : { fromContains: v })} />
        </div>
        {when === "both" && <div className="min-w-0 flex-1"><Field label="Subject contains" value={r.subjectContains} onChange={(v) => set({ subjectContains: v })} /></div>}
      </div>
      <div className="flex gap-4">
        <div className="w-50 shrink-0"><Select label="Then" value={r.action} options={ACTIONS} onChange={(action) => set({ action, target: "" })} /></div>
        {targets.length > 0 && (
          <div className="min-w-0 flex-1">
            {r.action === "move" ? <FolderSelect value={r.target} onChange={(target) => set({ target })} /> : <Select label="Label" value={r.target} options={[{ value: "", label: "Choose…" }, ...targets.map((t) => ({ value: t, label: t }))]} onChange={(target) => set({ target })} />}
          </div>
        )}
      </div>
      <div className="flex h-10 items-center gap-3">
        <Button variant="primary" disabled={!valid} onClick={() => void save()}>Save rule</Button>
        <Button variant="subtle" onClick={() => onDone(null)}>Cancel</Button>
        <span className="flex-1" />
        {r.id !== 0 && <Button variant="subtle" onClick={() => (void s.deleteRule(r.id), onDone(null))}>Delete rule</Button>}
      </div>
    </Card>
  );
}
