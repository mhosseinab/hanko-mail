import { useState } from "react";
import { aiOn } from "../../lib/ai";
import { dayKey, sourceKey } from "../../lib/dayPlan";
import { TodayPanel } from "../../patterns/TodayPanel";
import { Button } from "../../ui/Button";
import { Field } from "../../ui/Field";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { Priorities } from "./Priorities";
import { time, type Planner } from "./usePlan";

function capacity(p: Planner) {
  const planned = p.ready.reduce((n, a) => n + (a.minutes || 10), 0);
  if (!p.has("calendar")) return { text: "Checking your calendar…", over: false };
  if (!p.free) return { text: "Capacity unavailable", over: false };
  const left = p.free.minutes - planned;
  return { over: left < 0, text: planned + " min planned · " + (left < 0 ? -left + " min over capacity" : p.free.minutes + " min available") };
}

export function Toolbar({ p }: { p: Planner }) {
  const { show, now } = p;
  const weekend = now.getDay() % 6 === 0;
  const evening = time(p.seconds) >= p.hours.end;
  const name = p.project ?? p.s.accounts.find(a => a.id === p.account)?.address;
  const load = capacity(p);
  const count = p.findings.filter(x => !x.detail.reference).length;
  return <div className="flex flex-wrap items-center justify-between gap-2">
    <div className="flex flex-wrap items-center gap-3">
      <TextButton link truncate label={name || "Plan & views"} onClick={() => show("views")} />
      <TextButton label={"Worth checking" + (count ? " · " + count : "")} onClick={() => show("check")} />
      <TextButton link={weekend} label="Weekly review" onClick={() => show("week")} />
    </div>
    <Text tone={load.over ? "warning" : "secondary"} variant="small">
        {weekend ? "Weekend · " : evening ? "Wrap up · " : now.getHours() < 11 ? "Morning · " : ""}{load.text}</Text>
  </div>;
}

export function Views({ p }: { p: Planner }) {
  const [hours, set] = useState(p.hours);
  const [project, name] = useState("");
  const { plan, save, show } = p;
  const projects = new Set([...plan.projects ?? [], ...plan.tasks.map(a => a.project), ...Object.values(plan.packs ?? {}).map(a => a.project)]);
  const switchTo = async (scope = "", projects = plan.projects) => {
    if (await save({ scope, projects })) show("home");
  };
  const valid = hours.start && hours.end && hours.lunch && hours.start < hours.end &&
    [hours.pause, hours.buffer].every(n => Number.isInteger(n) && n >= 0 && n <= 1440);
  return <>
    <TodayPanel title="Plan & views" subtitle={plan.session ? "Finish the session to switch views." : "Choose a project or mailbox for Today."}>
      <div className="flex flex-wrap gap-2">
        <Button disabled={!!plan.session} pressed={!plan.scope} onClick={() => void switchTo()}>All accounts</Button>
        {p.s.accounts.map(a => <Button disabled={!!plan.session} key={a.id} pressed={p.account === a.id} onClick={() => void switchTo("account:" + a.id)}>{a.address}</Button>)}
        {[...projects].map(x => x && <Button disabled={!!plan.session} key={x} pressed={p.project === x} onClick={() => void switchTo("project:" + x)}>Project · {x}</Button>)}
      </div>
      <div className="flex items-end gap-2">
        <Field label="New project" value={project} onChange={name} />
        <Button disabled={!project.trim() || !!plan.session} onClick={() => void switchTo("project:" + project.trim(), [...plan.projects ?? [], project.trim()])}>Create</Button>
      </div>
    </TodayPanel>
    <TodayPanel title="Working hours" subtitle="Local time across all views. Estimates allow 10 minutes for tasks without a duration and exclude blocked work.">
      <div className="grid gap-3 md:grid-cols-3">
        {(["start", "end", "lunch"] as const).map(k => <Field key={k} type="time" label={{ start: "Start work", end: "End work", lunch: "Lunch" }[k]}
          value={hours[k]} onChange={v => set({ ...hours, [k]: v })} />)}
        {(["pause", "buffer"] as const).map(k => <Field key={k} type="number" label={k === "pause" ? "Lunch minutes" : "Meeting buffer (min)"}
          value={String(hours[k])} onChange={v => set({ ...hours, [k]: Number(v) })} />)}
      </div>
      <div><Button variant="primary" disabled={!valid} onClick={async () => { if (await save({ hours })) show("home"); }}>Save hours</Button></div>
    </TodayPanel>
    <TodayPanel title="Available today" subtitle={capacity(p).text}>
      <div className="flex flex-wrap gap-3">
        {p.free?.gaps.map(g => <Text key={g.at}>{time(g.at)} – {time(g.end)}</Text>)}
      </div>
    </TodayPanel>
  </>;
}

export function Week({ p }: { p: Planner }) {
  const offset = (p.now.getDay() + 6) % 7;
  const monday = dayKey(p.now, -offset), next = dayKey(p.now, 7 - offset), end = dayKey(p.now, 14 - offset);
  const finished = p.pool.filter(a => a.done && (a.completed ?? a.day) >= monday && (a.completed ?? a.day) <= p.day);
  const open = p.pool.filter(a => !a.done && a.day && a.day < end);
  const t = p.t!;
  const waiting = [...t.theirMove, ...p.waiting];
  return <>
    <TodayPanel title="Weekly review" subtitle={monday + " – " + dayKey(p.now, 6 - offset) + " · " + finished.length + " finished"}>
      {finished.map(a => <Text tone="success" key={a.id}>Finished · {a.title}</Text>)}
      {!finished.length && <Text>No tasks finished yet this week.</Text>}
      {!p.plan.scope && aiOn(p.s.settings, "ask") && <Priorities p={p} week />}
    </TodayPanel>
    <div className="grid gap-4 lg:grid-cols-2">
      {[false, true].map(future => <TodayPanel key={String(future)} title={future ? "Next week" : "Still open"}>
        {!open.some(a => (a.day >= next) === future) && <Text>No tasks planned.</Text>}
        {open.filter(a => (a.day >= next) === future).map(a => <TextButton key={a.id}
          label={[a.day, a.title, a.blocked?.reason, (a.postponed ?? 0) >= 2 && "Repeatedly moved"].filter(Boolean).join(" · ")} onClick={() => p.show("task", a.id)} />)}
        {t.deadlines.filter(d => (dayKey(new Date(d.at * 1000)) >= next) === future).map(d => <TextButton key={d.id}
          label={[d.at < p.seconds ? "Overdue" : "Due", new Date(d.at * 1000).toLocaleDateString(), d.subject].join(" · ")} onClick={() => void p.s.openFromToday(d.id)} />)}
      </TodayPanel>)}
    </div>
    <TodayPanel title="Waiting" subtitle={waiting.length + (waiting.length === 1 ? " conversation" : " conversations")}>
      {waiting.map(m => <TextButton key={m.id} label={["dueAt" in m && typeof m.dueAt === "number" ?
          (m.dueAt <= p.seconds ? "Overdue" : new Date(m.dueAt * 1000).toLocaleDateString()) : p.plan.reminders?.[sourceKey(m)], m.subject].filter(Boolean).join(" · ")}
        onClick={() => p.show("mail", sourceKey(m))} />)}
    </TodayPanel>
  </>;
}
