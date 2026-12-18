import { useState } from "react";
import { callLink } from "../../lib/callLink";
import { MeetingLinks } from "./Links";
import { Field } from "../../ui/Field";
import { Select } from "../../ui/Select";
import type { Repeat } from "../../lib/workHours";
import { changes, dayKey, sourceKey, type Pack } from "../../lib/dayPlan";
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
  const caught = prior && !count && !s.todayError && !t.unavailable && !s.failed;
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
  const [pack, update] = useState<Pack>(plan.packs?.[id] ?? { mail: [], tasks: [], files: [], project: p.project });
  const [action, type] = useState("");
  const [date, schedule] = useState(p.day);
  const persist = (reviewed = pack.reviewed) => save({ notes: { ...plan.notes, [id]: note },
    packs: { ...plan.packs, [id]: { ...pack, project: pack.project?.trim(), reviewed } } });
  if (!e) return <TodayPanel title="Next up" compact>
    <Text>{t.unavailable ? "Calendar unavailable" : "No remaining calendar events."}</Text>
    <Button onClick={() => t.unavailable ? void s.loadToday() : s.setView("calendar")}>{t.unavailable ? "Retry" : "Open calendar"}</Button>
  </TodayPanel>;
  const call = e.end > seconds && callLink(e.video);
  const suggested = p.library.filter(m => guests.some(g => g.address.toLowerCase() === m.fromAddress.toLowerCase()));
  const checks = plan.preparation?.[id] ?? [];
  return <TodayPanel title={preparing ? e.end <= seconds ? "After the meeting" : "Before you join" : "Next up"} compact>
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
      <MeetingLinks p={p} pack={pack} update={update} />
      {p.pool.filter(a => a.event === id).map(task => <TextButton key={task.id} label={task.title} onClick={() => show("task", task.id)} />)}
      <TextArea label="Private preparation notes" value={note} onChange={setNote} />
      <div><Button variant="primary" onClick={async () => { if (await persist()) show("home"); }}>Save preparation</Button></div>
      <Text variant="strong">Follow-through</Text>
      <div className="grid gap-3 md:grid-cols-2">
        <Field label="Meeting action" value={action} onChange={type} />
        <Field type="date" label="Next check" value={date} onChange={schedule} />
      </div>
      <div className="flex flex-wrap gap-2">
        <Button disabled={!date || !action.trim()} onClick={async () => {
          if (await persist()) p.add(action, undefined, undefined, { event: id, project: pack.project?.trim(), day: date, account: e.accountId, links: pack.mail });
        }}>Create action</Button>
        <Button onClick={async () => { if (await persist()) s.compose({ subject: "Follow-up · " + e.title }); }}>Draft follow-up</Button>
        {e.end <= seconds && <Button onClick={async () => { if (await persist(true)) show("home"); }}>Finish review</Button>}
      </div>
    </>}
    <div className="mt-auto"><Text variant="small" tone="secondary">{e.end <= seconds ? "Ended" : e.at <= seconds ? "In progress" : `Starts in ${Math.ceil((e.at - seconds) / 60)} min`} · {p.has("mail") && p.has("moves") ? suggested.length + " messages from attendees" : "Checking related mail…"}</Text></div>
  </TodayPanel>;
}

export function Reading({ p }: { p: Planner }) {
  const [kind, pick] = useState<"newsletters" | "notices">("newsletters");
  const { plan, save, s, show, now } = p;
  const [clock, choose] = useState(plan.reading ? time(plan.reading / 1000) : "18:00");
  const [repeat, setRepeat] = useState<Repeat>(plan.repeat ?? "once");
  const at = new Date(dayKey(now) + "T" + clock);
  if (at <= now) at.setDate(at.getDate() + 1);
  while (repeat === "weekdays" && at.getDay() % 6 === 0) at.setDate(at.getDate() + 1);
  const when = dayKey(at) === p.day ? "today" : dayKey(at) === dayKey(now, 1) ? "tomorrow" : dayKey(at);
  const scheduled = !!plan.reading && ((plan.repeat ?? "once") !== "once" || plan.reading >= now.getTime() || dayKey(new Date(plan.reading)) === p.day);
  return <TodayPanel title="A little reading, on your terms" subtitle="The latest five in each category">
    <div className="flex flex-wrap gap-2">
      <Button pressed={kind === "newsletters"} onClick={() => pick("newsletters")}>Newsletters</Button>
      <Button pressed={kind === "notices"} onClick={() => pick("notices")}>Notifications</Button>
    </div>
    {p.t!.reading[kind].map(m => <TextButton key={m.id} label={m.subject} onClick={() => void s.openFromToday(m.id)} />)}
    {!p.t!.reading[kind].length && <Text>Nothing here yet.</Text>}
    <Button onClick={() => s.selectFolder(kind === "newsletters" ? -14 : -15)}>View all</Button>
    <div className="grid gap-3 md:grid-cols-2">
      <Field label="Reading hour" type="time" value={clock} onChange={choose} />
      <Select<Repeat> label="Repeat" value={repeat} onChange={setRepeat} options={[
        { value: "once", label: "Once" }, { value: "daily", label: "Every day" }, { value: "weekdays", label: "Weekdays" },
      ]} />
    </div>
    <Button disabled={!clock} onClick={() => { void save({ reading: at.getTime(), repeat }); show("home"); }}>
      {clock ? "Schedule reading · " + when + " at " + clock : "Choose a time"}
    </Button>
    {scheduled && <Button onClick={() => { void save({ reading: undefined, repeat: undefined }); show("home"); }}>Remove reading time</Button>}
  </TodayPanel>;
}
