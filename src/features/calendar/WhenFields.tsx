import { useState } from "react";
import { durationText, endProblem, moveStart, parseTime, type EventForm, type Slot } from "../../lib/calendar/draft";
import { Icon } from "../../ui/Icon";
import { Select } from "../../ui/Select";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { TimeField } from "../../ui/TimeField";
import { RepeatField } from "./RepeatField";

/** Zone names as people read them: "Central European Standard Time". */
function zoneName(zone: string, locale: string): string {
  const part = new Intl.DateTimeFormat(locale, { timeZone: zone, timeZoneName: "long" }).formatToParts(Date.now()).find((p) => p.type === "timeZoneName");
  return part?.value ?? zone;
}

/** Every zone the runtime knows, with the form's own and the computer's. */
function zones(own: string, system: string): string[] {
  const known = (Intl as { supportedValuesOf?: (key: string) => string[] }).supportedValuesOf?.("timeZone") ?? [];
  return [...new Set([system, own, ...known])];
}

/**
 * When (frame 37): Starts → Ends with the length in the end's caption; an end before the start shows
 * "Ends at <start + 1 hour>?", which fixes it; All day; the time zone, only when it differs from the
 * computer's or after "Time zone" (Change time zone); and how it repeats.
 */
export function WhenFields({ form, onChange, locale, hour12 }: { form: EventForm; onChange: (f: EventForm) => void; locale: string; hour12?: boolean }) {
  const system = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const [zoneShown, setZoneShown] = useState(form.zone !== system);
  const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", timeZone: "UTC", hour12 });
  const timeText = (s: Slot) => clock.format(Date.UTC(2000, 0, 1, 0, s.minutes)).replace(/[\u00a0\u202f]/g, " ");
  const dayText = (s: Slot) => new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short", timeZone: "UTC" }).format(Date.parse(`${s.day}T00:00:00Z`));
  const written = (day: string) => new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short", year: "numeric", timeZone: "UTC" }).format(Date.parse(`${day}T00:00:00Z`));
  const suggestion = endProblem(form);
  const typed = (which: "start" | "end") => (text: string) => {
    const minutes = parseTime(text);
    if (minutes === null) return false;
    onChange(which === "start" ? moveStart(form, { ...form.start, minutes }) : { ...form, end: { ...form.end, minutes } });
    return true;
  };
  const caption = suggestion ? "Ends" : `Ends · ${durationText(form)}`;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-3">
        <TimeField label="Starts" caption="Starts" time={form.allDay ? undefined : timeText(form.start)} onTime={form.allDay ? undefined : typed("start")}
          date={form.start.day} dateText={written(form.start.day)} onDate={(day) => onChange(moveStart(form, { ...form.start, day }))} />
        <Icon name="arrow-right" size={20} tone="secondary" />
        <TimeField label="Ends" caption={caption} time={form.allDay ? undefined : timeText(form.end)} onTime={form.allDay ? undefined : typed("end")}
          date={form.end.day} dateText={written(form.end.day)} onDate={(day) => onChange({ ...form, end: { ...form.end, day } })} invalid={!!suggestion} />
      </div>
      {suggestion && (
        <div role="alert" className="flex flex-wrap items-center gap-2">
          <Text variant="small" tone="danger">The end is before the start.</Text>
          <TextButton link label={form.allDay ? `Ends on ${dayText(suggestion)}?` : `Ends at ${timeText(suggestion)}?`} onClick={() => onChange({ ...form, end: suggestion })} />
        </div>
      )}
      <div className="flex min-h-8 items-center gap-2">
        <Icon name="world" size={16} tone="secondary" />
        <span className="min-w-0 flex-1">
          {zoneShown
            ? <Text variant="small" tone="secondary">{form.zone === system ? "Same as this computer · change only for events elsewhere" : `This computer: ${zoneName(system, locale)}`}</Text>
            : <TextButton link label={zoneName(form.zone, locale)} title="Change time zone" onClick={() => setZoneShown(true)} />}
        </span>
        <Switch label="All day" checked={form.allDay} onChange={(allDay) => onChange({ ...form, allDay })} />
        <Text variant="small">All day</Text>
      </div>
      {zoneShown && <Select label="Time zone" hideLabel value={form.zone} options={zones(form.zone, system).map((z) => ({ value: z, label: `${zoneName(z, locale)} (${z.replace(/_/g, " ")})` }))} onChange={(zone) => onChange({ ...form, zone })} />}
      <RepeatField form={form} locale={locale} onChange={(repeat) => onChange({ ...form, repeat })} />
    </div>
  );
}
