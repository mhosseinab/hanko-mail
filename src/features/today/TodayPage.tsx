import { useState } from "react";
import { DayLine, type DayPin } from "../../patterns/DayLine";
import { QuietPile } from "../../patterns/QuietPile";
import { PendingPanel, TodayStatus } from "../../patterns/TodayLoading";
import { TodayPanel } from "../../patterns/TodayPanel";
import { Surface } from "../../ui/Surface";
import { Button } from "../../ui/Button";
import { CountPill } from "../../ui/CountPill";
import { PileTile } from "../../ui/PileTile";
import { PostmarkStamp } from "../../ui/PostmarkStamp";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { fraction, pinTime, placePins } from "../../lib/dayLine";
import { Toolbar, Views, Week } from "./Views";
import { Evidence } from "./Evidence";
import { readingTime } from "../../lib/workHours";
import { dayKey, sourceKey } from "../../lib/dayPlan";
import { PlanCard, TaskPage } from "./Tasks";
import { MailPage, Moves } from "./Moves";
import { Brief, NextUp, Reading } from "./Context";
import { time, usePlan, type Planner } from "./usePlan";

function Agenda({ p }: { p: Planner }) {
  const { t, s, now, seconds, plan, save } = p;
  const [width, setWidth] = useState(980);
  const startOfDay = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000;
  const raw = [
    ...(t?.due ?? []).map((d) => ({ key: `d${d.id}`, at: Math.max(d.at, startOfDay), label: `${pinTime(d.at, startOfDay)} · ${d.subject}`, icon: "hourglass" as const, tone: "warning" as const, onClick: () => void s.openFromToday(d.id) })),
    ...(t?.returning ?? []).map((m) => ({ key: `r${m.id}`, at: m.snoozedUntil!, label: `${time(m.snoozedUntil!)} · ${m.subject} comes back`, icon: "clock" as const, tone: "neutral" as const, onClick: () => void s.openFromToday(m.id) })),
    ...(t?.meetings ?? []).map((e) => ({ key: `e${e.id}`, at: e.at, label: `${time(e.at)} · ${e.title}`, icon: "video" as const, tone: "brand" as const, onClick: () => s.openEventFromToday(e.id) })),
  ];
  const placed = placePins(raw, width);
  const pin = (p: (typeof raw)[number], x = 0, lane: 0 | 1 = 0, flip = false): DayPin => ({ key: p.key, x, lane, flip, label: p.label, icon: p.icon, tone: p.tone, past: p.at * 1000 < now.getTime(), onClick: p.onClick });
  const pins = placed.map((p) => pin(p.pin, p.x, p.lane, p.flip));
  const more = raw.filter((r) => !placed.some((p) => p.pin === r)).sort((a, b) => a.at - b.at).map((r) => pin(r));
  const block = plan.block && plan.block + 900 > seconds ? plan.block : null;
  const slot = p.free?.gaps.find(g => Math.ceil(g.at / 300) * 300 + 900 <= g.end);
  const start = slot && Math.ceil(slot.at / 300) * 300;
  const room = !!start;
  if (raw.length > 6 && !block && !room) return <DayLine pins={pins} more={more} onWidth={setWidth} now={fraction(now)} nowLabel={`Now ${time(seconds)}`} />;
  return <section aria-label="Your day in mail">
    <TodayPanel compact title="Your day" action={<Text variant="small">Now {time(seconds)}</Text>}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        {(block || room) && <TextButton link label={block ? `${time(block)} · Focus · Remove` : start && start > seconds + 300 ? "Add 15 min focus block · " + time(start) : "Add 15 min focus block"} onClick={() => void save({ block: block ? undefined : start })} />}
        {raw.sort((a,b) => a.at - b.at).map(item => <TextButton key={item.key} label={item.label} truncate onClick={item.onClick} />)}
        {!raw.length && <Text tone="secondary">{t?.unavailable ? "Calendar unavailable" : "No meetings or deadlines on the agenda."}</Text>}
      </div>
    </TodayPanel>
  </section>;
}

