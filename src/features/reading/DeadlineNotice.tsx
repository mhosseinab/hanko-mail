import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { dueLabel } from "../../lib/deadline";
import { longTime } from "../../lib/dates";

// A message's deadline, above its text: when it is due, Change and Done.
export function DeadlineNotice({ id }: { id: number }) {
  const s = useApp();
  const at = s.deadlines[id];
  if (!at) return null;
  const now = new Date();
  const { tone } = dueLabel(at, now);
  const when = longTime(new Date(at * 1000), now);
  return (
    <Banner
      tone={tone}
      icon="hourglass"
      title={tone === "danger" ? `Overdue since ${when}` : `Due ${when}`}
      text="A deadline you set on this message. It stays on this computer."
      action={{ label: "Done", onClick: () => void s.setDeadline([id], null) }}
      extra={<Button variant="subtle" onClick={() => s.setPicker("deadline")}>Change</Button>}
    />
  );
}
