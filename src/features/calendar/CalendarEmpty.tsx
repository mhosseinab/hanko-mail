import { useRef } from "react";
import { Card } from "../../patterns/Card";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Text } from "../../ui/Text";

/** The calendar with no account's Calendar on: Connect calendar for each account. A password
 * account's server is found from its address; one typed by hand goes in Settings · Accounts. */
export function CalendarEmpty() {
  const accounts = useApp((s) => s.accounts);
  const connecting = useApp((s) => s.calendarConnecting);
  const error = useApp((s) => s.calendarConnectError);
  const { connectCalendar, cancelCalendarConnect, setDialog } = useApp.getState();
  const list = useRef<HTMLDivElement>(null);
  // Once the wait is cancelled, focus goes back to that account's Connect calendar.
  const cancel = (accountId: number) =>
    void cancelCalendarConnect().then(() => requestAnimationFrame(() => list.current?.querySelector<HTMLElement>(`[data-account="${accountId}"] button`)?.focus()));
  return (
    <section aria-label="Connect a calendar" className="flex w-full max-w-[640px] flex-col gap-4 p-6">
      <Text variant="title" as="h2">Connect a calendar</Text>
      <Text tone="secondary" as="p">Switch Calendar on for an account to see its events here. Nothing changes on the server.</Text>
      <div ref={list} className="flex w-full">
        <Card>
          {accounts.map((a) => (
            <div key={a.id} role="group" aria-label={a.name} data-account={a.id} className="flex h-[76px] items-center gap-4">
              <span className="flex min-w-0 flex-1 flex-col gap-1">
                <Text variant="strong">{a.name}</Text>
                <Text tone="secondary" truncate>{a.address}</Text>
              </span>
              <Button disabled={connecting !== null} onClick={() => void connectCalendar(a.id, null)}>{connecting?.accountId === a.id ? "Connecting…" : "Connect calendar"}</Button>
            </div>
          ))}
        </Card>
      </div>
      {connecting?.browser && (
        <Banner tone="info" icon="clock" title="Waiting for the browser…" text="Your browser opens to allow calendar access. Finish there, then come back here." action={{ label: connecting.cancelling ? "Cancelling…" : "Cancel", onClick: () => cancel(connecting.accountId) }} actionVariant="subtle" />
      )}
      {error && <Banner tone="danger" title="Calendar could not be switched on" text={error.text} action={{ label: "Open Settings", onClick: () => setDialog("settings", "accounts") }} />}
    </section>
  );
}
