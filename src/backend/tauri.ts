// The desktop app's backend: each method is one engine command. The only file that calls invoke.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Backend, Unsubscribe } from "./api";

/** True inside the desktop app; false in a plain browser, where the sample backend is used. */
export const inTauri = isTauri();

function subscribe<T>(event: string, listener: (payload: T) => void): Unsubscribe {
  const pending = listen<T>(event, (e) => listener(e.payload));
  return () => void pending.then((off) => off());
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
  setDeleteFromServer: (id, on) => invoke("set_delete_from_server", { id, on }),
  oauthSignIn: (provider, address, displayName, requestId) => invoke("oauth_sign_in", { provider, address, displayName, requestId }),
  oauthCancelSignIn: (requestId) => invoke("oauth_cancel_sign_in", { requestId }),
  signInProviders: () => invoke("sign_in_providers"),
  removeAccount: (id) => invoke("remove_account", { id }),
  reorderAccounts: (ids) => invoke("reorder_accounts", { ids }),
  renameAccount: (id, name) => invoke("rename_account", { id, name }),
  setSenderName: (id, name) => invoke("set_sender_name", { id, name }),
  syncNow: () => invoke("sync_now"),

  listFolders: () => invoke("list_folders"),
  setFavorite: (folderId, favorite) => invoke("set_favorite", { folderId, favorite }),
  listCalendars: () => invoke("list_calendars"),
  listEvents: (fromUtc, toUtc) => invoke("list_events", { fromUtc, toUtc }),
  setCalendarShown: (calendarId, shown) => invoke("set_calendar_shown", { calendarId, shown }),
  getEvent: (eventId) => invoke("get_event", { eventId }),
  respondToEvent: (eventId, response) => invoke("respond_to_event", { eventId, response }),
  createEvent: (draft) => invoke("create_event", { draft }),
  updateEvent: (eventId, draft, scope) => invoke("update_event", { eventId, draft, scope }),
  deleteEvent: (eventId, scope) => invoke("delete_event", { eventId, scope }),
  calendarStatus: () => invoke("calendar_status"),
  connectCalendar: (accountId, server, requestId) => invoke("connect_calendar", { accountId, server, requestId }),
  disconnectCalendar: (accountId) => invoke("disconnect_calendar", { accountId }),
  refreshCalendars: (accountId) => invoke("refresh_calendars", { accountId }),
  setCalendarReminders: (accountId, on) => invoke("set_calendar_reminders", { accountId, on }),
  onCalendarChanged: (listener) => subscribe("calendar-changed", listener),
  onCalendarStatus: (listener) => subscribe("calendar-status", listener),
  markFolderRead: (folderId) => invoke("mark_folder_read", { folderId }),
  listMessages: (folderId, focused, limit, offset, only, sort, by) => invoke("list_messages", { folderId, focused, limit, offset, only, sort: sort ?? null, by: by ?? null }),
  listMessageIds: (folderId, focused, only) => invoke("list_message_ids", { folderId, focused, only }),
  listPinned: (folderId, focused) => invoke("list_pinned", { folderId, focused }),
  search: (query, filters) => invoke("search_messages", { query, filters }),
  searchServer: (query, accountId) => invoke("search_server", { query, accountId }),
  getMessage: (id) => invoke("get_message", { id }),
  threadMessages: (id) => invoke("thread_messages", { id }),

  setFlags: (id, flags) => invoke("set_flags", { id, unread: flags.unread ?? null, flagged: flags.flagged ?? null, pinned: flags.pinned ?? null }),
  setFlagsMany: (ids, flags) => invoke("set_flags_many", { ids, unread: flags.unread ?? null, flagged: flags.flagged ?? null }),
  moveMessages: (ids, target) =>
    invoke("move_messages", { ids, folderId: "folderId" in target ? target.folderId : null, role: "role" in target ? target.role : null }),
  deleteMessages: (ids) => invoke("delete_messages", { ids }),
  undoMoves: (ops) => invoke("undo_moves", { ops }),
  sweep: (id) => invoke("sweep", { id }),
  setCategories: (id, categories) => invoke("set_categories", { id, categories }),
  listLabels: () => invoke("list_labels"),
  createLabel: (name, colour) => invoke("create_label", { name, colour }),
  renameLabel: (from, to) => invoke("rename_label", { from, to }),
  setLabelColour: (name, colour) => invoke("set_label_colour", { name, colour }),
  snooze: (id, until) => invoke("snooze", { id, until }),
  blockSender: (id, wholeDomain) => invoke("block_sender", { id, wholeDomain }),
  setSenderFocus: (id, focused) => invoke("set_sender_focus", { id, focused }),

  sendMessage: (draft) => invoke("send_message", { draft }),
  cancelSend: (id) => invoke("cancel_send", { id }),
  listOutbox: () => invoke("list_outbox"),
  sendNow: (id) => invoke("send_now", { id }),
  saveDraft: (id, accountId, content, messageId) => invoke("save_draft", { id, accountId, content, messageId }),
  unsubscribe: (id) => invoke("unsubscribe", { id }),
  listDrafts: () => invoke("list_drafts"),
  deleteDraft: (id) => invoke("delete_draft", { id }),
  suggestContacts: (typed) => invoke("suggest_contacts", { typed }),
  // File dialogs are shown by the engine, which then accepts only what the user chose there.
  pickFiles: () => invoke("pick_attachments"),
  openPickedFile: (path) => invoke("open_picked_file", { path }),
  saveAttachment: (id, index, name) => invoke("save_attachment", { id, index, name }),
  openAttachment: (id, index, name) => invoke("open_attachment", { id, index, name }),
  saveMessage: (id, name) => invoke("save_message", { id, name }),
  messageSource: (id) => invoke("message_source", { id }),

  listSignatures: () => invoke("list_signatures"),
  saveSignature: (signature) => invoke("save_signature", { signature }),
  deleteSignature: (id) => invoke("delete_signature", { id }),
  signatureDefaults: () => invoke("signature_defaults"),
  setSignatureDefaults: (defaults) => invoke("set_signature_defaults", { defaults }),

  listRules: () => invoke("list_rules"),
  saveRule: (rule) => invoke("save_rule", { rule }),
  deleteRule: (id) => invoke("delete_rule", { id }),

  updateStatus: () => invoke("update_status"),
  checkUpdate: () => invoke("check_update"),
  installUpdate: () => invoke("install_update"),
  onUpdate: (listener) => subscribe("update-available", listener),
  markReady: () => invoke("mark_ready"),
  getSetting: (key) => invoke("get_setting", { key }),
  setSetting: (key, value) => invoke("set_setting", { key, value }),

  aiStatus: () => invoke("ai_status"),
  aiSetKey: (key) => invoke("ai_set_key", { key }),
  aiTest: () => invoke("ai_test"),
  aiPlan: (question) => invoke("ai_plan", { question }),
  aiPreview: (request) => invoke("ai_preview", { request }),
  aiRun: (request, edited) => invoke("ai_run", { request, edited: edited ?? null }),
  aiSummary: (messageId) => invoke("ai_summary", { messageId }),
  aiRequests: (limit) => invoke("ai_requests", { limit }),
  aiRequest: (id) => invoke("ai_request", { id }),
  setContactNotes: (address, notes) => invoke("set_contact_notes", { address, notes }),
  contactsWithNotes: () => invoke("contacts_with_notes"),
  aiPendingNotes: () => invoke("ai_pending_notes"),
  aiKeepNote: (about, note) => invoke("ai_keep_note", { about, note }),
  aiDismissNote: (about, note) => invoke("ai_dismiss_note", { about, note }),
  aiUndoMemory: () => invoke("ai_undo_memory"),

  openLink: (url) => invoke("open_link", { url }),
  onChanged: (listener) => subscribe("mail-changed", listener),
  onProgress: (listener) => subscribe("sync-progress", listener),
  onSendFailed: (listener) => subscribe("send-failed", listener),
  onOutboxChanged: (listener) => subscribe("outbox-changed", listener),
  onSentCopyFailed: (listener) => subscribe("sent-copy-failed", listener),
};