function Home({ p }: { p: Planner }) {
  const { s, plan, show, save, now } = p;
  const t = p.t;
  const pending = (title: string, rows = 1) => <PendingPanel title={title} rows={rows} failed={s.todayError} />;
  const recent = t?.meetings.filter(e => e.end <= p.seconds && e.end > p.seconds - 3600 &&
    !plan.packs?.["event-" + e.id + "-" + p.day]?.reviewed).at(-1);
  const draft = p.drafts.find(d => !p.tasks.some(a => a.draft === d.id));
  const current = new Set(p.all);
  const refs = p.library.filter(m => plan.references?.[sourceKey(m)] === p.day ||
    (current.has(m) && !plan.references?.[sourceKey(m)] && p.action(m) === "Reference"));
  const reading = plan.reading && new Date(readingTime(plan.reading, plan.repeat, now)!);
  return <>
    <Toolbar p={p} />
    {!plan.scope && (p.has("calendar") && p.has("moves") && p.has("mail")
      ? <Brief p={p} /> : pending("Since your last review"))}
    <div className="grid gap-4 lg:grid-cols-[minmax(0,1.52fr)_minmax(0,1fr)]">
      <PlanCard p={p} />
      {p.has("calendar") ? <NextUp p={p} /> : pending("Next up", 4)}
    </div>
    {p.has("calendar") && p.has("agenda") ? <Agenda p={p} /> : pending("Your day")}
    {recent && <TextButton link truncate label={"After the meeting · " + recent.title} onClick={() => show("prepare", String(recent.id))} />}
    {t?.meetings.filter(e => e.id !== p.meeting?.id && (plan.notes?.[`event-${e.id}-${p.day}`] || plan.packs?.[`event-${e.id}-${p.day}`])).map(e =>
      <TextButton key={e.id} label={`Meeting notes · ${e.title}`} onClick={() => show("prepare", String(e.id))} />)}
    {p.has("moves") ? <Moves p={p} /> : <div className="grid gap-4 xl:grid-cols-2">
      {pending("Your move", 4)}
      {pending("Their move", 4)}
    </div>}
    {t && p.has("drafts") && (draft || refs.length > 0) && <TodayPanel title="Useful today" compact>
      {draft && <div className="flex flex-wrap items-center gap-2">
        <Text>{draft.subject || "(No subject)"}</Text>
        {!!draft.updatedAt && <Text tone="secondary" variant="small">Saved {new Date(draft.updatedAt * 1000).toLocaleString()}</Text>}
        {t.draftWarnings[draft.id] && <Text tone="warning">{t.draftWarnings[draft.id]}</Text>}
        <Button size={28} onClick={() => p.resume(draft.id)}>Resume draft</Button>
        <TextButton label="Dismiss" onClick={() => void save({ hidden: { ...plan.hidden, [draft.id]: draft.updatedAt } })} />
      </div>}
      {refs.map(m => <TextButton key={m.id} label={m.subject} onClick={() => show("mail", sourceKey(m))} />)}
    </TodayPanel>}
    {!plan.scope && (!t || !p.has("reading") ? pending("The quiet pile") : <QuietPile onOpenOther={() => { s.selectFolder(-1); s.setTab("other"); }}>
      <PileTile icon="news" count={t.pile.newsletters} label="newsletters" onClick={() => s.selectFolder(-14)} />
      <PileTile icon="receipt" count={t.pile.notices} label="notifications" onClick={() => s.selectFolder(-15)} />
      <PileTile icon="box" count={t.pile.aside} label="set aside" onClick={() => s.selectFolder(-3)} />
      <Button size={32} onClick={() => show("reading")}>Review</Button>
      {!!reading && (reading > now || reading.toDateString() === now.toDateString()) &&
        <Text tone="brand">{reading <= now ? "Reading time" : `Reading time: ${reading.toDateString() === now.toDateString() ? "today" : dayKey(reading) === dayKey(now, 1) ? "tomorrow" : dayKey(reading)} at ${time(reading.getTime() / 1000)}`}</Text>}
    </QuietPile>)}
  </>;
}

