import { useState, type ReactNode } from "react";
import { useApp } from "../../state";
import type { AttachedFile } from "../../state/files";
import { plural } from "../../state/types";
import { OverlayHeader } from "../../patterns/OverlayHeader";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { IconButton } from "../../ui/IconButton";
import { PageStack } from "../../ui/PageStack";
import { Spinner } from "../../ui/Spinner";
import { Text } from "../../ui/Text";
import { useFileActions } from "./useFileActions";

const WIDTH = 960;

interface PdfViewerProps {
  file: AttachedFile;
  /** The app's notices, such as "… was saved". */
  notices: ReactNode;
}

/** An attached PDF as pictures of its pages. The engine draws one when the reader comes near it; the file itself is never opened here. */
export function PdfViewer({ file, notices }: PdfViewerProps) {
  const drawPage = useApp((s) => s.drawPage);
  const close = useApp((s) => s.closeFile);
  const narrow = useApp((s) => s.narrow);
  const { doing, open, save } = useFileActions(file);
  const [pictures, setPictures] = useState<string[]>([]);
  const [total, setTotal] = useState(0);
  const [error, setError] = useState("");
  const more = !error && (total === 0 || pictures.length < total);

  const next = async () => {
    if (!more) return;
    const width = Math.round(Math.min(window.innerWidth, WIDTH) * window.devicePixelRatio);
    const page = await drawPage(file, pictures.length + 1, width);
    if (typeof page === "string") return setError(page);
    setTotal(page.pages);
    setPictures((all) => [...all, page.picture]);
  };

  const size = narrow ? 44 : 40;
  const actions = (
    <>
      <Button size={size} disabled={doing !== null} onClick={open}>{doing === "Opening…" ? doing : "Open in another app"}</Button>
      <Button size={size} disabled={doing !== null} onClick={save}>{doing === "Saving…" ? doing : "Save"}</Button>
    </>
  );
  const count = total > 0 && <Text variant="small" tone="muted">{plural(total, "page")}</Text>;
  const pages = (
    <PageStack pictures={pictures} total={total} onNearEnd={() => void next()}>
      {error ? (
        <Text tone="danger">{error}</Text>
      ) : (
        more && (
          <div role="status" className="flex items-center justify-center gap-2 p-4">
            <Spinner />
            <Text tone="muted">{total === 0 ? "Opening the file…" : `Page ${pictures.length + 1} of ${total}…`}</Text>
          </div>
        )
      )}
    </PageStack>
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
          {pages}
        </div>
        {notices}
      </Dialog>
    );
  return (
    <Dialog open onClose={close} label={file.name} width={WIDTH}>
      <div className="flex h-[calc(100vh-48px)] flex-col">
        <OverlayHeader title={file.name} tabs={count} actions={actions} onClose={close} />
        {pages}
      </div>
      {notices}
    </Dialog>
  );
}
