import type { ReactNode } from "react";
import type { AttachedFile } from "../../state/files";
import { DocumentViewer } from "./DocumentViewer";
import { PdfViewer } from "./PdfViewer";

const PDF = /\.pdf$/i;
const DOCUMENT = /\.(x?html?|doc[xm]|xls[xm]?|ods)$/i;

/** Whether a click on the file shows it inside HankoMail. */
export const shownHere = (name: string) => PDF.test(name) || DOCUMENT.test(name);

export interface FileViewerProps {
  file: AttachedFile;
  /** The app's notices, such as "… was saved". */
  notices: ReactNode;
}

/** The attached file that was clicked. The engine reads it in a process of its own; the file itself is never opened here. */
export function FileViewer(props: FileViewerProps) {
  return PDF.test(props.file.name) ? <PdfViewer {...props} /> : <DocumentViewer {...props} />;
}
