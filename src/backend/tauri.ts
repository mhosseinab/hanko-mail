// The desktop app's backend: each method is one engine command. The only file that calls invoke.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AiAnswer, MessageSummary } from "../types";
import type { AiHear, Backend, Unsubscribe } from "./api";
import { changeQueue } from "./changes";

/** True inside the desktop app; false in a plain browser, where the sample backend is used. */
export const inTauri = isTauri();

function subscribe<T>(event: string, listener: (payload: T) => void): Unsubscribe {
  const pending = listen<T>(event, (e) => listener(e.payload));
  return () => void pending.then((off) => off());
}

const queue = changeQueue();

async function snapshot(command: string, args: Record<string, unknown>) {
  const [revision, rows] = await invoke<[number, MessageSummary[]]>(command, args);
  return Object.assign(rows, { revision });
}

/** A command that changes what is stored. */
const change = <T>(command: string, args?: Record<string, unknown>): Promise<T> => queue.change(() => invoke<T>(command, args));

/** Asks the model, and hears what is told about this one request on its way. */
async function hearing<T>(token: string, hear: AiHear, ask: () => Promise<T>): Promise<T> {
  const mine = <P extends { token: string }>(told: (payload: P) => void) => (e: { payload: P }) => e.payload.token === token && told(e.payload);
  // Both listen before the request goes: one that missed a review would wait for ever.
  const off = await Promise.all([listen("ai-step", mine(hear.step)), listen("ai-review", mine(hear.review)), listen("ai-live", mine(hear.live ?? (() => undefined)))]);
  try {
    return await ask();
  } finally {
    off.forEach((stop) => stop());
  }
}

