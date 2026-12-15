import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { EventForm } from "../../lib/calendar/draft";
import { calendarLocale, useApp } from "../../state";
import { ChoiceChips } from "../../patterns/ChoiceChips";
import { Banner } from "../../ui/Banner";
import { Dialog } from "../../ui/Dialog";
import { Divider } from "../../ui/Divider";
import { Field, TitleField } from "../../ui/Field";
import { Text } from "../../ui/Text";
import { TextArea } from "../../ui/TextArea";
import { EventQuestion, scopeAsk, type Ask } from "./EventQuestions";
import { DayPanel } from "./DayPanel";
import { EventRow } from "./EventRow";
import { EventToolbar } from "./EventToolbar";
import { GuestsField } from "./GuestsField";
import { WhenFields } from "./WhenFields";

const providerOf = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");

/** The dialog for a new event or a change to one (frame 37), while one is open. */
export function EventDialog() {
  const open = useApp((s) => s.eventDialog);
  if (!open) return null;
  return <EventEditor key={open.eventId ?? "new"} eventId={open.eventId} repeating={open.repeating} initial={open.form} />;
}

/**
 * The toolbar (Save, Busy or Free, reminder, Private), the title (focused), when, the calendar (writable ones; an
 * event being changed stays in its own calendar, R-40), guests, the video link, place and description, with the day beside them. Save or Ctrl+Enter writes it; a change to a repeating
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
  useEffect(() => top.current?.querySelector<HTMLElement>("input, textarea")?.focus(), []);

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
  return (
    <>
      <Dialog open onClose={close} label={eventId === null ? "New event" : "Edit event"} width={1080}>
        <div onKeyDown={onKey} className="flex max-h-[calc(100vh-48px)] flex-col">
          <EventToolbar form={form} onChange={setForm} onSave={() => save()} onClose={close} />
          <Divider />
          <div className="flex min-h-0 flex-1">
            <div className="flex min-w-0 flex-1 flex-col gap-5 overflow-y-auto px-6 py-5">
              {error && <Banner tone="danger" title="The event was not saved" text={error} />}
              <ChoiceChips label="Calendar" value={form.calendarId} onChange={(calendarId) => setForm({ ...form, calendarId })}
                options={choices.map((c) => ({ value: c.id, hue: c.color, label: `${c.name} · ${providerOf(accountOf(c.accountId)?.kind ?? "")}`,
                  note: eventId === null ? undefined : "Events cannot move to another calendar." }))} />
              <div ref={top}><TitleField label="Title" placeholder="Add title" value={form.title} onChange={(title) => setForm({ ...form, title })} /></div>
              <EventRow icon="users">
                <GuestsField calendar={calendar} guests={form.guests} canInvite={form.guestsCanInvite} onGuests={(guests) => setForm({ ...form, guests })} onCanInvite={(guestsCanInvite) => setForm({ ...form, guestsCanInvite })} />
              </EventRow>
              <EventRow icon="clock"><WhenFields form={form} onChange={setForm} locale={locale} hour12={hour12} /></EventRow>
              <EventRow icon="map-pin"><Field label="Location" hideLabel placeholder="Add location" value={form.location} onChange={(location) => setForm({ ...form, location })} /></EventRow>
              <EventRow icon="video">
                <Field label="Video call link" hideLabel type="url" placeholder="Add a video call link" value={form.videoUrl} onChange={(videoUrl) => setForm({ ...form, videoUrl })} />
                <Text variant="small" tone="secondary">Paste a link from any service; guests get it in the invitation</Text>
              </EventRow>
              <EventRow icon="align-left">
                <TextArea label="Description" hideLabel placeholder="Add description" rows={6} value={form.description ?? ""} onChange={(description) => setForm({ ...form, description })} />
                {form.description === null && <Text variant="small" tone="secondary">Its formatted description is kept; typing here replaces it.</Text>}
              </EventRow>
            </div>
            <DayPanel form={form} eventId={eventId} locale={locale} hour12={hour12} onChange={setForm} />
          </div>
        </div>
      </Dialog>
      <EventQuestion ask={ask} onCancel={() => setAsk(null)} />
    </>
  );
}
