// The one store of the interface, assembled from its slices. A component subscribes to a
// value through a selector; a slice calls the backend; a component never does.
import { create } from "zustand";
import { createAccounts } from "./accounts";
import { createAi } from "./ai";
import { createCalendar } from "./calendar";
import { createCalendarConnect } from "./calendarConnect";
import { createCompose } from "./compose";
import { createConfirm } from "./confirm";
import { createEventDialog } from "./eventDialog";
import { createOutbox } from "./outbox";
import { createAssistant } from "./assistant";
import { createRewrite } from "./rewrite";
import { createTranslations } from "./translations";
import { createAiConnection } from "./aiConnection";
import { createAiProviders } from "./aiProviders";
import { createFiles } from "./files";
import { createMemory } from "./memory";
import { createSetup } from "./setup";
import { createMail } from "./mail";
import { createMailActions } from "./mailActions";
import { createSearch } from "./search";
import { createSelection } from "./selection";
import { createSettings } from "./settings";
import { createTemplates } from "./templates";
import { createFollowUps } from "./followUps";
import { createDeadlines } from "./deadlines";
import { createKinds } from "./kinds";
import { createSenderGroups } from "./senderGroups";
import { createScreening } from "./screening";
import { createSendTo } from "./sendTo";
import { createToday } from "./today";
import { createSuggestions } from "./suggestions";
import type { AppState } from "./types";
import { createUpdates } from "./updates";
import { createUi } from "./ui";
import { createWork } from "./work";

/** A fresh store; the app uses one, tests make their own. */
export const createAppStore = () =>
  create<AppState>()((...a) => ({
    ...createAccounts(...a),
    ...createMail(...a),
    ...createMailActions(...a),
    ...createConfirm(...a),
    ...createSelection(...a),
    ...createCompose(...a),
    ...createOutbox(...a),
    ...createAssistant(...a),
    ...createRewrite(...a),
    ...createTranslations(...a),
    ...createAiConnection(...a),
    ...createAiProviders(...a),
    ...createFiles(...a),
    ...createMemory(...a),
    ...createSetup(...a),
    ...createSearch(...a),
    ...createAi(...a),
    ...createSettings(...a),
    ...createTemplates(...a),
    ...createFollowUps(...a),
    ...createDeadlines(...a),
    ...createKinds(...a),
    ...createSenderGroups(...a),
    ...createScreening(...a),
    ...createSendTo(...a),
    ...createToday(...a),
    ...createSuggestions(...a),
    ...createUpdates(...a),
    ...createUi(...a),
    ...createWork(...a),
    ...createCalendar(...a),
    ...createCalendarConnect(...a),
    ...createEventDialog(...a),
  }));

export const useApp = createAppStore();

export type { AppState, Only, SettingsPage, Tab, Toast } from "./types";
export { ALL_INBOXES, OUTBOX, VIEWS, allInboxes, currentFolder, selectAccounts, selectFolders, selectProgress } from "./accounts";
export { drawnRows, KIND_VIEWS, kindsShown, kindView, otherTab, placeInGroup, senderMail } from "./listOrder";
export { PAGE, selectDetail, selectItems, selectPinned, selectThread } from "./mail";
export { selectMessageId, selectSelected } from "./selection";
export { SAVE_DELAY_MS } from "./draftSaves";
export { selectDraft, selectDrafts } from "./compose";
export { selectOutbox } from "./outbox";
export { noFilters, selectFilters, selectQuery } from "./search";
export { selectAnswer, selectSendPreview } from "./ai";
export { selectSetting, selectSettings } from "./settings";
export { MARK_READ_DELAY_MS } from "./mailActions";
export { REFRESH_DELAY_MS, selectDialog, selectToast } from "./ui";
export { useBackgroundWork, type Work } from "./work";
export { calendarLocale, calendarRange, currentDay, shownCalendarMode, type CalendarMode, type Rsvp } from "./calendar";
export { syncedAt } from "./calendarConnect";
export { replyDraft, replyRecipients } from "./quote";
