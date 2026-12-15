import { useRef } from "react";
import { syncedAt, useApp } from "../../state";
import { CalendarToggle } from "../../patterns/CalendarToggle";
import { ViewSwitch } from "../../patterns/ViewSwitch";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { MiniMonth } from "./MiniMonth";

// The calendar's sidebar, in the folders' place: the switch, New event, the mini month, the
// calendars by account, and how loading and each account's sync went: the last sync time, an
// account's error, and Reconnect calendar once its access has ended.

const providerOf = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");

export function CalendarNav() {
  const accounts = useApp((s) => s.accounts);
  const calendars = useApp((s) => s.calendars);
  const anchor = useApp((s) => s.calendarAnchor);
  const status = useApp((s) => s.calendarStatus);
  const synced = useApp((s) => s.calendarAccounts);
  const connecting = useApp((s) => s.calendarConnecting);
  const failed = useApp((s) => s.calendarConnectError);
  const box = useRef<HTMLDivElement>(null);
  const { setView, showDay, setCalendarShown, openCalendar, openNewEvent, connectCalendar, cancelCalendarConnect } = useApp.getState();
  const nameOf = (id: number) => accounts.find((a) => a.id === id)?.name ?? "";
  // Once the wait is cancelled, focus goes back to the Reconnect calendar that started it, the account's own.
  const cancel = (accountId: number) =>
    void cancelCalendarConnect().then(() => requestAnimationFrame(() => box.current?.querySelector<HTMLElement>(`[data-account="${accountId}"] button`)?.focus()));
  const problems = (synced ?? []).filter((a) => a.reconnect || a.error !== null);
  const times = (synced ?? []).map((a) => a.lastSynced);
  // The oldest of the accounts' last syncs: everything shown is at least that fresh.
  const last = times.length > 0 && times.every((t) => t !== null) ? Math.min(...(times as number[])) : null;
  return (
    <nav aria-label="Calendars" className="flex size-full flex-col gap-1 overflow-y-auto p-4">
      <ViewSwitch view="calendar" onChange={setView} />
      <Button variant="primary" size={44} iconStart="plus" wide onClick={() => openNewEvent()}>New event</Button>
      {anchor && <MiniMonth anchor={anchor} onDay={showDay} />}
      <div className="flex h-9 shrink-0 items-end px-2 pb-1"><Text variant="caption" tone="muted">CALENDARS</Text></div>
      {accounts.map((a) => {
        const own = calendars.filter((c) => c.accountId === a.id);
        return own.length > 0 && <CalendarToggle key={a.id} account={`${a.name} · ${providerOf(a.kind)}`} calendars={own} onShown={(id, on) => void setCalendarShown(id, on)} />;
      })}
      <span className="flex-1" />
      <div ref={box} role="status" className="flex shrink-0 flex-col gap-1 px-2">
        {connecting?.browser && (
          <span className="flex min-h-7 items-center gap-2">
            <Icon name="clock" size={14} />
            <Text variant="small" tone="secondary">Waiting for the browser…</Text>
            <TextButton label={connecting.cancelling ? "Cancelling…" : "Cancel"} onClick={() => cancel(connecting.accountId)} />
          </span>
        )}
        {/* With no account's Calendar on, the empty calendar's own notice says why. */}
        {failed && synced?.length !== 0 && (
          <span className="flex items-baseline gap-2 py-1">
            <Icon name="info-circle" size={14} tone="danger" />
            <Text variant="small" tone="secondary">{`${nameOf(failed.accountId)}: ${failed.text}`}</Text>
          </span>
        )}
        {problems.map((a) => (
          <span key={a.accountId} data-account={a.accountId} className="flex flex-col items-start gap-1 py-1">
            <span className="flex items-baseline gap-2">
              <Icon name="info-circle" size={14} tone="danger" />
              <Text variant="small" tone="secondary">{a.reconnect ? `${nameOf(a.accountId)}: the calendar's access has ended.` : `${nameOf(a.accountId)}: ${a.error}`}</Text>
            </span>
            {a.reconnect && !connecting && <span className="pl-[22px]"><TextButton label="Reconnect calendar" onClick={() => void connectCalendar(a.accountId, null)} /></span>}
          </span>
        ))}
        <span className="flex min-h-7 items-center gap-2">
          {status === "error" ? (
            <>
              <Icon name="info-circle" size={14} tone="danger" />
              <TextButton label="Calendars could not be loaded. Try again" onClick={() => void openCalendar()} />
            </>
          ) : status === "loading" && calendars.length === 0 ? (
            <>
              <Icon name="clock" size={14} />
              <Text variant="small" tone="secondary">Loading calendars…</Text>
            </>
          ) : synced?.length === 0 ? (
            <Text variant="small" tone="secondary">No calendar connected</Text>
          ) : problems.length > 0 ? null : synced && last === null ? (
            <>
              <Icon name="clock" size={14} />
              <Text variant="small" tone="secondary">Syncing calendars…</Text>
            </>
          ) : (
            <>
              <Icon name="check" size={14} tone="success" />
              <span className="flex min-w-0 flex-col">
                <Text variant="small" tone="secondary" truncate>All calendars up to date</Text>
                {last !== null && <Text variant="small" tone="muted" truncate>{`Last synced ${syncedAt(last)}`}</Text>}
              </span>
            </>
          )}
        </span>
      </div>
    </nav>
  );
}
