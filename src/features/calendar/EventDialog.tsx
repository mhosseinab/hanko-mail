import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { EventForm } from "../../lib/calendar/draft";
import { calendarLocale, useApp } from "../../state";
import { ChoiceChips } from "../../patterns/ChoiceChips";
import { DetailCard, DetailPage, DetailRow } from "../../patterns/DetailRow";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Divider } from "../../ui/Divider";
import { Field, TitleField } from "../../ui/Field";
import { IconButton } from "../../ui/IconButton";
import { Select } from "../../ui/Select";
import { Text } from "../../ui/Text";
import { TextArea } from "../../ui/TextArea";
import { Tooltip } from "../../ui/Tooltip";
import { EventQuestion, scopeAsk, type Ask } from "./EventQuestions";
import { GuestsField } from "./GuestsField";
import { WhenFields } from "./WhenFields";

const providerOf = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");
const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** "No reminder", "At the start", "10 minutes before", "1 hour before", "1 day before". */
function reminderLabel(minutes: number | null): string {
  if (minutes === null) return "No reminder";
  if (minutes <= 0) return "At the start";
  if (minutes % 1440 === 0) return `${plural(minutes / 1440, "day")} before`;
  if (minutes % 60 === 0) return `${plural(minutes / 60, "hour")} before`;
  return `${plural(minutes, "minute")} before`;
}
const REMINDERS = [null, 0, 5, 10, 15, 30, 60, 1440];
const SHOWN = [
  { value: "busy", label: "Busy", busy: true, visibility: "default" },
  { value: "busy-private", label: "Busy, details private", busy: true, visibility: "private" },
  { value: "free", label: "Free", busy: false, visibility: "default" },
  { value: "free-private", label: "Free, details private", busy: false, visibility: "private" },
] as const;

/** The dialog for a new event or a change to one (frames 33 and 33b), while one is open. */
export function EventDialog() {
  const open = useApp((s) => s.eventDialog);
  if (!open) return null;
  return <EventEditor key={open.eventId ?? "new"} eventId={open.eventId} repeating={open.repeating} initial={open.form} />;
}

/**
 * The title (focused), Event or Task (Task comes later), when, the calendar (writable ones; an
 * event being changed stays in its own calendar, R-40), guests, the video link, place, reminder, description,
 * attachment (comes later) and who sees it. Save or Ctrl+Enter writes it; a change to a repeating
 * event asks "This event" or "All events". Close or Escape with changes asks before they are lost.
 */
