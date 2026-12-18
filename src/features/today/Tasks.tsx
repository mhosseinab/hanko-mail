import { aiOn } from "../../lib/ai";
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
import { FirstStep, focusPlan, ProgressCheck } from "./Planning";
import { TaskDetails } from "./Links";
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

function Checks({ items, update }: { items: Task["checks"]; update: (checks: NonNullable<Task["checks"]>) => void }) {
  return items?.map((check, i) => <div key={i} className="flex items-center gap-2">
    <Checkbox label={check.label} checked={check.done} onChange={done =>
      update(items.map((c, j) => i === j ? { ...c, done } : c))} />
    <Text>{check.label}</Text>
  </div>);
}

function Session({ p }: { p: Planner }) {
  const [busy, sending] = useState(false);
  const session = p.plan.session!;
  const task = session.queue.map(id => p.ready.find(a => a.id === id)).find(Boolean);
  const end = () => void p.save({ session: undefined });
  if (!task) return <TodayPanel title="That’s a good stopping point." subtitle="Your progress is saved. The rest can wait.">
    <Button onClick={end}>Finish session</Button>
  </TodayPanel>;
  const skip = () => void p.save({ session: { ...session, queue: session.queue.filter(id => id !== task.id) } });
  const mail = p.library.find(m => sourceKey(m) === task.source);
  const quick = mail && mail.fromAddress.toLowerCase() !== mail.accountAddress.toLowerCase() && p.action(mail) === "Reply" && !p.s.drafts.some(d => d.replyTo?.id === mail.id);
  const send = async () => {
    if (!mail || !task.reply || busy) return;
    sending(true);
    if (await p.s.replyInSession(mail, task.reply)) await p.change(task, { done: true, reply: "" });
    sending(false);
  };
  return <TodayPanel title={`${session.minutes ?? 10}-minute session`} compact action={<Clock until={session.until} />}>
    <Text variant="heading">{task.title}</Text>
    {mail && <Text tone="secondary" twoLines>{mail.preview}</Text>}
    {task.note && <Text>{task.note}</Text>}
    {p.library.filter(m => task.links?.includes(sourceKey(m))).map(m =>
      <TextButton key={m.id} truncate label={"Linked mail · " + m.subject} onClick={() => void p.s.openFromToday(m.id)} />)}
    <Checks items={task.checks} update={checks => void p.change(task, { checks })} />
    {quick && !busy && <TextArea label={`Reply to ${mail.fromAddress}`} value={task.reply ?? ""} onChange={reply => void p.change(task, { reply })} />}
    {busy && <Text>Queuing reply…</Text>}
    <div className="flex flex-wrap gap-2">
      {task.draft && p.s.drafts.some(d => d.id === task.draft) && <Button onClick={() => p.resume(task.draft!)}>Resume draft</Button>}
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
  const { tasks, open, show, save, change, s, library } = p;
  const session = p.plan.session;
  const [, refresh] = useState(0);
  useEffect(() => {
    if (!session || session.until <= Date.now()) return;
    const timer = setTimeout(() => refresh(n => n + 1), session.until - Date.now() + 1);
    return () => clearTimeout(timer);
  }, [session?.until]);
  if (session && session.until > Date.now() && (!session.day || session.day === p.day)) return <Session p={p} />;
  const { start, minutes, fit, remaining, next } = focusPlan(p);
  const subtitle = !p.has("calendar") || !p.ready.length ? undefined : !minutes ? "Less than a minute before the next break."
    : [`${minutes} min focus`, next && `before ${next.title}`, fit !== p.ready[0] && `Start with ${fit?.title}`].filter(Boolean).join(" · ");
  return <TodayPanel title="Your plan for today" subtitle={subtitle}
    action={!session && p.ready.length > 0 && <Button variant="primary" size={32} disabled={!p.has("calendar") || !minutes} onClick={start}>Start session</Button>}>
    {session && <div className="flex flex-wrap items-center gap-2">
      <Text>Session ended · {remaining.length} left</Text>
      {!!remaining.length && <Button size={32} disabled={!p.has("calendar") || !minutes} onClick={start}>Resume session</Button>}
      <Button size={32} onClick={() => void save({ session: undefined })}>Finish session</Button>
    </div>}
    {!tasks.length && <FirstStep p={p} />}
    {tasks.map(a => {
      const m = library.find(x => sourceKey(x) === a.source);
      const draft = s.drafts.find(d => d.id === a.draft);
      const sent = m && m.accountAddress.toLowerCase() === m.fromAddress.toLowerCase();
      return <div key={a.id} className="flex items-center gap-3 py-1">
        <TaskCircle title={a.title} done={a.done} onClick={() => void change(a, { done: !a.done })} />
        <div className="flex min-w-0 flex-1 flex-col items-start">
          <TextButton big truncate label={a.title} onClick={() => show("task", a.id)} />
          <Text variant="small" tone="secondary" truncate>{draft ? "Saved draft" : m?.fromName || m?.fromAddress || (a.source && !p.has("moves") ? "Checking linked mail…" : "Personal task")}{a.minutes ? ` · ${a.minutes} min` : ""}{a.day < p.day && " · Carried over"}</Text>
          {!a.done && a.blocked && <Text variant="small" tone="warning">{a.blocked.reason} · {
            a.blocked.source && (p.t?.incoming[a.blocked.source] ?? 0) > a.blocked.since ? "New reply · review"
            : a.blocked.review <= p.day ? "Review now" : "Check " + a.blocked.review}</Text>}
          <ProgressCheck p={p} task={a} />
          {draft && p.t?.draftWarnings[draft.id] && <Text tone="warning">{p.t.draftWarnings[draft.id]}</Text>}
        </div>
        {a.done ? <Text tone="success">Done</Text> : a.blocked ? <Button size={28} onClick={() => void change(a, { blocked: undefined })}>Unblock</Button> : draft ? <Button size={28} onClick={() => p.resume(draft.id)}>Resume draft</Button> :
          <Button size={28} onClick={() => m && !sent && p.action(m) === "Reply" ? void s.openFromToday(m.id, true) : show("task", a.id)}>{a.checks?.length ? "Open checklist" : m && !sent ? p.action(m) : "Open"}</Button>}
      </div>;
    })}
    <div className="mt-auto flex flex-wrap items-center justify-between gap-2 pt-2">
      {!!tasks.length && <PlanProgress done={tasks.length - open.length} total={tasks.length} />}
      <TextButton link label="+ Choose a task" onClick={() => show("choose")} />
    </div>
    {!p.plan.scope && aiOn(s.settings, "ask") && <Priorities key={p.day} p={p} />}
  </TodayPanel>;
}

