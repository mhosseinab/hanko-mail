import { useEffect, useState } from "react";
import { useApp } from "../../state";
import { DayLine, type DayPin } from "../../patterns/DayLine";
import { MoveCard } from "../../patterns/MoveCard";
import { QuietPile } from "../../patterns/QuietPile";
import { Surface } from "../../ui/Surface";
import { Button } from "../../ui/Button";
import { CountPill } from "../../ui/CountPill";
import { MoveRow, WaitDots } from "../../ui/MoveRow";
import { PileTile } from "../../ui/PileTile";
import { PostmarkStamp } from "../../ui/PostmarkStamp";
import { Text } from "../../ui/Text";
import { fraction, pinTime, placePins } from "../../lib/dayLine";
import { listTime } from "../../lib/dates";
import { matchesSender, senderList } from "../../lib/senders";
import { initialsOf } from "../mail-list/rows";

// Today (G then T): what needs you today, on one page. A postmark date stamp, the day on a line
// (follow-ups, deadlines, meetings, mail coming back), whose move it is, and the quiet pile.

const WEEKDAY = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTH = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** "Lena Meyer" from "Lena Meyer <lena@…>, Theo Grant <…>". */
const firstName = (to: string) => (to.split(",")[0] ?? "").replace(/<[^>]*>/, "").trim() || "…";
const hhmm = (at: number) => new Date(at * 1000).toTimeString().slice(0, 5);

export function TodayPage() {
  const s = useApp();
  useEffect(() => void useApp.getState().loadToday(), [s.deadlines]);
  const [width, setWidth] = useState(980);
  const now = new Date();
  const t = s.today;
  const priority = senderList(s.settings.priority_senders);
  const startOfDay = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000;
  const raw = [
    ...(t?.due ?? []).map((d) => ({ key: `d${d.id}`, at: Math.max(d.at, startOfDay), label: `${pinTime(d.at, startOfDay)} · ${d.subject}`, icon: "hourglass" as const, tone: "warning" as const, onClick: () => void s.openFromToday(d.id) })),
    ...(t?.returning ?? []).map((m) => ({ key: `r${m.id}`, at: m.snoozedUntil!, label: `${hhmm(m.snoozedUntil!)} · ${m.subject} comes back`, icon: "clock" as const, tone: "neutral" as const, onClick: () => void s.openFromToday(m.id) })),
    ...(t?.meetings ?? []).map((e) => ({ key: `e${e.id}`, at: e.at, label: `${hhmm(e.at)} · ${e.title}`, icon: "video" as const, tone: "brand" as const, onClick: () => s.openEventFromToday(e.id) })),
  ];
  const placed = placePins(raw, width);
  const pin = (p: (typeof raw)[number], x = 0, lane: 0 | 1 = 0, flip = false): DayPin => ({ key: p.key, x, lane, flip, label: p.label, icon: p.icon, tone: p.tone, past: p.at * 1000 < now.getTime(), onClick: p.onClick });
  const pins = placed.map((p) => pin(p.pin, p.x, p.lane, p.flip));
  const more = raw.filter((r) => !placed.some((p) => p.pin === r)).sort((a, b) => a.at - b.at).map((r) => pin(r));
  const your = t?.yourMove ?? [], their = t?.theirMove ?? [];
  return (
    <Surface tone="canvas" scroll>
      <div className="flex max-w-[1220px] flex-col gap-6 px-12 pb-12 pt-8">
        <div className="flex items-center gap-5">
          <PostmarkStamp weekday={WEEKDAY[now.getDay()].slice(0, 3)} day={now.getDate()} month={`${MONTH[now.getMonth()]} ${now.getFullYear()}`} />
          <div className="flex flex-col gap-2">
            <Text variant="title" as="h1">{WEEKDAY[now.getDay()]}</Text>
            <div className="flex flex-wrap gap-2">
              <CountPill icon="hourglass" label={`${t?.due.length ?? 0} due`} tone="warning" />
              <CountPill icon="chess-knight" label={`${t?.counts.yourMove ?? 0} your move`} tone="brand" />
              <CountPill icon="mail-question" label={`${t?.counts.theirMove ?? 0} their move`} tone="neutral" />
              <CountPill icon="box" label={`${t?.pile.aside ?? 0} set aside`} tone="neutral" />
            </div>
          </div>
        </div>
        <DayLine pins={pins} more={more} onWidth={setWidth} now={fraction(now)} nowLabel={`Now ${now.toTimeString().slice(0, 5)}`} />
        <div className="flex gap-6">
          <MoveCard title="Your move" subtitle="People waiting on you">
            {your.length ? your.map((m) => (
              <MoveRow key={m.id} initials={initialsOf(m.fromName || m.fromAddress)} name={m.fromName || m.fromAddress} subject={m.subject} priority={matchesSender(priority, m.fromAddress)} meta={listTime(new Date(m.date * 1000), now)} onOpen={() => void s.openFromToday(m.id)}
                end={<Button iconStart="message-reply" onClick={() => void s.openFromToday(m.id, true)}>Reply</Button>} />
            )) : <div className="py-5"><Text tone="muted">Nobody is waiting on you.</Text></div>}
          </MoveCard>
          <MoveCard title="Their move" subtitle="Waiting on others" mirrored>
            {their.length ? their.map((m) => {
              const of = m.waitDays, days = Math.min(of, Math.max(1, Math.round((now.getTime() / 1000 - m.date) / 86_400)));
              return <MoveRow key={m.id} initials={initialsOf(firstName(m.to))} name={`To ${firstName(m.to)}`} subject={m.subject} before={<WaitDots days={days} of={of} fired={days >= of} />} meta={`${days}/${of} d`} metaTone={days >= of ? "warning" : "muted"} onOpen={() => void s.openFromToday(m.id)} />;
            }) : <div className="py-5"><Text tone="muted">No follow-up is overdue.</Text></div>}
          </MoveCard>
        </div>
        <QuietPile onOpenOther={() => (s.selectFolder(-1), s.setTab("other"))}>
          <PileTile icon="news" count={t?.pile.newsletters ?? 0} label="newsletters" onClick={() => (s.selectFolder(-1), s.setTab("other"))} />
          <PileTile icon="receipt" count={t?.pile.notices ?? 0} label="notifications" onClick={() => (s.selectFolder(-1), s.setTab("other"))} />
          <PileTile icon="box" count={t?.pile.aside ?? 0} label="set aside" onClick={() => s.selectFolder(-3)} />
        </QuietPile>
      </div>
    </Surface>
  );
}
