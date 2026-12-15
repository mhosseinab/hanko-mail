import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useApp } from "../../state";
import { Popover } from "../../ui/Popover";
import { EventDetails } from "./EventDetails";

/**
 * The selected event in every view: its summary beside the event (frame 36a), and Open full details
 * makes it a wide window centred over the dimmed calendar (frame 36b). With no event in sight
 * (chosen from search or Up next off screen) the summary is centred too.
 * The focus stays on the event that was chosen (the focused one, else the pressed one), and Tab from
 * it goes into the card. Escape, Close or a click outside closes it, and the focus goes back to the
 * event, even when the click did not focus it (WebKit on macOS).
 */
export function EventPreview() {
  const id = useApp((s) => s.selectedEvent);
  const anchor = useRef<HTMLElement | null>(null);
  const [full, setFull] = useState(false);
  // Read while rendering, when the selection changes: the popover places itself in its own layout
  // effect, which runs before this component's.
  const [shown, setShown] = useState(id);
  if (shown !== id) {
    setShown(id);
    setFull(false);
  }
  if (id !== null && shown !== id && typeof document !== "undefined") {
    const active = document.activeElement;
    anchor.current = active instanceof HTMLElement && active.hasAttribute("aria-pressed")
      ? active
      : document.querySelector<HTMLElement>('[role=region][aria-label$=" view"] button[aria-pressed=true]');
  }
  const open = id !== null;
  // A click that did not focus the event (WebKit on macOS): it is the pressed one once drawn.
  useLayoutEffect(() => {
    if (id !== null && !anchor.current?.isConnected) anchor.current = document.querySelector<HTMLElement>('[role=region][aria-label$=" view"] button[aria-pressed=true]');
  }, [id]);
  // The card is drawn at the end of the page: Tab from the event goes into it first.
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
  const close = () => {
    useApp.getState().selectEvent(null);
    anchor.current?.focus();
  };
  return (
    <Popover key={full ? "full" : "summary"} anchor={anchor} open={open} onClose={close} label="Event details" width={full ? 1080 : 520} placement="right-start" centred={full || !anchor.current?.isConnected} flush>
      <EventDetails onClose={close} full={full} onExpand={() => setFull(true)} />
    </Popover>
  );
}
