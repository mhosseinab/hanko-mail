import { useEffect, useRef } from "react";
import { IconButton } from "../ui/IconButton";
import { SegmentedControl } from "../ui/SegmentedControl";

type View = "mail" | "calendar";
const OPTIONS: { value: View; label: string }[] = [
  { value: "mail", label: "Mail" },
  { value: "calendar", label: "Calendar" },
];

/** Set when the switch had the focus as it changed the view: the other sidebar's switch takes it. */
let keepFocus = false;

/** Mail | Calendar, at the top of both sidebars. Each sidebar draws its own, so the focus is handed
 * from one to the other. `inline` is the one in the header with two panes, where there is no
 * sidebar: it stays as the view changes and keeps its own focus. `onNewEvent` puts a + on the
 * Calendar tab, shown on hover (frame 38d). */
export function ViewSwitch({ view, onChange, inline, onNewEvent }: { view: View; onChange: (view: View) => void; inline?: boolean; onNewEvent?: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!keepFocus) return;
    keepFocus = false;
    box.current?.querySelector<HTMLElement>("[aria-checked=true]")?.focus();
  }, []);
  const change = (to: View) => {
    if (to === view) return;
    keepFocus = !inline && !!box.current?.contains(document.activeElement);
    onChange(to);
  };
  return (
    <div ref={box} className={`flex shrink-0 ${inline ? "" : "pb-2"}`}>
      <SegmentedControl label="Mail or calendar" value={view} options={OPTIONS} onChange={change} wide={!inline}
        extra={onNewEvent && { value: "calendar", node: <IconButton icon="plus" label="New event" size={20} filled onClick={onNewEvent} /> }} />
    </div>
  );
}
