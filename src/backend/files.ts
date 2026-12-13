// The part of the engine that reads attached files.
import type { FilesProgress } from "../types";
import type { Unsubscribe } from "./api";

export interface FilesApi {
  filesProgress(): Promise<FilesProgress>;
  onFilesProgress(listener: (progress: FilesProgress) => void): Unsubscribe;
}
