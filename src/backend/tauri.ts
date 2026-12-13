// The desktop app's backend: each method is one engine command. The only file that calls invoke.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Backend, Unsubscribe } from "./api";
import { changeQueue } from "./changes";

/** True inside the desktop app; false in a plain browser, where the sample backend is used. */
export const inTauri = isTauri();

function subscribe<T>(event: string, listener: (payload: T) => void): Unsubscribe {
  const pending = listen<T>(event, (e) => listener(e.payload));
  return () => void pending.then((off) => off());
}

const queue = changeQueue();

/** A command that changes what is stored. */
const change = <T>(command: string, args?: Record<string, unknown>): Promise<T> => queue.change(() => invoke<T>(command, args));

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
  oauthSignIn: (provider, address, displayName, requestId) => invoke("oauth_sign_in", { provider, address, displayName, requestId }),
  oauthCancelSignIn: (requestId) => invoke("oauth_cancel_sign_in", { requestId }),
  signInProviders: () => invoke("sign_in_providers"),
  removeAccount: (id) => invoke("remove_account", { id }),
  reorderAccounts: (ids) => change("reorder_accounts", { ids }),
  renameAccount: (id, name) => change("rename_account", { id, name }),
  setSenderName: (id, name) => change("set_sender_name", { id, name }),
  syncNow: () => invoke("sync_now"),

  listFolders: () => invoke("list_folders"),
  setFavorite: (folderId, favorite) => change("set_favorite", { folderId, favorite }),
  markFolderRead: (folderId) => change("mark_folder_read", { folderId }),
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
    change("move_messages", { ids, folderId: "folderId" in target ? target.folderId : null, role: "role" in target ? target.role : null }),
  deleteMessages: (ids) => change("delete_messages", { ids }),
  undoMoves: (ops) => change("undo_moves", { ops }),
  sweep: (id) => change("sweep", { id }),
  setCategories: (id, categories) => change("set_categories", { id, categories }),
  listLabels: () => invoke("list_labels"),
  createLabel: (name, colour) => change("create_label", { name, colour }),
  renameLabel: (from, to) => change("rename_label", { from, to }),
  setLabelColour: (name, colour) => change("set_label_colour", { name, colour }),
  snooze: (id, until) => change("snooze", { id, until }),
  blockSender: (id, wholeDomain) => change("block_sender", { id, wholeDomain }),
  setSenderFocus: (id, focused) => change("set_sender_focus", { id, focused }),

  sendMessage: (draft) => invoke("send_message", { draft }),
  cancelSend: (id) => invoke("cancel_send", { id }),
  listOutbox: () => invoke("list_outbox"),
  sendNow: (id) => invoke("send_now", { id }),
  saveDraft: (id, accountId, content, messageId) => change("save_draft", { id, accountId, content, messageId }),
  unsubscribe: (id) => invoke("unsubscribe", { id }),
  listDrafts: () => invoke("list_drafts"),
  deleteDraft: (id) => change("delete_draft", { id }),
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

  listRules: () => invoke("list_rules"),
  saveRule: (rule) => change("save_rule", { rule }),
  deleteRule: (id) => change("delete_rule", { id }),

  updateStatus: () => invoke("update_status"),
  checkUpdate: () => invoke("check_update"),
  installUpdate: () => invoke("install_update"),
  onUpdate: (listener) => subscribe("update-available", listener),
  markReady: () => invoke("mark_ready"),
  getSetting: (key) => invoke("get_setting", { key }),
  setSetting: (key, value) => change("set_setting", { key, value }),

  aiStatus: () => invoke("ai_status"),
  aiSetKey: (key) => invoke("ai_set_key", { key }),
  aiTest: () => invoke("ai_test"),
  aiAsk: async (question, messageId, earlier, token, hear) => {
    const mine = <T extends { token: string }>(told: (payload: T) => void) => (e: { payload: T }) => e.payload.token === token && told(e.payload);
    // Both listen before the question goes: one that missed a review would wait for ever.
    const off = await Promise.all([listen("ai-step", mine(hear.step)), listen("ai-review", mine(hear.review))]);
    try {
      return await invoke("ai_ask", { question, messageId, earlier, token });
    } finally {
      off.forEach((stop) => stop());
    }
  },
  aiAllow: (token, upTo) => invoke("ai_allow", { token, upTo: upTo ?? null }),
  aiPreview: (request) => invoke("ai_preview", { request }),
  aiRun: (request, edited, token) => invoke("ai_run", { request, edited: edited ?? null, token: token ?? null }),
  aiStop: (token) => invoke("ai_stop", { token }),
  aiSummary: (messageId) => invoke("ai_summary", { messageId }),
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
  meaningStatus: () => invoke("meaning_status"),
  meaningModels: () => invoke("meaning_models"),
  meaningServer: () => invoke("meaning_server"),
  meaningTestServer: ({ address, model }, key) => invoke("meaning_test_server", { address, model, key }),
  meaningServerEstimate: () => invoke("meaning_server_estimate"),
  meaningChoose: (choice) => invoke("meaning_choose", { choice }),
  meaningOn: () => invoke("meaning_on"),
  meaningOff: () => invoke("meaning_off"),
  meaningReset: () => invoke("meaning_reset"),
  meaningRemove: () => invoke("meaning_remove"),
  meaningCancelDownload: () => invoke("meaning_cancel_download"),
  meaningFilesAgreed: () => invoke("meaning_files_agreed"),
  onMeaningProgress: (listener) => subscribe("meaning-progress", listener),

  openLink: (url) => invoke("open_link", { url }),
  onSaving: queue.onSaving,
  onChanged: (listener) => subscribe("mail-changed", listener),
  onProgress: (listener) => subscribe("sync-progress", listener),
  onSendFailed: (listener) => subscribe("send-failed", listener),
  onOutboxChanged: (listener) => subscribe("outbox-changed", listener),
  onSentCopyFailed: (listener) => subscribe("sent-copy-failed", listener),
};
