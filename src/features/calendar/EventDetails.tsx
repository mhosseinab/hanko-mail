import { useEffect, useRef, useState } from "react";
import { addDays, wallClock } from "../../lib/calendar/dates";
import { dayLabel, timeRange } from "../../lib/calendar/format";
import { lookAlike, readableHost } from "../../lib/privacy";
import { calendarLocale, useApp } from "../../state";
import { EventPanel, GuestChip, GuestList, PanelSection } from "../../patterns/EventPanel";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { MailLink } from "../../ui/MailLink";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";
import type { Attendee, CalendarEvent } from "../../types";
import { initialsOf } from "../mail-list/rows";
import { MailBody } from "../reading/MailBody";
import { useCleanHtml } from "../reading/warnings";
import { EventQuestion, scopeAsk, type Ask } from "./EventQuestions";
import { RsvpChoice } from "./RsvpChoice";

const providerOf = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");
const NOTE: Record<Attendee["response"], string> = { accepted: "", tentative: " · maybe", declined: " · not going", "needs-action": " · awaiting" };
const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** "3 yes, 1 awaiting": how many gave each answer, those with none left out. */
function guestCount(guests: Attendee[]): string {
  const count = (r: Attendee["response"]) => guests.filter((g) => g.response === r).length;
  const parts: [number, string][] = [[count("accepted"), "yes"], [count("tentative"), "maybe"], [count("declined"), "no"], [count("needs-action"), "awaiting"]];
  return parts.filter(([n]) => n > 0).map(([n, word]) => `${n} ${word}`).join(", ");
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

/** The date and time line: "Monday, 7 December · 14:00 – 15:00", the days of an all-day event,
 * or both ends of a timed one that runs into another day. */
function whenText(e: CalendarEvent, locale: string, zone: string, hour12: boolean | undefined): string {
  const day = (d: string) => new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long", timeZone: "UTC" }).format(Date.parse(`${d}T00:00:00Z`));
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
 * The selected event (frame 35): its calendar and account with Edit, More and Close; the title,
 * the time and whether it repeats; the video call; the guests and "Going?"; the description,
 * sanitised as mail is and shown in the mail's frame with remote images blocked; related mail;
 * the reminder. Edit (once the details have arrived) opens the event dialog; More holds Copy link
 * (with a call link) and Delete, which asks first (for a series: this event or all). A read-only
 * calendar has no Edit, Delete or "Going?", and no More without a call link. The focus stays on the event when
 * it opens (Tab goes on into it); `bare` draws it inside a popover, which handles Escape itself.
 */
export function EventDetails({ bare, onClose }: { bare?: boolean; onClose: () => void }) {
  const id = useApp((s) => s.selectedEvent);
  const listed = useApp((s) => s.calendarEvents.find((e) => e.id === s.selectedEvent));
  const details = useApp((s) => s.eventDetails);
  const related = useApp((s) => s.relatedMail);
  const calendars = useApp((s) => s.calendars);
  const accounts = useApp((s) => s.accounts);
  const timeFormat = useApp((s) => s.settings.time_format);
  const { openLink, respondToEvent, setView, selectMessage, showToast, openEditEvent, deleteEvent } = useApp.getState();
  const more = useRef<HTMLDivElement>(null);
  const [menu, setMenu] = useState(false);
  const [ask, setAsk] = useState<Ask | null>(null);
  // Beside the day, Escape closes the panel wherever the focus is, unless a window is open over it.
  useEffect(() => {
    if (bare) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && !e.defaultPrevented && !document.querySelector("dialog[open]") && (e.preventDefault(), onClose());
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [bare, onClose]);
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
    setMenu(false);
    void navigator.clipboard.writeText(url).then(() => showToast("Copied"), () => showToast("Could not copy the link."));
  };
  // The question opens once the menu has gone and the focus is back on More, where it returns.
  const remove = () => {
    setMenu(false);
    const ask: Ask = event.seriesId !== null
      ? scopeAsk("Delete", (scope) => void deleteEvent(scope))
      : { title: "Delete event", text: `Delete “${event.title || "(No title)"}”? This cannot be undone.`, choices: [{ label: "Delete", run: () => void deleteEvent("this") }] };
    requestAnimationFrame(() => setAsk(ask));
  };

  return (
    <EventPanel label="Event details" bare={bare}>
      <div className="flex items-center gap-1">
        <span className="min-w-0 flex-1"><Text variant="small" tone="secondary" truncate>{where}</Text></span>
        {writable && <IconButton icon="pencil" label="Edit event" disabled={!loaded} onClick={openEditEvent} />}
        {(video || writable) && (
          <div ref={more}>
            <IconButton icon="dots" label="More" open={menu} onClick={() => setMenu((m) => !m)} />
            <Menu anchor={more} open={menu} onClose={() => setMenu(false)} label="More" width={220} placement="bottom-end">
              {video && <MenuItem icon="link" label="Copy link" onSelect={() => copyLink(video)} />}
              {writable && <MenuItem icon="trash" label="Delete event" onSelect={remove} />}
            </Menu>
          </div>
        )}
        <IconButton icon="x" label="Close details" onClick={onClose} />
      </div>
      <div className="flex flex-col gap-1.5">
        <Text variant="subject" as="h2">{event.title || "(No title)"}</Text>
        <Text tone="secondary">{whenText(event, locale, zone, hour12)}</Text>
        {event.seriesId !== null && <Text variant="small" tone="secondary">Repeats</Text>}
        {event.location && (
          <span className="flex min-w-0 items-center gap-1.5"><Icon name="map-pin" size={16} /><Text variant="small" tone="secondary" truncate>{event.location}</Text></span>
        )}
      </div>
      {video && (
        <div className="flex flex-col gap-2">
          <Button wide onClick={() => openLink(video)}>Join video call</Button>
          <Text variant="small" tone="secondary" truncate>{call?.host}</Text>
          {call?.lookAlike && <Text variant="small" tone="danger">{`The call leads to ${call.host}, a name that uses look-alike letters from another alphabet.`}</Text>}
        </div>
      )}
      {guests.length > 0 && (
        <PanelSection label="Guests" caption={`GUESTS · ${guestCount(guests)}`}>
          <GuestList>
            {guests.map((g) => {
              const name = g.name || g.address;
              const text = `${name}${g.organizer ? ", organiser" : ""}${g.address.toLowerCase() === me ? " (you)" : ""}${g.organizer ? "" : NOTE[g.response]}`;
              return <GuestChip key={g.address} initials={initialsOf(name)} text={text} />;
            })}
          </GuestList>
        </PanelSection>
      )}
      {writable && event.myResponse !== null && <RsvpChoice response={event.myResponse} onChoose={(r) => void respondToEvent(r)} />}
      {description && (
        <PanelSection label="Description" caption="DESCRIPTION">
          {linkReasons.length > 0 && <Banner tone="danger" title="Check the links before you open them" text={linkReasons.join(" ")} />}
          <MailBody html={description.descriptionIsHtml ? (cleaned?.html ?? null) : null} plain={description.description} images={false} />
        </PanelSection>
      )}
      {related.length > 0 && (
        <PanelSection label="Related mail" caption="RELATED MAIL">
          {related.slice(0, 3).map((m) => <MailLink key={m.id} subject={m.subject} detail={`${m.fromName || m.fromAddress} · ${short.format(m.date * 1000)}`} onClick={() => openMail(m.id)} />)}
        </PanelSection>
      )}
      {event.reminderMinutes !== null && (
        <span className="flex items-center gap-2"><Icon name="bell" size={20} tone="secondary" /><Text tone="secondary">{reminderText(event.reminderMinutes)}</Text></span>
      )}
      <EventQuestion ask={ask} onCancel={() => setAsk(null)} />
    </EventPanel>
  );
}
