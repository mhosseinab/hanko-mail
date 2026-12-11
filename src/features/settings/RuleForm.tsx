import { useState } from "react";
import { Card } from "../../patterns/Card";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Field } from "../../ui/Field";
import { Select } from "../../ui/Select";
import type { Rule } from "../../types";
import { ACTIONS, whenOf, type When } from "./rule";

// Edit a rule (29:2641): name, the condition and the action, as rules.rs runs them. "Matches" has
// one choice, "contains", because that is the only comparison the engine makes.

export function RuleForm({ rule, onDone, nodes }: { rule: Rule; onDone: (id: number | null) => void; nodes?: boolean }) {
  const s = useApp();
  const [r, setR] = useState(rule);
  const [when, setWhen] = useState<When>(whenOf(rule));
  const n = (id: string) => (nodes ? id : undefined);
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
    <Card form node={n("29:2641")}>
      <Field label="Name" value={r.name} onChange={(name) => set({ name })} node={n("29:2642")} />
      <div data-node={n("29:2649")} className="flex gap-4">
        <div className="w-50 shrink-0"><Select label="When" value={when} options={[{ value: "from", label: "From" }, { value: "subject", label: "Subject" }, { value: "both", label: "From and subject" }]} onChange={setWhen} /></div>
        <div className="w-50 shrink-0"><Select label="Matches" value="contains" options={[{ value: "contains", label: "contains" }]} onChange={() => {}} /></div>
        <div className="min-w-0 flex-1">
          <Field label={when === "both" ? "From contains" : "Text"} value={text} onChange={(v) => set(when === "subject" ? { subjectContains: v } : { fromContains: v })} />
        </div>
        {when === "both" && <div className="min-w-0 flex-1"><Field label="Subject contains" value={r.subjectContains} onChange={(v) => set({ subjectContains: v })} /></div>}
      </div>
      <div data-node={n("29:2671")} className="flex gap-4">
        <div className="w-50 shrink-0"><Select label="Then" value={r.action} options={ACTIONS} onChange={(action) => set({ action, target: "" })} /></div>
        {targets.length > 0 && (
          <div className="min-w-0 flex-1">
            <Select label={r.action === "move" ? "Folder" : "Label"} value={r.target} options={[{ value: "", label: "Choose…" }, ...targets.map((t) => ({ value: t, label: t }))]} onChange={(target) => set({ target })} />
          </div>
        )}
      </div>
      <div data-node={n("29:2686")} className="flex h-10 items-center gap-3">
        <Button variant="primary" disabled={!valid} onClick={() => void save()}>Save rule</Button>
        <Button variant="subtle" onClick={() => onDone(null)}>Cancel</Button>
        <span className="flex-1" />
        {r.id !== 0 && <Button variant="subtle" onClick={() => (void s.deleteRule(r.id), onDone(null))}>Delete rule</Button>}
      </div>
    </Card>
  );
}
