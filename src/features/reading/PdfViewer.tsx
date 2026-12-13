import { useState } from "react";
import { useApp } from "../../state";
import { plural } from "../../state/types";
import { PageStack } from "../../ui/PageStack";
import { Text } from "../../ui/Text";
import type { FileViewerProps } from "./FileViewer";
import { Loading, ViewerFrame, WIDTH } from "./ViewerFrame";

/** An attached PDF as pictures of its pages. The engine draws one when the reader comes near it. */
export function PdfViewer({ file, notices }: FileViewerProps) {
  const drawPage = useApp((s) => s.drawPage);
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

  const count = total > 0 && <Text variant="small" tone="muted">{plural(total, "page")}</Text>;
  return (
    <ViewerFrame file={file} notices={notices} count={count} openable>
      <PageStack pictures={pictures} total={total} onNearEnd={() => void next()}>
        {error ? <Text tone="danger">{error}</Text> : more && <Loading>{total === 0 ? "Opening the file…" : `Page ${pictures.length + 1} of ${total}…`}</Loading>}
      </PageStack>
    </ViewerFrame>
  );
}
