import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { dueLabel, dueLine } from "../../lib/deadline";
import { longTime } from "../../lib/dates";

// A message's deadline, under its subject (frame 6a): when it is due, and Done. It is changed from
// the message's More menu.
export function DeadlineNotice({ id }: { id: number }) {
  const s = useApp();
  const at = s.deadlines[id];
  if (!at) return null;
  const now = new Date();
  const { tone } = dueLabel(at, now);
  return (
    <Banner
      single
      tone={tone}
      icon="hourglass"
      title={tone === "danger" ? `Overdue since ${longTime(new Date(at * 1000), now)}` : dueLine(at, now)}
      extra={<Button variant="subtle" iconStart="check" onClick={() => void s.setDeadline([id], null)}>Done</Button>}
    />
  );
}
