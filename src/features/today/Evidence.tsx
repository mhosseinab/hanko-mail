import { aiOn } from "../../lib/ai";
import { Priorities } from "./Priorities";
import { useState } from "react";
import { dayKey, sourceKey } from "../../lib/dayPlan";
import { TodayPanel } from "../../patterns/TodayPanel";
import { Button } from "../../ui/Button";
import { Field } from "../../ui/Field";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import type { Planner } from "./usePlan";

function Card({ p, item }: { p: Planner; item: Planner["findings"][number] }) {
  const { m, detail } = item;
  const { plan, save, s, show } = p;
  const key = sourceKey(m);
  const [when, edit] = useState(detail.when ?? "");
  const [date, schedule] = useState(detail.when?.slice(0, 10) ?? p.day);
  const due = s.deadlines[m.id];
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(detail.code!);
      s.showToast("Reference copied.");
    } catch { s.showToast("Copy unavailable. Select the reference number instead."); }
  };
  const keep = async () => {
    if (await save({ actions: { ...plan.actions, [key]: "Reference" }, references: { ...plan.references, [key]: date } })) show("home");
  };
  return <section aria-label={m.subject || m.fromAddress}>
    <TodayPanel title={m.subject || "(No subject)"} subtitle={[detail.kind, detail.kind === "Promise" ? "To " + m.to : m.fromAddress,
      new Date(m.date * 1000).toLocaleDateString()].join(" · ")}
      action={<TextButton label="Ignore" onClick={() => void save({ ignored: { ...plan.ignored, [key]: true } })} />}>
      <Text>{detail.evidence}</Text>
      {detail.context && <Text>{detail.context}</Text>}
      {detail.code && <div><Button onClick={() => void copy()}>Copy reference · {detail.code}</Button></div>}
      {due ? <Text tone="brand">Deadline saved · {new Date(due * 1000).toLocaleString()}</Text> :
        detail.when && !detail.reference && <div className="flex flex-wrap items-end gap-3">
          <div><Field label="Proposed deadline" type="datetime-local" value={when} onChange={edit} /></div>
          <Button disabled={!when} onClick={() => void s.setDeadline([m.id], new Date(when).getTime() / 1000)}>Add deadline</Button>
        </div>}
      {detail.reference && <div className="flex flex-wrap items-end gap-3">
        <div><Field label="Show on" type="date" value={date} onChange={schedule} /></div>
        <Button disabled={!date || date < p.day} onClick={() => void keep()}>Keep for this day</Button>
        {plan.references?.[key] && <Text>Scheduled · {plan.references[key]}</Text>}
      </div>}
      <div className="flex flex-wrap gap-2">
        <Button size={32} onClick={() => void s.openFromToday(m.id)}>Open message</Button>
        {p.pool.some(a => a.source === key)
          ? <TextButton link label="View task" onClick={() => show("task", p.pool.find(a => a.source === key)!.id)} />
          : <Button size={32} onClick={() => p.add(detail.kind === "Promise" ? detail.evidence : m.subject, m)}>
            {detail.kind === "Promise" ? "Track promise" : "Add to today"}</Button>}
        <Button size={32} onClick={() => p.add(m.subject, m, undefined, { day: dayKey(p.now, 1) }, true)}>New task tomorrow</Button>
      </div>
    </TodayPanel>
  </section>;
}

export function Evidence({ p }: { p: Planner }) {
  const [refs, choose] = useState(false);
  const items = p.findings.filter(x => x.detail.reference === refs);
  const count = p.findings.filter(x => x.detail.reference).length;
  return <>
    <div className="flex flex-wrap gap-2">
      <Button pressed={!refs} onClick={() => choose(false)}>Worth checking · {p.findings.length - count}</Button>
      <Button pressed={refs} onClick={() => choose(true)}>References · {count}</Button>
    </div>
    <Text tone="secondary">{refs ? "Travel and purchases from saved mail. Check the original for updates." :
      "Suggestions from recent inbox and sent previews. Verify dates in local time. Dates without a time default to 17:00."}</Text>
    {!p.plan.scope && !refs && aiOn(p.s.settings, "ask") && <Priorities p={p} discover />}
    {p.t?.partial && <Text tone="warning">Some folders could not be checked.</Text>}
    {!items.length && <Text>No matches in the last seven days of available previews.</Text>}
    {items.map(item => <Card key={sourceKey(item.m)} p={p} item={item} />)}
    {!p.plan.scope && Object.values(p.plan.ignored ?? {}).some(Boolean) &&
      <TextButton label="Restore ignored suggestions" onClick={() => void p.save({ ignored: {} })} />}
  </>;
}
