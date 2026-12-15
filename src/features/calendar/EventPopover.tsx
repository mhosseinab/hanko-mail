import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useApp } from "../../state";
import { Popover } from "../../ui/Popover";
import { EventDetails } from "./EventDetails";

/**
 * The selected event's details in Week and Month view: a popover beside the event that was chosen
 * (the focused one, else the first piece of it in `view`). The focus stays on the event, and Tab
 * from it goes into the details. Escape or a click outside closes it, and the focus goes back to
 * the event.
 */
export function EventPopover({ view }: { view: "Week" | "Month" }) {
  const id = useApp((s) => s.selectedEvent);
  const anchor = useRef<HTMLElement | null>(null);
  const [placed, setPlaced] = useState<number | null>(null);
  useLayoutEffect(() => {
    const region = document.querySelector(`[role=region][aria-label="${view} view"]`);
    const active = document.activeElement;
    const chosen = (el: Element | null): el is HTMLElement => el instanceof HTMLElement && el.getAttribute("aria-pressed") === "true" && !!region?.contains(el);
    anchor.current = id === null ? null : chosen(active) ? active : (region?.querySelector<HTMLElement>("button[aria-pressed=true]") ?? null);
    setPlaced(anchor.current ? id : null);
  }, [id, view]);
  const open = placed !== null && placed === id;
  // The details float at the end of the page: Tab from the event goes into them first.
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Tab" || e.shiftKey || document.activeElement !== anchor.current) return;
      const panel = document.querySelector<HTMLElement>('[role=dialog][aria-label="Event details"] [tabindex="-1"]');
      if (!panel) return;
      e.preventDefault();
      panel.focus();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [open]);
  const close = () => useApp.getState().selectEvent(null);
  return (
    <Popover anchor={anchor} open={open} onClose={close} label="Event details" placement="right-start" width={380}>
      <EventDetails bare onClose={close} />
    </Popover>
  );
}
