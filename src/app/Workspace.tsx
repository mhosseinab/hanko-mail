import { useEffect, useState, type ReactNode } from "react";
import { Surface } from "../ui/Surface";

// The columns under the header: folders 220, list 340 (300 with Ask
// Hanko open), the main pane, and Ask Hanko 340. Three panes from 1100 px, two from 700, one below.

export type MainSlot = "empty" | "reading" | "composer" | "selection";
type PanePosition = "right" | "below" | "full";

/** The window's width, followed as it changes. */
export function useWindowWidth() {
  const [width, setWidth] = useState(() => window.innerWidth);
  useEffect(() => {
    const on = () => setWidth(window.innerWidth);
    on(); // a resize between the first render and this effect would be missed
    window.addEventListener("resize", on);
    return () => window.removeEventListener("resize", on);
  }, []);
  return width;
}

type Layout = "three" | "two" | "one";
export const layoutFor = (width: number): Layout => (width >= 1100 ? "three" : width >= 700 ? "two" : "one");

interface WorkspaceProps {
  header: ReactNode;
  folders: ReactNode;
  /** The accessible name of the folder pane ("Folders", or "Calendars" in the calendar). */
  foldersLabel?: string;
  list: ReactNode;
  main: ReactNode;
  /** Which main view is showing; with one pane, anything but "empty" replaces the list. */
  slot: MainSlot;
  ask?: ReactNode;
  /** Ask Hanko takes the reading pane's place. */
  askWide?: boolean;
  /** Over the list and the main pane (the calendar's Up next in the mail). */
  top?: ReactNode;
  /** Search results: one view in place of the list and the main pane. */
  wide?: ReactNode;
  /** The accessible name of the wide view ("Search", "Settings"). */
  wideLabel?: string;
  position?: PanePosition;
  /** The folder pane is open over the list (two- and one-pane layouts). */
  foldersOpen?: boolean;
  /** A click beside the folder overlay closes it. */
  onFoldersClose?: () => void;
}

export function Workspace({ header, folders, foldersLabel = "Folders", list, main, top, slot, ask, askWide, wide, wideLabel = "Search", position = "right", foldersOpen, onFoldersClose }: WorkspaceProps) {
  const layout = layoutFor(useWindowWidth());
  const showFolders = layout === "three" || foldersOpen;
  const showAsk = !!ask && layout !== "one";
  const opened = slot !== "empty";
  const listWidth = showAsk ? "w-[300px]" : "w-[340px]";
  // One pane, or "full window" reading: the open message replaces the list.
  // In two panes Ask Hanko leaves one slot for the list or the open message.
  // Maximised, Ask Hanko takes the main pane's place: the mail column is the list alone, at its
  // fixed width. Sized by its content instead, the list's unwrapped rows and the Up next chips
  // would widen it and leave Ask Hanko less than its normal 340 px on a laptop screen.
  const askTakesMain = showAsk && !!askWide && !wide;
  const singleMailPane = layout === "one" || (layout === "two" && showAsk && !askWide);
  const mainOnly = opened && !askTakesMain && (singleMailPane || position === "full");
  const listOnly = askTakesMain || (singleMailPane && !opened);
  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden">
      {header}
      <div className="relative flex min-h-0 flex-1">
        {showFolders && layout !== "three" && <div aria-hidden="true" className="absolute inset-0 z-10" onClick={onFoldersClose} />}
        {showFolders && (
          <div className={layout === "three" ? "w-[220px] shrink-0" : "absolute inset-y-0 left-0 z-20 w-[220px]"}>
            <Surface tone="canvas" label={foldersLabel}>{folders}</Surface>
          </div>
        )}
        <div className={`flex min-w-0 flex-col ${askTakesMain ? `${listWidth} shrink-0` : "flex-1"}`}>
        {!wide && !askTakesMain && top && <div className="shrink-0"><Surface tone="canvas">{top}</Surface></div>}
        <div className="flex min-h-0 flex-1">
        {wide ? (
          <div className="min-w-0 flex-1"><Surface tone="surface" label={wideLabel}>{wide}</Surface></div>
        ) : position === "below" && layout !== "one" && !askTakesMain ? (
          <div className="flex min-w-0 flex-1 flex-col">
            <div className="h-2/5 min-h-0 shrink-0">
              <Surface tone="surface" line="bottom" label="Messages">{list}</Surface>
            </div>
            <div className="min-h-0 flex-1"><Surface tone="surface" label="Reading">{main}</Surface></div>
          </div>
        ) : (
          <>
            {!mainOnly && (
              <div className={listOnly ? "min-w-0 flex-1" : `${listWidth} shrink-0`}>
                <Surface tone="surface" label="Messages">{list}</Surface>
              </div>
            )}
            {!listOnly && <div className="min-w-0 flex-1"><Surface tone="surface" label="Reading">{main}</Surface></div>}
          </>
        )}
        </div>
        </div>
        {showAsk && (
          <div className={askWide ? "min-w-0 flex-1" : "w-[340px] shrink-0"}>
            <Surface tone="surface" line="left" label="Ask Hanko">{ask}</Surface>
          </div>
        )}
      </div>
    </div>
  );
}
