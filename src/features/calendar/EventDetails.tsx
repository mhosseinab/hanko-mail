import { useState } from "react";
import { addDays, wallClock } from "../../lib/calendar/dates";
import { dayLabel, timeRange } from "../../lib/calendar/format";
import { lookAlike, readableHost } from "../../lib/privacy";
import { calendarLocale, useApp } from "../../state";
import { CalendarLabel, EventPanel, EventTitle, FactRow, MeetingCard, PanelSection, PersonRow } from "../../patterns/EventPanel";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { MailLink } from "../../ui/MailLink";
import { Text } from "../../ui/Text";
import type { Attendee, CalendarEvent } from "../../types";
import { initialsOf } from "../mail-list/rows";
import { MailBody } from "../reading/MailBody";
import { useCleanHtml } from "../reading/warnings";
import { EventQuestion, scopeAsk, type Ask } from "./EventQuestions";
import { RsvpChoice } from "./RsvpChoice";

const providerOf = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");
const ANSWER: Record<Attendee["response"], string> = { accepted: "going", tentative: "maybe", declined: "not going", "needs-action": "no answer" };
const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** "2 going, 1 no answer": how many gave each answer, those with none left out. */
function guestCount(guests: Attendee[], join: string): string {
  const order: Attendee["response"][] = ["accepted", "tentative", "declined", "needs-action"];
  return order.map((r) => [guests.filter((g) => g.response === r).length, ANSWER[r]] as const).filter(([n]) => n > 0).map(([n, word]) => `${n} ${word}`).join(join);
}

/** A colour for someone's initials that stays the same each time they show. */
const hueOf = (address: string) => [...address.toLowerCase()].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 6, 0);

/** What the call is, by where it leads: "Microsoft Teams meeting", "Google Meet", "Zoom meeting". */
function meetingName(host: string): string {
  if (host.endsWith("teams.microsoft.com") || host.endsWith("teams.live.com")) return "Microsoft Teams meeting";
  if (host.endsWith("meet.google.com")) return "Google Meet";
  if (host.endsWith("zoom.us")) return "Zoom meeting";
  return "Video call";
}

/** The description as two lines of plain text: the cleaned HTML read without being drawn. */
function previewText(text: string, html: string | null): string {
  const plain = html === null ? text : (new DOMParser().parseFromString(html, "text/html").body.textContent ?? "");
  return plain.replace(/\s+/g, " ").trim();
}

/** A call link that may be offered: https only, with no name before an @ (which would hide where
 * it leads). Shown by its host alone, as people read it, and flagged when the host uses look-alike letters. */
function callLink(raw: string | null): { url: string; host: string; lookAlike: boolean } | null {
  if (!raw) return null;
  try {
    const url = new URL(raw);
    if (url.protocol !== "https:" || url.username || url.password || !url.hostname) return null;
    return { url: url.href, host: readableHost(url.hostname), lookAlike: lookAlike(url.hostname) };
  } catch {
    return null;
  }
}

/** "10 minutes before", "1 hour before", "2 days before", or "At the start". */
function reminderText(minutes: number): string {
  if (minutes <= 0) return "At the start";
  if (minutes % 1440 === 0) return `${plural(minutes / 1440, "day")} before`;
  if (minutes % 60 === 0) return `${plural(minutes / 60, "hour")} before`;
  return `${plural(minutes, "minute")} before`;
}

/** The time zone's name, "Central European Standard Time", for a timed event. */
function zoneName(e: CalendarEvent, locale: string, zone: string): string {
  if (e.startUtc === null) return "";
  return new Intl.DateTimeFormat(locale, { timeZoneName: "long", timeZone: zone }).formatToParts(e.startUtc * 1000).find((p) => p.type === "timeZoneName")?.value ?? "";
}

/** The date and time line: "Mon, 7 Dec 2026 · 14:00 – 15:00", the days of an all-day event,
 * or both ends of a timed one that runs into another day. */
function whenText(e: CalendarEvent, locale: string, zone: string, hour12: boolean | undefined): string {
  const day = (d: string) => new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short", year: "numeric", timeZone: "UTC" }).format(Date.parse(`${d}T00:00:00Z`));
  if (e.startDate !== null) {
    const last = e.endDate && e.endDate > e.startDate ? addDays(e.endDate, -1) : e.startDate;
    return last === e.startDate ? `${day(e.startDate)} · All day` : `${day(e.startDate)} – ${day(last)}`;
  }
  const start = (e.startUtc as number) * 1000;
  const end = Math.max(start, (e.endUtc ?? (e.startUtc as number)) * 1000);
  const from = wallClock(start, zone).day;
  const to = wallClock(Math.max(start, end - 1), zone).day;
  if (from === to) return `${day(from)} · ${timeRange(start, end, locale, zone, hour12)}`;
  const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", timeZone: zone, hour12 });
  return `${dayLabel(from, locale)}, ${clock.format(start)} – ${dayLabel(to, locale)}, ${clock.format(end)}`;
}

