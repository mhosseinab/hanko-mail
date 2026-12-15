import { useEffect, useState } from "react";
import { clashes } from "../../lib/calendar/clash";
import { addDays, zonedInstant } from "../../lib/calendar/dates";
import { moveStart, type EventForm } from "../../lib/calendar/draft";
import { daySegments, nowPosition, overlapColumns } from "../../lib/calendar/layout";
import { useApp } from "../../state";
import { DayStrip } from "../../patterns/DayStrip";
import { IconButton } from "../../ui/IconButton";
import type { CalendarEvent } from "../../types";

const SPAN = 9;

/**
 * The dialog's day panel (frame 37): the start day's events on a clock in the form's zone, with
 * the event being written among them, and "Overlaps …" when it overlaps one. Its arrows move the
 * event a day. Shown only on wide windows.
 */
export function DayPanel({ form, eventId, locale, hour12, onChange }: {
  form: EventForm; eventId: number | null; locale: string; hour12?: boolean; onChange: (f: EventForm) => void;
}) {
  const calendars = useApp((s) => s.calendars);
  const listDayEvents = useApp((s) => s.listDayEvents);
  const [events, setEvents] = useState<CalendarEvent[]>([]);
  const { day } = form.start;
  useEffect(() => {
    let live = true;
    void listDayEvents(day, form.zone).then((list) => live && setEvents(list));
    return () => void (live = false);
  }, [day, form.zone, listDayEvents]);

  const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", timeZone: "UTC", hour12 });
  const hm = (min: number) => clock.format(Date.UTC(2000, 0, 1, 0, min)).replace(/[  ]/g, " ");
  const others = events.filter((e) => e.id !== eventId);
  const from = zonedInstant(form.start.day, form.start.minutes, form.zone);
  const to = zonedInstant(form.end.day, form.end.minutes, form.zone);
  const draft = { id: -1, startUtc: from / 1000, endUtc: Math.max(from, to) / 1000, startDate: null, endDate: null };
  const timed = form.allDay ? others : [...others, draft];
  const placed = overlapColumns(daySegments(timed, day, form.zone));
  const hue = (id: number) => calendars.find((c) => c.id === id)?.color ?? 0;
  const blocks = placed.map((s) => {
    const mine = s.event.id === -1;
    const event = s.event as CalendarEvent;
    return { key: String(s.event.id), title: mine ? form.title || "(No title)" : event.title || "(No title)", time: `${hm(s.startMin)} – ${hm(s.endMin)}`,
      startMin: s.startMin, endMin: s.endMin, hue: mine ? 0 : hue(event.calendarId), current: mine, column: s.column, columns: s.columns };
  });
  const first = Math.min(24 - SPAN, Math.max(0, Math.floor(form.allDay ? 8 : form.start.minutes / 60) - 3));
  const now = nowPosition(Date.now(), day, form.zone);
  const hit = form.allDay ? undefined : clashes(others, from, to, null)[0];
  const clash = placed.find((s) => s.event === hit);
  const title = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long", timeZone: "UTC" }).format(Date.parse(`${day}T00:00:00Z`));
  const move = (by: number) => onChange(moveStart(form, { ...form.start, day: addDays(day, by) }));

  return (
    <div className="hidden lg:flex">
      <DayStrip title={title} blocks={blocks} nowMin={now === null ? null : now * 24 * 60}
        hours={{ from: first, to: first + SPAN, label: (h) => hm(h * 60) }}
        onMove={form.allDay ? undefined : (by) => onChange(moveStart(form, { ...form.start, minutes: Math.min(1425, Math.max(0, form.start.minutes + by)) }))}
        note={clash ? `Overlaps ${(clash.event as CalendarEvent).title} (${hm(clash.startMin)} – ${hm(clash.endMin)})` : undefined}
        nav={<>
          <IconButton outlined icon="chevron-left" label="Day before" onClick={() => move(-1)} />
          <IconButton outlined icon="chevron-right" label="Day after" onClick={() => move(1)} />
        </>} />
    </div>
  );
}