export const tauriBackend: Backend = {
  real: true,
  appInfo: () => invoke("app_info"),
  windowAction: (action) => {
    const w = getCurrentWindow();
    return action === "minimise" ? w.minimize() : action === "maximise" ? w.toggleMaximize() : w.close();
  },

  listAccounts: () => invoke("list_accounts"),
  addAccount: (account) => invoke("add_account", { account }),
  serverCertificate: (server, outgoing) => invoke("server_certificate", { server, outgoing }),
  updateAccount: (id, account) => invoke("update_account", { id, account }),
  retryAccount: (id) => invoke("retry_account", { id }),
  pop3Settings: (id) => invoke("pop3_settings", { id }),
  setDeleteFromServer: (id, on) => change("set_delete_from_server", { id, on }),
  oauthSignIn: (provider, address, displayName, requestId, reconnectId) => invoke("oauth_sign_in", { provider, address, displayName, requestId, reconnectId }),
  oauthCancelSignIn: (requestId) => invoke("oauth_cancel_sign_in", { requestId }),
  signInProviders: () => invoke("sign_in_providers"),
  removeAccount: (id) => invoke("remove_account", { id }),
  reorderAccounts: (ids) => change("reorder_accounts", { ids }),
  renameAccount: (id, name) => change("rename_account", { id, name }),
  setSenderName: (id, name) => change("set_sender_name", { id, name }),
  syncNow: () => invoke("sync_now"),

  listFolders: () => invoke("list_folders"),
  setFavorite: (folderId, favorite) => change("set_favorite", { folderId, favorite }),
  listCalendars: () => invoke("list_calendars"),
  listEvents: (fromUtc, toUtc) => invoke("list_events", { fromUtc, toUtc }),
  setCalendarShown: (calendarId, shown) => change("set_calendar_shown", { calendarId, shown }),
  getEvent: (eventId) => invoke("get_event", { eventId }),
  respondToEvent: (eventId, response) => invoke("respond_to_event", { eventId, response }),
  createEvent: (draft) => invoke("create_event", { draft }),
  updateEvent: (eventId, draft, scope) => invoke("update_event", { eventId, draft, scope }),
  deleteEvent: (eventId, scope) => invoke("delete_event", { eventId, scope }),
  calendarStatus: () => invoke("calendar_status"),
  connectCalendar: (accountId, server, requestId) => invoke("connect_calendar", { accountId, server, requestId }),
  disconnectCalendar: (accountId) => invoke("disconnect_calendar", { accountId }),
  refreshCalendars: (accountId) => invoke("refresh_calendars", { accountId }),
  setCalendarReminders: (accountId, on) => change("set_calendar_reminders", { accountId, on }),
  onCalendarChanged: (listener) => subscribe("calendar-changed", listener),
  onCalendarStatus: (listener) => subscribe("calendar-status", listener),
  markFolderRead: (folderId) => change("mark_folder_read", { folderId }),
  listMessages: (folderId, focused, limit, offset, only, sort, by, peek = false) => snapshot("list_messages", { folderId, focused, limit, offset, only, sort: sort ?? null, by: by ?? null, peek }),
  listMessageIds: (folderId, focused, only) => invoke("list_message_ids", { folderId, focused, only, sender: null }),
  listPinned: (folderId, focused, only) => invoke("list_pinned", { folderId, focused, only }),
  search: (query, filters, offset) => snapshot("search_messages", { query, filters, offset }),
  searchServer: (query, accountId) => invoke("search_server", { query, accountId }),
  getMessage: (id) => invoke("get_message", { id }),
  threadMessages: (id) => invoke("thread_messages", { id }),

  setFlags: (id, flags) => invoke("set_flags", { id, unread: flags.unread ?? null, flagged: flags.flagged ?? null, pinned: flags.pinned ?? null }),
  setFlagsMany: (ids, flags) => invoke("set_flags_many", { ids, unread: flags.unread ?? null, flagged: flags.flagged ?? null }),
  moveMessages: (ids, target) =>
    change("move_messages", { ids, folderId: "folderId" in target ? target.folderId : null, role: "role" in target ? target.role : null }),
  messageMetadata: (ids, sender) => invoke("message_metadata", { ids, sender }),
  deleteMessages: (_ids, targets) => change("delete_messages", { targets }),
  undoMoves: (ops) => change("undo_moves", { ops }),
  sweep: (id) => invoke("sweep", { id }),
  patchLabel: (id, label, add) => change("set_categories", { id, categories: [], patch: [label, add] }),
  setCategories: (id, categories) => change("set_categories", { id, categories }),
  listLabels: () => invoke("list_labels"),
  createLabel: (name, colour) => change("create_label", { name, colour }),
  renameLabel: (from, to) => change("rename_label", { from, to }),
  setLabelColour: (name, colour) => change("set_label_colour", { name, colour }),
  snooze: (id, until) => change("snooze", { id, until }),
  blockSender: (id, wholeDomain) => change("block_sender", { id, wholeDomain }),
  setSenderFocus: (id, focused) => change("set_sender_focus", { id, focused }),

  sendMessage: ({ editable, ...draft }, followUpAt) => invoke("send_message", { draft, editable, followUp: followUpAt ?? null }),
  cancelSend: (id, draftId) => invoke("cancel_send", { id, draftId }),
  listOutbox: () => invoke("list_outbox"),
  sendNow: (id, filing) => invoke("send_now", { id, filing }),
  saveDraft: (id, accountId, content, messageId) => change("save_draft", { id, accountId, content, messageId }),
  unsubscribe: (id) => invoke("unsubscribe", { id }),
  listDrafts: () => invoke("list_drafts"),
  deleteDraft: (id, mode) => change("delete_draft", { id, mode }),
  suggestContacts: (typed) => invoke("suggest_contacts", { typed }),
  // File dialogs are shown by the engine, which then accepts only what the user chose there.
  pickFiles: () => invoke("pick_attachments"),
  openPickedFile: (path) => invoke("open_picked_file", { path }),
  saveAttachment: (id, index, name) => invoke("save_attachment", { id, index, name }),
  openAttachment: (id, index, name) => invoke("open_attachment", { id, index, name }),
  saveMessage: (id, name) => invoke("save_message", { id, name }),
  messageSource: (id) => invoke("message_source", { id }),

  listSignatures: () => invoke("list_signatures"),
  saveSignature: (signature) => change("save_signature", { signature }),
  deleteSignature: (id) => change("delete_signature", { id }),
  signatureDefaults: () => invoke("signature_defaults"),
  setSignatureDefaults: (defaults) => change("set_signature_defaults", { defaults }),
  listTemplates: () => invoke("list_templates"),
  saveTemplate: (template) => change("save_template", { template }),
  deleteTemplate: (id) => change("delete_template", { id }),
  setFollowUp: (id, at) => change("set_follow_up", { id, at }),
  followUpOf: (id) => invoke("follow_up_of", { id }),
  followUpsWaiting: () => invoke("follow_ups_waiting"),
  setDeadline: (ids, at) => change("set_deadline", { ids, at }),
  listDeadlines: () => invoke("list_deadlines"),
  messageKinds: (ids) => invoke("message_kinds", { ids }),
  listSenderIds: (folderId, focused, only, sender) => invoke("list_message_ids", { folderId, focused, only, sender }),
  setScreening: (on) => change("set_screening", { on }),
  allowSender: (address) => change("allow_sender", { address }),
  screenedSenders: () => invoke("screened_senders"),
  sendToPreview: (messageId, includeText) => invoke("send_to_preview", { messageId, includeText }),
  sendTo: (messageId, url, includeText, shown) => invoke("send_to", { messageId, url, includeText, shown }),

  listRules: () => invoke("list_rules"),
  saveRule: (rule) => change("save_rule", { rule }),
  deleteRule: (id) => change("delete_rule", { id }),

  updateStatus: () => invoke("update_status"),
  checkUpdate: () => invoke("check_update"),
  downloadUpdate: async (version, progress) => {
    const off = await listen<number>("update-progress", (e) => progress(e.payload));
    try {
      await invoke("download_update", { version });
    } finally {
      off();
    }
  },
  installUpdate: (version) => change("install_update", { version }),
  onUpdate: (listener) => subscribe("update-available", listener),
  onNoticeOpened: (listener) => subscribe("notice-opened", listener),
  markReady: () => invoke("mark_ready"),
  getSetting: (key) => invoke("get_setting", { key }),
  setSetting: (key, value) => change("set_setting", { key, value }),

  aiStatus: () => invoke("ai_status"),
  aiSetKey: (key) => invoke("ai_set_key", { key }),
  aiProviderHasKey: (id) => invoke("ai_provider_has_key", { id }),
  aiSetProviderKey: (id, key) => invoke("ai_set_provider_key", { id, key }),
  aiSwitchKey: (from, to) => invoke("ai_switch_key", { from, to }),
  aiTest: () => invoke("ai_test"),
  aiPaused: () => invoke("ai_paused"),
  aiAsk: (question, messageId, earlier, token, hear, resume, persist = false) => hearing(token, hear, () => invoke("ai_ask", { question, messageId, earlier, token, resume: resume ?? null, persist })),
  aiScanDecide: (token, number, approve) => invoke("ai_scan_decide", { token, number, approve }),
  aiAllow: (token, upTo) => invoke("ai_allow", { token, upTo: upTo ?? null }),
  aiPreview: (request) => invoke("ai_preview", { request }),
  aiRun: (request, edited, token, hear) => {
    const run = () => invoke<AiAnswer>("ai_run", { request, edited: edited ?? null, token: token ?? null });
    return token && hear ? hearing(token, hear, run) : run();
  },
  aiStop: (token) => invoke("ai_stop", { token }),
  aiSummary: (messageId) => invoke("ai_summary", { messageId }),
  aiSuggestion: (messageId) => invoke("ai_suggestion", { messageId }),
  discardAiSuggestion: (messageId) => invoke("discard_ai_suggestion", { messageId }),
  onSuggestionsProgress: (listener) => subscribe("suggestions-progress", listener),
  aiRequests: (limit) => invoke("ai_requests", { limit }),
  aiRequest: (id) => invoke("ai_request", { id }),
  setContactNotes: (address, notes) => change("set_contact_notes", { address, notes }),
  contactsWithNotes: () => invoke("contacts_with_notes"),
  aiPendingNotes: () => invoke("ai_pending_notes"),
  aiKeepNote: (about, note) => change("ai_keep_note", { about, note }),
  aiDismissNote: (about, note) => change("ai_dismiss_note", { about, note }),
  aiUndoMemory: () => change("ai_undo_memory"),

  filesProgress: () => invoke("files_progress"),
  onFilesProgress: (listener) => subscribe("files-progress", listener),
  attachmentPage: (id, index, page, width) => invoke("attachment_page", { id, index, page, width }),
  attachmentText: (id, index) => invoke("attachment_text", { id, index }),
  closeAttachment: (id, index) => invoke("close_attachment", { id, index }),

  openLink: (url) => invoke("open_link", { url }),
  onSaving: queue.onSaving,
  onChanged: (listener) => subscribe("mail-changed", listener),
  onProgress: (listener) => subscribe("sync-progress", listener),
  onSendFailed: (listener) => subscribe("send-failed", listener),
  onOutboxChanged: (listener) => subscribe("outbox-changed", listener),
  onSentCopyFailed: (listener) => subscribe("sent-copy-failed", listener),
};
