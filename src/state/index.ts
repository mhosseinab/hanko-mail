// The one store of the interface, assembled from its slices. A component subscribes to a
// value through a selector; a slice calls the backend; a component never does.
import { create } from "zustand";
import { createAccounts } from "./accounts";
import { createAi } from "./ai";
import { createCompose } from "./compose";
import { createOutbox } from "./outbox";
import { createAssistant } from "./assistant";
import { createReadAll } from "./readAll";
import { createRewrite } from "./rewrite";
import { createAiConnection } from "./aiConnection";
import { createFiles } from "./files";
import { createMeaning } from "./meaning";
import { createMemory } from "./memory";
import { createSetup } from "./setup";
import { createMail } from "./mail";
import { createMailActions } from "./mailActions";
import { createSearch } from "./search";
import { createSelection } from "./selection";
import { createSettings } from "./settings";
import type { AppState } from "./types";
import { createUi } from "./ui";
import { createWork } from "./work";

/** A fresh store; the app uses one, tests make their own. */
export const createAppStore = () =>
  create<AppState>()((...a) => ({
    ...createAccounts(...a),
    ...createMail(...a),
    ...createMailActions(...a),
    ...createSelection(...a),
    ...createCompose(...a),
    ...createOutbox(...a),
    ...createAssistant(...a),
    ...createReadAll(...a),
    ...createRewrite(...a),
    ...createAiConnection(...a),
    ...createFiles(...a),
    ...createMeaning(...a),
    ...createMemory(...a),
    ...createSetup(...a),
    ...createSearch(...a),
    ...createAi(...a),
    ...createSettings(...a),
    ...createUi(...a),
    ...createWork(...a),
  }));

export const useApp = createAppStore();

export type { AppState, Only, SettingsPage, Tab, Toast } from "./types";
export { ALL_INBOXES, OUTBOX, VIEWS, allInboxes, currentFolder, selectAccounts, selectFolders, selectProgress } from "./accounts";
export { PAGE, selectDetail, selectItems, selectPinned, selectThread } from "./mail";
export { selectMessageId, selectSelected } from "./selection";
export { SAVE_DELAY_MS, selectDraft, selectDrafts } from "./compose";
export { selectOutbox } from "./outbox";
export { noFilters, selectFilters, selectQuery } from "./search";
export { selectAnswer, selectSendPreview } from "./ai";
export { selectSetting, selectSettings } from "./settings";
export { MARK_READ_DELAY_MS } from "./mail";
export { REFRESH_DELAY_MS, selectDialog, selectToast } from "./ui";
export { useBackgroundWork, type Work } from "./work";
export { replyDraft, replyRecipients } from "./quote";