export function TaskPage({ p }: { p: Planner }) {
  const a = p.plan.tasks.find(x => x.id === p.key);
  const [details, update] = useState(a);
  const [title, setTitle] = useState(a?.title ?? "");
  const [minutes, estimate] = useState(String(a?.minutes ?? ""));
  const [date, setDate] = useState(a?.day ?? "");
  const [checks, setChecks] = useState(a?.checks);
  const [check, setCheck] = useState("");
  const { plan, show, save, change, day, now } = p;
  const tomorrow = dayKey(now, 1);
  const home = () => show("home");
  const undecided = p.open.filter(t => t.keptOn !== day);
  if (p.page === "review") return <TodayPanel title={`${p.tasks.length - p.open.length} finished. ${undecided.length} to decide.`} subtitle="Keep tomorrow intentional. Your drafts and deadlines stay intact.">
    {undecided.map(task => <div className="flex flex-wrap items-center gap-2" key={task.id}>
      <div className="min-w-0 flex-1"><Text>{task.title}</Text></div>
      {((task.postponed ?? 0) >= 2 || task.day < dayKey(now, -1)) &&
        <TextButton link label="Carried again · split, block or reschedule" onClick={() => show("task", task.id)} />}
      <Button onClick={() => void change(task, { day: tomorrow, blocked: task.blocked && { ...task.blocked, since: p.seconds, review: task.blocked.review > tomorrow ? task.blocked.review : tomorrow } })}>Tomorrow</Button>
      <Button onClick={() => void change(task, { day, keptOn: day })}>Keep today</Button>
      <Button onClick={() => void change(task, { day: "" })}>Remove</Button>
    </div>)}
    {!undecided.length && <Text>Nothing left to decide.</Text>}
    {p.open.filter(t => t.keptOn === day).map(task => <div key={task.id} className="flex items-center justify-between gap-2">
      <Text>Kept today · {task.title}</Text>
      <Button label={`Undo keep · ${task.title}`} onClick={() => void change(task, { keptOn: undefined })}>Undo</Button>
    </div>)}
    {p.tasks.filter(t => t.done).map(t => <Text key={t.id} tone="success">Finished · {t.title}</Text>)}
    {p.pool.filter(t => t.day > day).map(t => <TextButton key={t.id} label={`Planned for ${t.day === tomorrow ? "tomorrow" : t.day} · ${t.title}`} onClick={() => show("task", t.id)} />)}
  </TodayPanel>;
  if (!a) return <TodayPanel title="Choose a task" subtitle="Pick a few things you can finish today.">
    <Field label="New task" value={title} onChange={setTitle} />
    <Button disabled={!title.trim()} onClick={() => p.add(title)}>Add to today</Button>
    {p.pool.filter(t => !t.day || t.day > day).map(t => <TextButton key={t.id} label={t.title} onClick={() => { void change(t, { day }); home(); }} />)}
    {p.drafts.map(d => <TextButton key={d.id} label={`Draft · ${d.subject}`} onClick={() => p.add(d.subject, undefined, d)} />)}
    {p.all.map(m => <TextButton key={m.id} label={m.subject || "(No subject)"} onClick={() => p.add(m.subject, m)} />)}
  </TodayPanel>;
  const mail = p.library.find(m => sourceKey(m) === a.source);
  const up = p.tasks[p.tasks.indexOf(a) - 1];
  return <TodayPanel title={a.title} subtitle="Your plan">
    {mail && <><Text>{mail.preview}</Text><div className="flex gap-2">
      <Button onClick={() => void p.s.openFromToday(mail.id)}>Open message</Button>
      <Button onClick={() => void p.s.openFromToday(mail.id, true)}>Reply</Button>
    </div></>}
    {a.event && p.t?.meetings.map(e => a.event === "event-" + e.id + "-" + p.day &&
      <TextButton link key={e.id} label={"Meeting · " + e.title} onClick={() => show("prepare", String(e.id))} />)}
    <Checks items={checks} update={setChecks} />
    <Field label="Add a checklist item" value={check} onChange={setCheck} />
    <Field label="Outcome" value={title} onChange={setTitle} />
    <div className="grid gap-3 md:grid-cols-2">
      <Field label="Minutes" type="number" value={minutes} onChange={estimate} />
      <Field label="Plan for" type="date" value={date} onChange={setDate} />
    </div>
    {details && <TaskDetails p={p} task={details} update={update} />}
    <div className="flex flex-wrap gap-2">
      <Button variant="primary" disabled={!!(details?.blocked && !details.blocked.review) || !date || !title.trim() || (!!minutes && !(Number(minutes) > 0))} onClick={async () => {
        const saved = await change(a, {
          project: details?.project?.trim(), note: details?.note, links: details?.links,
          blocked: details?.blocked?.reason.trim() ? details.blocked : undefined,
          day: date, title: title.trim(), minutes: minutes ? Number(minutes) : undefined,
          checks: check.trim() ? [...checks ?? [], { label: check.trim(), done: false }] : checks,
        });
        if (saved) home();
      }}>Save</Button>
      {up && <Button onClick={() => void save({ tasks: plan.tasks.map(x => x === up ? { ...a, prioritized: true } : x === a ? up : x) })}>Move up</Button>}
      <Button onClick={() => { void change(a, { done: !a.done }); home(); }}>{a.done ? "Reopen" : "Mark complete"}</Button>
      <Button onClick={() => { void change(a, { day: "" }); home(); }}>Remove from today</Button>
    </div>
  </TodayPanel>;
}
