// The part of the engine that reads attached files and searches by meaning.
import type { FilesProgress, MeaningChoice, MeaningEstimate, MeaningModel, MeaningSavedServer, MeaningServer, MeaningStatus, MeaningTested } from "../types";
import type { Unsubscribe } from "./api";

export interface FilesApi {
  filesProgress(): Promise<FilesProgress>;
  onFilesProgress(listener: (progress: FilesProgress) => void): Unsubscribe;
}

/** Each call that changes something answers with the new status. */
export interface MeaningApi {
  meaningStatus(): Promise<MeaningStatus>;
  meaningModels(): Promise<MeaningModel[]>;
  /** The saved server; its key stays in the engine. */
  meaningServer(): Promise<MeaningSavedServer | null>;
  /** Sends one made-up sentence. A null key means the saved one, which only goes to the saved address. */
  meaningTestServer(server: MeaningServer, key: string | null): Promise<MeaningTested>;
  /** Counts what a server would be sent, with attached files when the AI may read them; sends nothing. */
  meaningServerEstimate(): Promise<MeaningEstimate>;
  /** Switches on, or changes the model, and downloads it when needed. Call it only once the user agreed. */
  meaningChoose(choice: MeaningChoice): Promise<MeaningStatus>;
  /** Switches on with the model chosen earlier. Rejects when its files are missing or its server was not agreed to. */
  meaningOn(): Promise<MeaningStatus>;
  /** Stops, and keeps the model and the index. */
  meaningOff(): Promise<MeaningStatus>;
  /** Deletes the index and builds it again with the model that is here. */
  meaningReset(): Promise<MeaningStatus>;
  /** Deletes the index, the model and the saved key. Only while off. */
  meaningRemove(): Promise<MeaningStatus>;
  /** Gives up the download or the change under way, also while the new index is made. The model in use stays. */
  meaningCancelDownload(): Promise<MeaningStatus>;
  /** Records that the server in use may be sent the text of attached files. Call it only once the user agreed. */
  meaningFilesAgreed(): Promise<MeaningStatus>;
  onMeaningProgress(listener: (status: MeaningStatus) => void): Unsubscribe;
}
