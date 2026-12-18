import { useState } from "react";
import { callLink } from "../../lib/callLink";
import { changes, sourceKey } from "../../lib/dayPlan";
import { TodayPanel } from "../../patterns/TodayPanel";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Text } from "../../ui/Text";
import { TextArea } from "../../ui/TextArea";
import { TextButton } from "../../ui/TextButton";
import { time, type Planner } from "./usePlan";

export function Brief({ p }: { p: Planner }) {
  const { plan, s, show, save } = p;
  const t = p.t!;
  const prior = plan.review;
  const diff = changes(prior ?? { at: t.asOf, events: {}, waiting: [] }, t.recent, t.meetings);
  const inbox = diff.mail.filter(m => !t.replies.some(r => r.id === m.id));
  const count = diff.moved.length + inbox.length + t.replies.length;
  const caught = prior && !count && !s.todayError && !t.unavailable && !Object.values(s.progress).some(x => x.phase === "error");
  const mark = async () => {
    if (await save({ review: { at: t.asOf, events: t.unavailable ? prior?.events ?? {} : Object.fromEntries(t.meetings.map(e => [e.id, e.at])), waiting: [...t.theirMove, ...p.waiting].map(sourceKey) } })) {
      show("home");
      void s.loadToday();
    }
  };
  if (p.page === "changes") return <TodayPanel title="A quick catch-up" subtitle="Based on locally available inbox mail and today’s calendar.">
    {t.replies.map(m => <TextButton key={m.id} label={`Reply · ${m.subject}`} onClick={() => void s.openFromToday(m.id)} />)}
    {inbox.map(m => <TextButton key={m.id} label={`${m.fromName || m.fromAddress} · ${m.subject}`} onClick={() => void s.openFromToday(m.id)} />)}
    {diff.moved.map(e => <TextButton key={e.id} label={`${e.title} moved to ${time(e.at)}`} onClick={() => s.openEventFromToday(e.id)} />)}
    {!count && <Text>{prior ? "No changes found in the available data." : "Mark this review to start tracking changes."}</Text>}
    <Button variant="primary" disabled={s.todayError} onClick={() => void mark()}>Mark reviewed</Button>
  </TodayPanel>;
  return <TodayPanel compact title={caught ? "You’re caught up." : "Since your last review"}
    action={<TextButton link label="See changes" iconEnd="arrow-right" onClick={() => show("changes")} />}
    subtitle={prior ? `${t.replies.length} replies · ${inbox.length} new inbox messages · ${diff.moved.length} meetings moved` : "Mark your first review to start tracking changes."} />;
}

export function NextUp({ p }: { p: Planner }) {
  const { s, plan, seconds, save, show } = p;
  const t = p.t!;
  // Refresh the home card freely. An open editor belongs to the event and day it started on.
  const preparing = p.page === "prepare";
  const [editor] = useState(() => ({
    event: p.key ? t.meetings.find(m => String(m.id) === p.key) : p.meeting,
    guests: p.key ? [] : t.guests,
    day: p.day,
  }));
  const e = preparing ? editor.event : p.meeting;
  const guests = preparing ? editor.guests : t.guests;
  const id = "event-" + e?.id + "-" + (preparing ? editor.day : p.day);
  const [note, setNote] = useState(plan.notes?.[id] ?? "");
  if (!e) return <TodayPanel title="Next up" compact>
    <Text>{t.unavailable ? "Calendar unavailable" : "No remaining calendar events."}</Text>
    <Button onClick={() => t.unavailable ? void s.loadToday() : s.setView("calendar")}>{t.unavailable ? "Retry" : "Open calendar"}</Button>
  </TodayPanel>;
  const call = e.end > seconds && callLink(e.video);
  const suggested = p.all.filter(m => guests.some(g => g.address.toLowerCase() === m.fromAddress.toLowerCase()));
  const checks = plan.preparation?.[id] ?? [];
  return <TodayPanel title={preparing ? "Before you join" : "Next up"} compact>
    <Text variant="subject">{time(e.at)} — {time(e.end)}</Text>
    <Text variant="strong">{e.title}</Text>
    <Text tone="secondary" variant="small">{guests.map(g => g.name || g.address).join(", ") || e.location}</Text>
    <div className="flex flex-wrap gap-2">
      {preparing ? <Button onClick={() => s.openEventFromToday(e.id)}>Event details</Button> : <Button size={32} onClick={() => show("prepare")}>Prepare</Button>}
      {call && <Button size={32} iconStart="video" onClick={() => call.lookAlike ? s.openEventFromToday(e.id) : s.openLink(call.url)}>Join</Button>}
    </div>
    {call && <Text variant="small" tone={call.lookAlike ? "warning" : "secondary"}>{call.lookAlike ? "Check this address · " : ""}{call.host}</Text>}
    {preparing && <>
      {["Review the agenda", "Check related mail", "List questions and decisions"].map(label =>
        <div key={label} className="flex items-center gap-2">
          <Checkbox checked={checks.includes(label)} label={label} onChange={on => void save({
            preparation: { ...plan.preparation, [id]: on ? [...checks, label] : checks.filter(x => x !== label) },
          })} />
          <Text>{label}</Text>
        </div>)}
      {suggested.map(m => <TextButton key={m.id} label={`From an attendee · ${m.subject}`} onClick={() => void s.openFromToday(m.id)} />)}
      {p.open.map(task => <TextButton key={task.id} label={task.title} onClick={() => show("task", task.id)} />)}
      <TextArea label="Private preparation notes" value={note} onChange={setNote} />
      <Button variant="primary" onClick={async () => { if (await save({ notes: { ...plan.notes, [id]: note } })) show("home"); }}>Save preparation</Button>
    </>}
    <div className="mt-auto"><Text variant="small" tone="secondary">{e.end <= seconds ? "Ended" : e.at <= seconds ? "In progress" : `Starts in ${Math.ceil((e.at - seconds) / 60)} min`} · {suggested.length} messages from attendees</Text></div>
  </TodayPanel>;
}

export function Reading({ p }: { p: Planner }) {
  const [kind, pick] = useState<"newsletters" | "notices">("newsletters");
  const { plan, save, s, show, now } = p;
  const at = new Date(now);
  at.setHours(18, 0, 0, 0);
  if (at <= now) at.setDate(at.getDate() + 1);
  const scheduled = !!plan.reading && plan.reading > now.getTime();
  return <TodayPanel title="A little reading, on your terms" subtitle="The latest five in each category">
    <div className="flex flex-wrap gap-2">
      <Button pressed={kind === "newsletters"} onClick={() => pick("newsletters")}>Newsletters</Button>
      <Button pressed={kind === "notices"} onClick={() => pick("notices")}>Notifications</Button>
    </div>
    {p.t!.reading[kind].map(m => <TextButton key={m.id} label={m.subject} onClick={() => void s.openFromToday(m.id)} />)}
    {!p.t!.reading[kind].length && <Text>Nothing here yet.</Text>}
    <Button onClick={() => s.selectFolder(kind === "newsletters" ? -14 : -15)}>View all</Button>
    <Button onClick={() => { void save({ reading: scheduled ? undefined : at.getTime() }); show("home"); }}>
      {scheduled ? "Remove reading time" : `Schedule reading · ${at.getDate() === now.getDate() ? "today" : "tomorrow"} at 18:00`}
    </Button>
  </TodayPanel>;
}
