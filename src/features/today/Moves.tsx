import { useState } from "react";
import { businessDate } from "../../lib/todayInsights";
import { Field } from "../../ui/Field";
import { actionFor, sourceKey, type Action } from "../../lib/dayPlan";
import { useApp } from "../../state";
import { MoveCard } from "../../patterns/MoveCard";
import { TodayPanel } from "../../patterns/TodayPanel";
import { Button } from "../../ui/Button";
import { MoveRow, WaitDots } from "../../ui/MoveRow";
import { Text } from "../../ui/Text";
import { TextArea } from "../../ui/TextArea";
import { TextButton } from "../../ui/TextButton";
import { initialsOf } from "../mail-list/rows";
import type { Planner } from "./usePlan";

const reasons: Record<Action, string> = {
  Reply: "Question or request in the subject or preview",
  Review: "Possible review or approval request",
  Task: "Possible action outside mail",
  Check: "Recent focused mail · no clear request",
  Reference: "Possible automatic update",
  Done: "No action needed",
  Waiting: "Tracked manually",
};

export function Moves({ p }: { p: Planner }) {
  const { yours, waiting, t, s, show, seconds } = p;
  const [expanded, expand] = useState(false);
  const [more, toggle] = useState(false);
  const sent = t!.theirMove;
  const count = sent.length + waiting.length;
  const requests = yours.filter(m => p.action(m) !== "Check");
  const ordered = expanded ? [...requests, ...yours.filter(m => p.action(m) === "Check")] : requests.slice(0, 4);
  return <div className="grid gap-4 xl:grid-cols-2">
    <MoveCard title="Your move" subtitle={`Requests you can act on · ${requests.length}`}>
      {ordered.map(m => {
        const name = m.fromName || m.fromAddress;
        const key = sourceKey(m);
        const action = p.action(m);
        return <div key={key} className="pb-2">
          <MoveRow initials={initialsOf(name)} name={name} subject={m.subject} meta="" onOpen={() => void s.openFromToday(m.id)}
            end={<Button size={28} onClick={() => action === "Reply" ? void s.openFromToday(m.id, true) : show("mail", key)}>{action === "Check" ? "Open" : action}</Button>} />
          {p.preference(m) !== 0 && <Text variant="small" tone="secondary">{p.preference(m) > 0 ? "Higher from your past choices" : "Lower from your past choices"}</Text>}
          <div className="pl-12"><TextButton label={p.plan.actions[key] ? "You chose this action" : reasons[action]} onClick={() => show("mail", key)} /></div>
        </div>;
      })}
      {!ordered.length && <Text tone="secondary">No more requests to review.</Text>}
      <div className="flex flex-wrap justify-between gap-2 py-3">
        {(yours.length > 4 || requests.length < yours.length) && <TextButton link label={expanded ? "Show fewer" : `View all ${yours.length} focused messages`} onClick={() => expand(!expanded)} />}
        <TextButton label="Manage actions" onClick={() => show("mail")} />
      </div>
    </MoveCard>
    <div id="waiting" className="flex min-w-0 flex-col">
      <MoveCard title="Their move" subtitle={`What you’re waiting for · ${count}`} mirrored>
        {sent.slice(0, more ? undefined : 4).map(m => {
          const name = m.to.split(",")[0].replace(/<[^>]*>/, "").trim() || m.to;
          const days = Math.min(m.waitDays, Math.max(0, Math.round((seconds - m.date) / 86400)));
          const due = m.dueAt <= seconds;
          const when = new Date(m.dueAt * 1000);
          const label = due ? "Overdue" : when.toDateString() === p.now.toDateString() ? "Due today" : "Upcoming";
          return <div key={m.id} className="pb-2">
            <MoveRow initials={initialsOf(name)} name={`To ${name}`} subject={m.subject} meta={`${days}/${m.waitDays} d`} metaTone={due ? "warning" : "muted"}
              before={<WaitDots days={days} of={m.waitDays} fired={due} />} onOpen={() => show("waiting", sourceKey(m))} />
            <div className="flex flex-wrap items-center justify-between gap-1 pl-12">
              <Text variant="small" tone={due ? "warning" : "secondary"}>{label} · {when.toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" })}</Text>
              <Button size={28} onClick={() => show("waiting", sourceKey(m))}>{due ? "Follow up" : "Open"}</Button>
            </div>
          </div>;
        })}
        {waiting.map(m => <TextButton key={m.id} label={[m.subject, p.plan.reminders?.[sourceKey(m)]].filter(Boolean).join(" · ")} onClick={() => show("mail", sourceKey(m))} />)}
        {!count && <Text tone="secondary">No tracked waiting items.</Text>}
        {sent.length > 4 && <TextButton link label={more ? "Show fewer" : `View all ${count}`} onClick={() => toggle(!more)} />}
      </MoveCard>
    </div>
  </div>;
}

export function MailPage({ p }: { p: Planner }) {
  const { key, all, plan, t, s, save, show } = p;
  const sent = t!.theirMove.find(x => sourceKey(x) === key);
  const m = sent ?? all.find(x => sourceKey(x) === key);
  const [note, setNote] = useState(plan.notes?.[key] ?? "");
  const [task, edit] = useState("");
  if (!m) return <TodayPanel title="Manage actions">
    <Text tone="secondary">Use past completions, priorities and dismissals to order requests from each sender on this device.</Text>
    <Button pressed={plan.personalize !== false} onClick={() => void save({ personalize: plan.personalize === false })}>
      {plan.personalize === false ? "Use personalized order" : "Use newest first"}
    </Button>
    {all.map(x => <TextButton key={x.id} label={`${p.action(x)} · ${x.subject}`} onClick={() => show("mail", sourceKey(x))} />)}
  </TodayPanel>;
  const resolve = async () => {
    if (sent) {
      await s.setFollowUp(sent.id, null);
      const current = useApp.getState().followUp;
      if (current?.id !== sent.id || current.value) return;
    }
    const actions = { ...plan.actions };
    for (const id of Object.keys(actions)) {
      if (actions[id] === "Waiting" && (id === key || t?.covered[id] === key)) actions[id] = "Done";
    }
    const reminders = { ...plan.reminders };
    for (const id of Object.keys(reminders)) if (actions[id] !== "Waiting") delete reminders[id];
    if (await save({ actions, reminders })) {
      await s.loadToday();
      show("home");
    }
  };
  const mark = (action: Action) => {
    void save({ actions: { ...plan.actions, [key]: action }, references: { ...plan.references, [key]: action === "Reference" ? p.day : "" } });
    show("home");
  };
  return <TodayPanel title={m.subject} subtitle={sent ? m.to : m.fromName || m.fromAddress}>
    <Text>{m.preview}</Text>
    {!sent && <Text tone="secondary">Why this appeared · {reasons[actionFor(m)]}</Text>}
    <div className="flex flex-wrap gap-2">
      <Button onClick={() => void s.openFromToday(m.id)}>Open message</Button>
      <Button variant="primary" onClick={() => void s.openFromToday(m.id, true)}>{sent ? "Write follow-up" : "Reply"}</Button>
      {!sent && <>
        <Button onClick={() => p.add(m.subject, m)}>Add to today</Button>
        <Button onClick={() => mark("Reference")}>Keep for today</Button>
        {p.action(m) !== "Waiting" && <Button onClick={() => mark("Waiting")}>Track waiting</Button>}
        <Button onClick={() => mark("Done")}>No action needed</Button>
        {(["Reply", "Review", "Task"] as const).map(a => <Button key={a} onClick={() => mark(a)}>Mark as {a}</Button>)}
      </>}
      {(sent || p.action(m) === "Waiting") && <Button onClick={() => void resolve()}>Resolve</Button>}
    </div>
    <div className="flex flex-wrap items-center gap-2">
      <Text variant="small">Check back in</Text>
      {[1, 3, 5].map(days => <Button key={days} size={28} onClick={async () => {
        const date = businessDate(p.now, days);
        if (sent) {
          await s.setFollowUp(sent.id, new Date(date + "T09:00").getTime() / 1000);
          await s.loadToday();
        } else if (!await save({ actions: { ...plan.actions, [key]: "Waiting" }, reminders: { ...plan.reminders, [key]: date } })) return;
        show("home");
      }}>{days} business {days === 1 ? "day" : "days"}</Button>)}
    </div>
    <Field label="New task from message" value={task} onChange={edit} />
    <Button disabled={!task.trim()} onClick={() => p.add(task, m, undefined, {}, true)}>Create separate task</Button>
    <TextArea label="Private note" value={note} onChange={setNote} />
    <Button onClick={() => { void save({ notes: { ...plan.notes, [key]: note } }); show("home"); }}>Save note</Button>
  </TodayPanel>;
}
