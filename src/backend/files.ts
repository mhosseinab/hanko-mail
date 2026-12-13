// The part of the engine that reads attached files.
import type { AttachmentPage, AttachmentText, FilesProgress } from "../types";
import type { Unsubscribe } from "./api";

export interface FilesApi {
  filesProgress(): Promise<FilesProgress>;
  onFilesProgress(listener: (progress: FilesProgress) => void): Unsubscribe;
  /** Draws a page (counted from 1) of an attached PDF, about `width` pixels wide. */
  attachmentPage(id: number, index: number, page: number, width: number): Promise<AttachmentPage>;
  /** What an attached web page, Word file or sheet says. */
  attachmentText(id: number, index: number): Promise<AttachmentText>;
  /** The viewer of the file was closed: the engine forgets the file. */
  closeAttachment(id: number, index: number): Promise<void>;
}