function Content({ p }: { p: Planner }) {
  switch (p.page) {
    case "check": return p.has("mail") ? <Evidence p={p} /> : <PendingPanel title="Worth checking" rows={4} failed={p.s.todayError} />;
    case "views": return <Views p={p} />;
    case "week": return p.has("agenda") && p.has("moves") ? <Week p={p} /> : <PendingPanel title="Weekly review" rows={4} failed={p.s.todayError} />;
    case "home": return <Home p={p} />;
    case "changes": return <Brief p={p} />;
    case "prepare": return <NextUp p={p} />;
    case "reading": return <Reading p={p} />;
    case "waiting":
    case "mail": return <MailPage key={p.key} p={p} />;
    default: return <TaskPage key={p.key} p={p} />;
  }
}

export function TodayPage() {
  const p = usePlan();
  const { s, t, now, show } = p;
  const weekday = now.toLocaleDateString("en", { weekday: "long" });
  const due = (t?.theirMove.filter(m => m.dueAt <= p.seconds).length ?? 0) +
    p.waiting.filter(m => (p.plan.reminders?.[sourceKey(m)] ?? "9999") <= p.day).length;
  const remaining = t?.meetings.filter(e => e.end > p.seconds).length ?? 0;
  const checking = !p.has("calendar") ? "Checking mail and calendar…"
    : !p.has("moves") || !p.has("mail") ? "Checking mail…" : "Updating Today…";
  return <Surface tone="canvas" scroll>
    <div key={p.page} ref={el => { if (el?.parentElement && el.parentElement.dataset.page !== p.page) {
      el.parentElement.dataset.page = p.page;
      el.parentElement.scrollTop = 0;
    } }} className="flex w-full max-w-[1220px] flex-col gap-4 px-4 py-6 lg:px-9">
      <div className="flex flex-wrap items-center gap-4">
        <PostmarkStamp weekday={weekday.slice(0,3)} day={now.getDate()} month={now.toLocaleDateString("en", { month: "short", year: "numeric" })} />
        <div className="flex flex-1 flex-col gap-2">
          <Text variant="title" as="h1">{weekday}</Text>
          <div className="flex flex-wrap gap-1">
            <CountPill icon="check" label={`${p.open.length} planned`} tone="brand" onClick={() => show("review")} />
            {p.has("moves") && <CountPill icon="clock" label={`${due} follow-up due`} tone={due ? "warning" : "neutral"} onClick={() => {
              show("home");
              requestAnimationFrame(() => document.getElementById("waiting")?.scrollIntoView());
            }} />}
            {t && p.has("calendar") && <CountPill icon="video" label={t.unavailable ? "Calendar unavailable" : `${remaining} meeting${remaining === 1 ? "" : "s"}`} tone="neutral" onClick={() => s.setView("calendar")} />}
            {(s.todayLoading || (!t && !s.todayError)) && <TodayStatus label={checking} />}
          </div>
        </div>
        {p.page === "home" ? <Button variant={time(p.seconds) >= p.hours.end ? "primary" : "subtle"} iconStart="moon" onClick={() => show("review")}>Review day</Button> :
          <Button iconStart="arrow-left" onClick={() => show("home")}>Back to Today</Button>}
      </div>
      {(s.todayError || s.failed) && <div className="flex items-center gap-2">
        <Text tone="warning">Couldn’t refresh all mail. Today may be out of date.</Text>
        {s.todayError && <Button size={28} onClick={() => void s.loadToday()}>Retry</Button>}
      </div>}
      <Content p={p} />
    </div>
  </Surface>;
}
