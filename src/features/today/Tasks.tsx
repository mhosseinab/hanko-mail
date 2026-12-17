import { useEffect, useState } from "react";
import { dayKey, sourceKey, type Task } from "../../lib/dayPlan";
import { TodayPanel } from "../../patterns/TodayPanel";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Field } from "../../ui/Field";
import { PlanProgress, TaskCircle } from "../../ui/PlanControls";
import { TextArea } from "../../ui/TextArea";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { Priorities } from "./Priorities";
import type { Planner } from "./usePlan";

function Clock({ until }: { until: number }) {
  const [now, set] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => set(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const left = Math.ceil((until - now) / 1000);
  return <Text tone="brand">{left > 0 ? Math.floor(left / 60) + ":" + String(left % 60).padStart(2, "0") : "Time’s up · finish when ready"}</Text>;
}

function Checks({ p, task }: { p: Planner; task: Task }) {
  return task.checks?.map((check, i) => <div key={i} className="flex items-center gap-2">
    <Checkbox label={check.label} checked={check.done} onChange={done => void p.change(task, {
      checks: task.checks?.map((c, j) => i === j ? { ...c, done } : c),
    })} />
    <Text>{check.label}</Text>
  </div>);
}

function Session({ p }: { p: Planner }) {
  const [busy, sending] = useState(false);
  const session = p.plan.session!;
  const task = session.queue.map(id => p.open.find(a => a.id === id)).find(Boolean);
  const end = () => void p.save({ session: undefined });
  if (!task) return <TodayPanel title="That’s a good stopping point." subtitle="Your progress is saved. The rest can wait.">
    <Button onClick={end}>Finish session</Button>
  </TodayPanel>;
  const skip = () => void p.save({ session: { ...session, queue: session.queue.filter(id => id !== task.id) } });
  const mail = p.all.find(m => sourceKey(m) === task.source);
  const quick = mail && p.action(mail) === "Reply" && !p.s.drafts.some(d => d.replyTo?.id === mail.id);
  const send = async () => {
    if (!mail || !task.reply || busy) return;
    sending(true);
    if (await p.s.replyInSession(mail, task.reply)) await p.change(task, { done: true, reply: "" });
    sending(false);
  };
  return <TodayPanel title="10-minute session" compact action={<Clock until={session.until} />}>
    <Text variant="heading">{task.title}</Text>
    {mail && <Text tone="secondary" twoLines>{mail.preview}</Text>}
    <Checks p={p} task={task} />
    {quick && !busy && <TextArea label={`Reply to ${mail.fromAddress}`} value={task.reply ?? ""} onChange={reply => void p.change(task, { reply })} />}
    {busy && <Text>Queuing reply…</Text>}
    <div className="flex flex-wrap gap-2">
      {task.draft && <Button onClick={() => p.resume(task.draft!)}>Resume draft</Button>}
      {mail && !quick && <Button onClick={() => void p.s.openFromToday(mail.id)}>Open message</Button>}
      {quick && <Button variant="primary" disabled={busy || !task.reply?.trim()} onClick={() => void send()}>Send &amp; next</Button>}
      <Button variant={quick ? "subtle" : "primary"} disabled={busy} onClick={() => void p.change(task, { done: true })}>{quick ? "No reply needed" : "Done & next"}</Button>
      <Button disabled={busy} onClick={skip}>Skip</Button>
      <Button variant="subtle" disabled={busy} onClick={end}>End</Button>
    </div>
    <Text variant="small" tone="secondary">New mail stays out of this session. Return to Today after composing.</Text>
  </TodayPanel>;
}

export function PlanCard({ p }: { p: Planner }) {
  const { tasks, open, show, save, change, s, all } = p;
  if (p.plan.session) return <Session p={p} />;
  const start = () => open.length ? void save({ session: { queue: open.map(a => a.id), until: Date.now() + 600000 } }) : show("choose");
  return <TodayPanel title="Your plan for today" subtitle="A little focus. A clear finish."
    action={<Button variant="primary" size={32} onClick={start}>Start session</Button>}>
    {!tasks.length && <Text tone="secondary">Your plan is clear. Choose something below when you’re ready.</Text>}
    {tasks.map(a => {
      const m = all.find(x => sourceKey(x) === a.source);
      const draft = s.drafts.find(d => d.id === a.draft);
      return <div key={a.id} className="flex items-center gap-3 py-1">
        <TaskCircle title={a.title} done={a.done} onClick={() => void change(a, { done: !a.done })} />
        <div className="flex min-w-0 flex-1 flex-col items-start">
          <TextButton big truncate label={a.title} onClick={() => show("task", a.id)} />
          <Text variant="small" tone="secondary" truncate>{draft ? "Saved draft" : m?.fromName || m?.fromAddress || "Personal task"}{a.minutes ? ` · ${a.minutes} min` : ""}{a.day < p.day && " · Carried over"}</Text>
          {draft && p.t?.draftWarnings[draft.id] && <Text tone="warning">{p.t.draftWarnings[draft.id]}</Text>}
        </div>
        {a.done ? <Text tone="success">Done</Text> : draft ? <Button size={28} onClick={() => p.resume(draft.id)}>Resume draft</Button> :
          <Button size={28} onClick={() => m && p.action(m) === "Reply" ? void s.openFromToday(m.id, true) : show("task", a.id)}>{a.checks?.length ? "Open checklist" : m ? p.action(m) : "Open"}</Button>}
      </div>;
    })}
    <div className="mt-auto flex flex-wrap items-center justify-between gap-2 pt-2">
      <PlanProgress done={tasks.length - open.length} total={tasks.length} />
      <TextButton link label="+ Choose a task" onClick={() => show("choose")} />
    </div>
    {s.settings.ai_consent === "yes" && s.settings.ai_ask !== "off" && <Priorities key={p.day} p={p} />}
  </TodayPanel>;
}

export function TaskPage({ p }: { p: Planner }) {
  const a = p.plan.tasks.find(x => x.id === p.key);
  const [title, setTitle] = useState(a?.title ?? "");
  const [minutes, estimate] = useState(String(a?.minutes ?? ""));
  const [check, setCheck] = useState("");
  const { plan, show, save, change, day, now } = p;
  const tomorrow = dayKey(now, 1);
  const home = () => show("home");
  if (p.page === "review") return <TodayPanel title={`${p.tasks.length - p.open.length} finished. ${p.open.length} to decide.`} subtitle="Keep tomorrow intentional. Your drafts and deadlines stay intact.">
    {p.open.map(task => <div className="flex flex-wrap items-center gap-2" key={task.id}>
      <div className="min-w-0 flex-1"><Text>{task.title}</Text></div>
      <Button onClick={() => void change(task, { day: tomorrow })}>Tomorrow</Button>
      <Button onClick={() => { void change(task, { day }); p.s.showToast("Kept in today’s plan."); }}>Keep today</Button>
      <Button onClick={() => void change(task, { day: "" })}>Remove</Button>
    </div>)}
    {!p.open.length && <Text>Nothing left to carry forward.</Text>}
    {p.tasks.filter(t => t.done).map(t => <Text key={t.id} tone="success">Finished · {t.title}</Text>)}
    {plan.tasks.filter(t => t.day > day).map(t => <TextButton key={t.id} label={`Planned for ${t.day === tomorrow ? "tomorrow" : t.day} · ${t.title}`} onClick={() => show("task", t.id)} />)}
  </TodayPanel>;
  if (!a) return <TodayPanel title="Choose a task" subtitle="Pick a few things you can finish today.">
    <Field label="New task" value={title} onChange={setTitle} />
    <Button disabled={!title.trim()} onClick={() => p.add(title)}>Add to today</Button>
    {plan.tasks.filter(t => !t.day || t.day > day).map(t => <TextButton key={t.id} label={t.title} onClick={() => { void change(t, { day }); home(); }} />)}
    {p.drafts.map(d => <TextButton key={d.id} label={`Draft · ${d.subject}`} onClick={() => p.add(d.subject, undefined, d)} />)}
    {p.all.map(m => <TextButton key={m.id} label={m.subject || "(No subject)"} onClick={() => p.add(m.subject, m)} />)}
  </TodayPanel>;
  const mail = p.all.find(m => sourceKey(m) === a.source);
  const up = p.tasks[p.tasks.indexOf(a) - 1];
  return <TodayPanel title={a.title} subtitle="Your plan">
    {mail && <><Text>{mail.preview}</Text><div className="flex gap-2">
      <Button onClick={() => void p.s.openFromToday(mail.id)}>Open message</Button>
      <Button onClick={() => void p.s.openFromToday(mail.id, true)}>Reply</Button>
    </div></>}
    <Checks p={p} task={a} />
    <Field label="Add a checklist item" value={check} onChange={setCheck} />
    <Field label="Outcome" value={title} onChange={setTitle} />
    <Field label="Minutes" type="number" value={minutes} onChange={estimate} />
    <Field label="Plan for" type="date" value={a.day} onChange={date => { if (date) void change(a, { day: date }); }} />
    <div className="flex flex-wrap gap-2">
      <Button variant="primary" disabled={!title.trim() || (!!minutes && !(Number(minutes) > 0))} onClick={() => {
        void change(a, { title: title.trim(), minutes: Number(minutes), checks: check.trim() ? [...a.checks ?? [], { label: check.trim(), done: false }] : a.checks });
        home();
      }}>Save</Button>
      {up && <Button onClick={() => void save({ tasks: plan.tasks.map(x => x === up ? a : x === a ? up : x) })}>Move up</Button>}
      <Button onClick={() => { void change(a, { done: !a.done }); home(); }}>{a.done ? "Reopen" : "Mark complete"}</Button>
      <Button onClick={() => { void change(a, { day: "" }); home(); }}>Remove from today</Button>
    </div>
  </TodayPanel>;
}