function EventEditor({ eventId, repeating, initial }: { eventId: number | null; repeating: boolean; initial: EventForm }) {
  const calendars = useApp((s) => s.calendars);
  const accounts = useApp((s) => s.accounts);
  const timeFormat = useApp((s) => s.settings.time_format);
  const [form, setShown] = useState(initial);
  // The latest form, also when a typed time is taken in the same moment as Ctrl+Enter.
  const latest = useRef(initial);
  const setForm = (f: EventForm) => ((latest.current = f), setShown(f));
  const [error, setError] = useState<string | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  const top = useRef<HTMLDivElement>(null);
  // After the window has opened (which focuses its first control), the focus goes to the title.
  useEffect(() => top.current?.querySelector("input")?.focus(), []);

  const locale = calendarLocale();
  const hour12 = timeFormat === "12" ? true : timeFormat === "24" ? false : undefined;
  const calendar = calendars.find((c) => c.id === form.calendarId);
  // A change stays in the event's calendar: the providers cannot move it (R-40).
  const choices = calendars.filter((c) => (eventId === null ? !c.readOnly : c.id === initial.calendarId));
  const accountOf = (accountId: number) => accounts.find((a) => a.id === accountId);
  const { closeEventDialog, saveEvent } = useApp.getState();

  const close = () => {
    if (JSON.stringify(latest.current) === JSON.stringify(initial)) return closeEventDialog();
    setAsk({ title: "Discard changes?", text: eventId === null ? "This event is not saved yet." : "Your changes to this event are not saved.", cancel: "Keep editing", choices: [{ label: "Discard", run: closeEventDialog }] });
  };
  const save = (scope?: "this" | "series") => {
    // A time still being typed is taken first.
    if (document.activeElement instanceof HTMLInputElement) document.activeElement.blur();
    if (repeating && !scope) return setAsk(scopeAsk("Change", save));
    setError(null);
    void saveEvent(latest.current, scope ?? "this").then((problem) => problem && setError(problem));
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    save();
  };
  const shown = SHOWN.find((s) => s.busy === form.busy && s.visibility === (form.visibility === "private" ? "private" : "default")) ?? SHOWN[0];
  const others = calendar ? `Others in ${calendar.name}` : "Others";

  return (
    <>
      <Dialog open onClose={close} label={eventId === null ? "New event" : "Edit event"} width={560}>
        <div onKeyDown={onKey} className="flex max-h-[calc(100vh-48px)] flex-col">
          <div className="flex h-16 shrink-0 items-center gap-3 px-4">
            <IconButton icon="x" label="Close" onClick={close} />
            <span className="min-w-0 flex-1"><Text variant="heading" as="h2" truncate>{eventId === null ? "New event" : "Edit event"}</Text></span>
            <Text variant="small" tone="secondary">Ctrl+Enter</Text>
            <Button variant="primary" onClick={() => save()}>Save</Button>
          </div>
          <Divider />
          <DetailPage>
            {error && <Banner tone="danger" title="The event was not saved" text={error} />}
            <div ref={top} className="flex flex-col gap-4">
              <TitleField label="Title" placeholder="Add title" value={form.title} onChange={(title) => setForm({ ...form, title })} />
              <ChoiceChips label="Kind" value="event" onChange={() => {}} options={[{ value: "event", label: "Event" }, { value: "task", label: "Task", off: "Tasks are coming later" }]} />
            </div>
            <WhenFields form={form} onChange={setForm} locale={locale} hour12={hour12} />
            <div className="flex flex-col gap-2">
              <Text variant="caption" tone="muted" as="h3">CALENDAR</Text>
              <ChoiceChips label="Calendar" value={form.calendarId} onChange={(calendarId) => setForm({ ...form, calendarId })}
                options={choices.map((c) => ({ value: c.id, hue: c.color, label: `${c.name} · ${providerOf(accountOf(c.accountId)?.kind ?? "")}`,
                  note: eventId === null ? undefined : "Events cannot move to another calendar." }))} />
            </div>
            <GuestsField calendar={calendar} guests={form.guests} canInvite={form.guestsCanInvite} onGuests={(guests) => setForm({ ...form, guests })} onCanInvite={(guestsCanInvite) => setForm({ ...form, guestsCanInvite })} />
            <DetailCard label="Video call">
              <DetailRow icon="video" detail="Paste a link from any service; guests get it in the invitation">
                <Field label="Video call link" hideLabel type="url" placeholder="Add a video call link" value={form.videoUrl} onChange={(videoUrl) => setForm({ ...form, videoUrl })} />
              </DetailRow>
            </DetailCard>
            <DetailCard label="Details">
              <DetailRow icon="map-pin"><Field label="Location" hideLabel placeholder="Add location" value={form.location} onChange={(location) => setForm({ ...form, location })} /></DetailRow>
              <DetailRow icon="bell" detail="Notification on this computer">
                <Select label="Reminder" hideLabel value={String(form.reminderMinutes)} onChange={(v) => setForm({ ...form, reminderMinutes: v === "null" ? null : Number(v) })}
                  options={[...new Set([...REMINDERS, form.reminderMinutes])].map((m) => ({ value: String(m), label: reminderLabel(m) }))} />
              </DetailRow>
              <DetailRow icon="align-left" detail={form.description === null ? "Its formatted description is kept; typing here replaces it." : undefined}>
                <TextArea label="Description" hideLabel placeholder="Add description" rows={2} value={form.description ?? ""} onChange={(description) => setForm({ ...form, description })} />
              </DetailRow>
              <DetailRow icon="paperclip" title="Add attachment" detail="Attachments are coming later" muted
                end={<Tooltip text="Attachments are coming later"><IconButton icon="plus" label="Add attachment" disabled /></Tooltip>} />
            </DetailCard>
            <DetailCard label="Visibility">
              <DetailRow icon="lock" detail={shown.visibility === "private" ? `${others} see only that you are ${form.busy ? "busy" : "free"}` : `${others} see the details`}>
                <Select label="Visibility" hideLabel value={shown.value} options={SHOWN.map((s) => ({ value: s.value, label: s.label }))}
                  onChange={(v) => { const s = SHOWN.find((x) => x.value === v) ?? SHOWN[0]; setForm({ ...form, busy: s.busy, visibility: s.visibility }); }} />
              </DetailRow>
            </DetailCard>
          </DetailPage>
        </div>
      </Dialog>
      <EventQuestion ask={ask} onCancel={() => setAsk(null)} />
    </>
  );
}