/**
 * The selected event. The summary (frame 36a): its calendar and the tools, the title, the time and
 * whether it repeats, the call on a grey card with Join, the organiser with how the guests answered,
 * two lines of the description, and "Going?". The full details (frame 36b): "Going?" and the tools
 * in a toolbar, label rows, the call, the whole description (sanitised as mail is, in the mail's
 * frame with remote images blocked), and the organiser, each guest and related mail on the right.
 * Delete asks first (for a series: this event or all). A read-only calendar has no Edit, Delete or
 * "Going?". The focus stays on the event when it opens (Tab goes on into it).
 */
export function EventDetails({ onClose, full, onExpand }: { onClose: () => void; full: boolean; onExpand: () => void }) {
  const id = useApp((s) => s.selectedEvent);
  const listed = useApp((s) => s.calendarEvents.find((e) => e.id === s.selectedEvent));
  const details = useApp((s) => s.eventDetails);
  const related = useApp((s) => s.relatedMail);
  const calendars = useApp((s) => s.calendars);
  const accounts = useApp((s) => s.accounts);
  const timeFormat = useApp((s) => s.settings.time_format);
  const { compose, openLink, respondToEvent, setView, selectMessage, showToast, openEditEvent, deleteEvent } = useApp.getState();
  const [ask, setAsk] = useState<Ask | null>(null);
  // The list's copy stands in until the details (with the guests) arrive.
  const loaded = details?.id === id ? details : null;
  const event = loaded ?? listed;
  // The description is drawn only from the details, which the engine sanitised; then cleaned and
  // its links checked as mail's are.
  const description = loaded && loaded.description.trim() !== "" ? loaded : null;
  const { cleaned, linkReasons } = useCleanHtml(description?.descriptionIsHtml ? description.description : null);
  if (!event) return null;

  const calendar = calendars.find((c) => c.id === event.calendarId);
  const account = accounts.find((a) => a.id === calendar?.accountId);
  const own = account ? (account.name === calendar?.name ? providerOf(account.kind) : `${account.name} · ${providerOf(account.kind)}`) : "";
  const where = [calendar?.name, own].filter(Boolean).join(" · ");
  const writable = calendar !== undefined && !calendar.readOnly;
  const me = account?.address.toLowerCase();
  const locale = calendarLocale();
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const hour12 = timeFormat === "12" ? true : timeFormat === "24" ? false : undefined;
  const call = callLink(event.videoUrl);
  const video = call?.url ?? null;
  const guests = details?.id === id ? details.attendees : [];
  const short = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short" });
  const openMail = (messageId: number) => {
    setView("mail");
    void selectMessage(messageId);
  };
  const copyLink = (url: string) => {
    void navigator.clipboard.writeText(url).then(() => showToast("Copied"), () => showToast("Could not copy the link."));
  };
  const remove = () => {
    const ask: Ask = event.seriesId !== null
      ? scopeAsk("Delete", (scope) => void deleteEvent(scope))
      : { title: "Delete event", text: `Delete “${event.title || "(No title)"}”? This cannot be undone.`, choices: [{ label: "Delete", run: () => void deleteEvent("this") }] };
    setAsk(ask);
  };

  const organiser = guests.find((g) => g.organizer);
  const others = guests.filter((g) => !g.organizer);
  const person = (g: Attendee) => g.name || g.address;
  const you = (g: Attendee) => (g.address.toLowerCase() === me ? " (you)" : "");
  const repeats = event.seriesId !== null;
  const when = whenText(event, locale, zone, hour12);
  const zoneText = zoneName(event, locale, zone);
  const preview = description ? previewText(description.description, description.descriptionIsHtml ? (cleaned?.html ?? "") : null) : "";
  const meeting = call && (
    <MeetingCard name={meetingName(call.host)} detail={call.host}
      warning={call.lookAlike ? `The call leads to ${call.host}, a name that uses look-alike letters from another alphabet.` : undefined}
      join={<Button variant="primary" size={32} iconStart="video" label="Join video call" onClick={() => openLink(call.url)}>Join</Button>} />
  );
  const rsvp = writable && event.myResponse !== null && <RsvpChoice response={event.myResponse} onChoose={(r) => void respondToEvent(r)} />;
  const label = <CalendarLabel hue={calendar?.color ?? 0} text={where} />;
  const question = <EventQuestion ask={ask} onCancel={() => setAsk(null)} />;

  if (!full) {
    return (
      <EventPanel label="Event details" start={where && label} footer={rsvp} toolbar={<>
        {writable && <IconButton outlined icon="pencil" label="Edit event" disabled={!loaded} onClick={openEditEvent} />}
        {video && <IconButton outlined icon="link" label="Copy link" onClick={() => copyLink(video)} />}
        {writable && <IconButton outlined icon="trash" label="Delete event" onClick={remove} />}
        <IconButton outlined icon="arrows-maximize" label="Open full details" onClick={onExpand} />
        <IconButton outlined icon="x" label="Close details" onClick={onClose} />
      </>}>
        <div className="flex flex-col gap-1.5">
          <EventTitle>{event.title || "(No title)"}</EventTitle>
          <div className="flex flex-col">
            <Text>{when}</Text>
            {(repeats || zoneText) && <Text variant="small" tone="secondary">{[repeats ? "Repeats" : "", zoneText].filter(Boolean).join(" · ")}</Text>}
          </div>
          {event.location && (
            <span className="flex min-w-0 items-center gap-1.5"><Icon name="map-pin" size={16} /><Text variant="small" tone="secondary" truncate>{event.location}</Text></span>
          )}
        </div>
        {meeting}
        {organiser && (
          <PersonRow initials={initialsOf(person(organiser))} hue={hueOf(organiser.address)} name={`${person(organiser)}${you(organiser)} (organiser)`}
            detail={[others.length > 0 ? plural(others.length, "guest") : "", guestCount(others, ", ")].filter(Boolean).join(" · ") || "No guests"} />
        )}
        {preview && <Text tone="secondary" twoLines>{preview}</Text>}
        {question}
      </EventPanel>
    );
  }

  const aside = <>
    {organiser && (
      <PanelSection label="Organiser" caption="Organiser">
        <PersonRow initials={initialsOf(person(organiser))} hue={hueOf(organiser.address)} name={`${person(organiser)}${you(organiser)}`} detail={organiser.address} />
      </PanelSection>
    )}
    {others.length > 0 && (
      <PanelSection label="Guests" caption={`Guests · ${others.length}`}>
        <Text variant="small" tone="secondary">{guestCount(others, " · ")}</Text>
        {others.map((g) => <PersonRow key={g.address} initials={initialsOf(person(g))} hue={hueOf(g.address)} name={`${person(g)}${you(g)}`} detail={capital(ANSWER[g.response])} />)}
      </PanelSection>
    )}
    {related.length > 0 && (
      <PanelSection label="Related mail" caption="Related mail">
        {related.slice(0, 3).map((m) => <MailLink key={m.id} subject={m.subject} detail={`${m.fromName || m.fromAddress} · ${short.format(m.date * 1000)}`} onClick={() => openMail(m.id)} />)}
      </PanelSection>
    )}
  </>;

  return (
    <EventPanel label="Event details" aside={aside} start={<>
      {rsvp}
      {writable && <Button size={32} label="Edit event" disabled={!loaded} onClick={openEditEvent}>Edit</Button>}
      {video && <Button size={32} onClick={() => copyLink(video)}>Copy link</Button>}
      {writable && <Button size={32} label="Delete event" onClick={remove}>Delete</Button>}
      {organiser && organiser.address.toLowerCase() !== me && <Button size={32} onClick={() => { setView("mail"); compose({ accountId: account?.id, to: organiser.address, subject: `Re: ${event.title}` }); }}>Reply to organiser</Button>}
    </>} toolbar={<>
      {video && <Button variant="primary" size={32} onClick={() => openLink(video)}>Join meeting</Button>}
      <IconButton outlined icon="x" label="Close details" onClick={onClose} />
    </>}>
      {where && label}
      <EventTitle large>{event.title || "(No title)"}</EventTitle>
      <div className="flex flex-col gap-1.5">
        <FactRow label="When">{zoneText ? `${when} (${zoneText})` : when}</FactRow>
        {repeats && <FactRow label="Repeats">Part of a series</FactRow>}
        {event.location && <FactRow label="Where">{event.location}</FactRow>}
        {event.reminderMinutes !== null && <FactRow label="Reminder">{reminderText(event.reminderMinutes)}</FactRow>}
      </div>
      {meeting}
      {description && (
        <PanelSection label="Description" caption="DESCRIPTION" card>
          {linkReasons.length > 0 && <Banner tone="danger" title="Check the links before you open them" text={linkReasons.join(" ")} />}
          <MailBody html={description.descriptionIsHtml ? (cleaned?.html ?? null) : null} plain={description.description} images={false} shortLinks />
        </PanelSection>
      )}
      {question}
    </EventPanel>
  );
}
