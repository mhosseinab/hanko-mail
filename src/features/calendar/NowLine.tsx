import { useEffect, useState } from "react";
import type { Day } from "../../lib/calendar/dates";
import { nowPosition } from "../../lib/calendar/layout";
import { NowMarker } from "../../patterns/TimeFrame";

/** The current time, again at the start of every minute (fixed in screen mode, where Date is frozen). */
export function useMinute(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      setNow(Date.now());
      timer = setTimeout(tick, 60_000 - (Date.now() % 60_000));
    };
    timer = setTimeout(tick, 60_000 - (Date.now() % 60_000));
    return () => clearTimeout(timer);
  }, []);
  return now;
}

/** The red "now" line at `now` (from useMinute) over the column of today, when one of `days` is today; nothing otherwise. */
export function NowLine({ now, days, zone, clock }: { now: number; days: Day[]; zone: string; clock: Intl.DateTimeFormat }) {
  const at = days.findIndex((day) => nowPosition(now, day, zone) !== null);
  if (at < 0) return null;
  return <NowMarker time={clock.format(now)} top={nowPosition(now, days[at], zone) as number} left={at / days.length} width={1 / days.length} />;
}
