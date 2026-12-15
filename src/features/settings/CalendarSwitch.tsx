import { useRef, useState } from "react";
import { syncedAt, useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Field } from "../../ui/Field";
import { SettingRow } from "../../ui/SettingRow";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import type { Account } from "../../types";

// An account's "Calendar" switch in Settings · Accounts. Google and Microsoft ask for the calendar
// in the browser; IMAP and POP3 find their CalDAV server, or use the one typed. Switching it off
// asks first; a lost grant offers Reconnect calendar. A sync error in the row is announced.

const APP_PASSWORD = "iCloud, Fastmail and others need an app password: use it as this account's password.";

export function CalendarSwitch({ account }: { account: Account }) {
  const entry = useApp((s) => s.calendarAccounts?.find((a) => a.accountId === account.id) ?? null);
  const connecting = useApp((s) => (s.calendarConnecting?.accountId === account.id ? s.calendarConnecting : null));
  const busy = useApp((s) => s.calendarConnecting !== null);
  const error = useApp((s) => (s.calendarConnectError?.accountId === account.id ? s.calendarConnectError.text : null));
  const { connectCalendar, cancelCalendarConnect, disconnectCalendar } = useApp.getState();
  const [asking, setAsking] = useState(false);
  const [form, setForm] = useState(false);
  const [server, setServer] = useState("");
  const name = `Calendar for ${account.name}`;
  const group = useRef<HTMLDivElement>(null);
  // Once the wait is cancelled, focus goes back to the switch that started it.
  const cancel = () => void cancelCalendarConnect().then(() => requestAnimationFrame(() => group.current?.querySelector<HTMLElement>('[role="switch"]')?.focus()));
  const toggle = (on: boolean) => {
    if (!on) return connecting ? cancel() : setAsking(true);
    if (account.oauth) void connectCalendar(account.id, null);
    else setForm(true);
  };
  // Only what the user typed goes to the engine, which checks it; nothing typed finds the server.
  const connect = () => void connectCalendar(account.id, server.trim() || null).then((on) => on && setForm(false));
  const description = !entry
    ? "Show this account's calendars beside its mail."
    : entry.error ? <span role="alert">{entry.error}</span> : (entry.lastSynced === null ? "On · not synced yet" : `On · synced ${syncedAt(entry.lastSynced)}`);
  return (
    <div ref={group} role="group" aria-label={name} className="flex flex-col gap-3 pb-4">
      <SettingRow title="Calendar" description={description} dense>
        {entry?.reconnect && <Button disabled={busy} onClick={() => void connectCalendar(account.id, null)}>Reconnect calendar</Button>}
        {/* A CalDAV connect cannot be cancelled: the switch waits for its answer. */}
        <Switch checked={!!entry || !!connecting} label={name} disabled={!!connecting?.cancelling || (busy && !connecting) || (!!connecting && !connecting.browser)} onChange={toggle} />
      </SettingRow>
      {connecting?.browser && (
        <Banner tone="info" icon="clock" title="Waiting for the browser…" text="Your browser opens to allow calendar access. Finish there, then come back here." action={{ label: connecting.cancelling ? "Cancelling…" : "Cancel", onClick: cancel }} actionVariant="subtle" />
      )}
      {form && !entry && (
        <form className="flex flex-col gap-3" onSubmit={(e) => (e.preventDefault(), connect())}>
          <Field label="Calendar server (optional)" value={server} placeholder="Found from the address when empty" onChange={setServer} />
          <Text tone="secondary">{APP_PASSWORD}</Text>
          <div className="flex items-center gap-2">
            <Button type="submit" variant="primary" disabled={busy}>{connecting ? "Connecting…" : "Connect calendar"}</Button>
            <Button variant="subtle" disabled={busy} onClick={() => setForm(false)}>Cancel</Button>
          </div>
        </form>
      )}
      {error && <Banner tone="danger" title="Calendar could not be switched on" text={error} />}
      <Dialog open={asking} onClose={() => setAsking(false)} label="Remove calendars" width={480}>
        <div className="flex flex-col gap-4 p-6">
          <Text variant="heading" as="h2">{`Switch Calendar off for ${account.name}?`}</Text>
          <Text tone="secondary">Remove this account's calendars from HankoMail? Nothing changes on the server.</Text>
          <div className="flex justify-end gap-2">
            <Button onClick={() => setAsking(false)}>Keep them</Button>
            <Button variant="primary" onClick={() => (setAsking(false), void disconnectCalendar(account.id))}>Remove calendars</Button>
          </div>
        </div>
      </Dialog>
    </div>
  );
}
