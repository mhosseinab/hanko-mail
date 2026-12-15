import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";

/** In a narrow window, where the sidebar's status line is out of sight: a notice for each account
 * whose calendar access has ended (with Reconnect calendar) or whose last sync failed, and why a
 * Reconnect failed. */
export function CalendarNotices() {
  const accounts = useApp((s) => s.accounts);
  const synced = useApp((s) => s.calendarAccounts);
  const connecting = useApp((s) => s.calendarConnecting);
  const failed = useApp((s) => s.calendarConnectError);
  const { connectCalendar } = useApp.getState();
  const nameOf = (id: number) => accounts.find((a) => a.id === id)?.name ?? "";
  const problems = (synced ?? []).filter((a) => a.reconnect || a.error !== null);
  if (problems.length === 0 && !failed) return null;
  return (
    <div className="flex shrink-0 flex-col gap-2 px-6 pb-2">
      {problems.map((a) =>
        a.reconnect ? (
          <Banner key={a.accountId} tone="danger" title="Calendar access has ended" text={`${nameOf(a.accountId)}: the calendar's access has ended.`}
            action={connecting ? undefined : { label: "Reconnect calendar", onClick: () => void connectCalendar(a.accountId, null) }} />
        ) : (
          <Banner key={a.accountId} tone="danger" title="Calendar could not sync" text={`${nameOf(a.accountId)}: ${a.error}`} />
        ),
      )}
      {failed && <Banner tone="danger" title="Calendar could not be switched on" text={`${nameOf(failed.accountId)}: ${failed.text}`} />}
    </div>
  );
}
