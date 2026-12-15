import type { ReactNode } from "react";
import { useApp } from "../../state";
import type { AttachedFile } from "../../state/files";
import { OverlayHeader } from "../../patterns/OverlayHeader";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { IconButton } from "../../ui/IconButton";
import { Spinner } from "../../ui/Spinner";
import { Text } from "../../ui/Text";
import { useFileActions } from "./useFileActions";

export const WIDTH = 960;

interface ViewerFrameProps {
  file: AttachedFile;
  notices: ReactNode;
  /** Beside the name: how many pages there are. */
  count?: ReactNode;
  /** Whether the default app may be given the file. */
  openable: boolean;
  /** The file itself, in a box that scrolls. */
  children: ReactNode;
}

/** The window around an attached file: its name, opening it in the default app, saving and closing. */
export function ViewerFrame({ file, notices, count, openable, children }: ViewerFrameProps) {
  const close = useApp((s) => s.closeFile);
  const narrow = useApp((s) => s.narrow);
  const { doing, open, save } = useFileActions(file);
  const size = narrow ? 44 : 40;
  const actions = (
    <>
      {openable && <Button size={size} disabled={doing !== null} onClick={open}>{doing === "Opening…" ? doing : "Open in Default App"}</Button>}
      <Button size={size} disabled={doing !== null} onClick={save}>{doing === "Saving…" ? doing : "Save"}</Button>
    </>
  );
  // A narrow window gives the file the whole window, with back in place of close.
  if (narrow)
    return (
      <Dialog open onClose={close} label={file.name} full>
        <div className="flex h-full flex-col">
          <div className="flex h-14 shrink-0 items-center gap-1 py-1.5 pl-2 pr-4">
            <IconButton icon="arrow-left" size={44} label="Back" onClick={close} />
            <h2 className="m-0 flex min-w-0 flex-1"><Text variant="heading" truncate>{file.name}</Text></h2>
            {count}
          </div>
          <div className="flex shrink-0 gap-2 px-4 pb-3">{actions}</div>
          {children}
        </div>
        {notices}
      </Dialog>
    );
  return (
    <Dialog open onClose={close} label={file.name} width={WIDTH}>
      <div className="flex h-[calc(100vh-48px)] flex-col">
        <OverlayHeader title={file.name} tabs={count} actions={actions} onClose={close} />
        {children}
      </div>
      {notices}
    </Dialog>
  );
}

/** The next part of the file is on its way. */
export function Loading({ children }: { children: string }) {
  return (
    <div role="status" className="flex items-center justify-center gap-2 p-4">
      <Spinner />
      <Text tone="muted">{children}</Text>
    </div>
  );
}
