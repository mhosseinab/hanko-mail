import { useApp } from "../../state";
import { CalendarToggle } from "../../patterns/CalendarToggle";
import { ViewSwitch } from "../../patterns/ViewSwitch";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { MiniMonth } from "./MiniMonth";

// The calendar's sidebar, in the folders' place: the switch, New event, the mini month, the
// calendars by account, and how loading went.

const providerOf = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");

export function CalendarNav() {
  const accounts = useApp((s) => s.accounts);
  const calendars = useApp((s) => s.calendars);
  const anchor = useApp((s) => s.calendarAnchor);
  const status = useApp((s) => s.calendarStatus);
  const { setView, showDay, setCalendarShown, openCalendar, openNewEvent } = useApp.getState();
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
      <div role="status" className="flex h-7 shrink-0 items-center gap-2 px-2">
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
        ) : (
          <>
            <Icon name="check" size={14} />
            <Text variant="small" tone="secondary">All calendars up to date</Text>
          </>
        )}
      </div>
    </nav>
  );
}
