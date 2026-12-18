// The interface to the mail engine: the only door the interface has to it.
// Backend is the sum of small interfaces, so a slice depends only on the part it uses.
import type { ChangesApi } from "./changes";
import type { FilesApi } from "./files";
import type {
  Account,
  AccountUpdate,
  AiAnswer,
  AiEarlier, AiPaused,
  AiPreview,
  AiRequestInput,
  AiRequests,
  AiSent,
  AiStatus,
  ContactNotes,
  AiRemembered,
  Contact,
  Flags,
  Folder,
  Label,
  LocalDraft,
  MessageDetail,
  MessageSummary,
  MoveTarget,
  NewAccount,
  Outgoing,
  OutboxItem,
  Progress,
  Rule,
  SavedSignature,
  SearchFilters,
  SendFailed,
  SignatureDefaults,
  Provider,
} from "../types";
import type { AppInfo, ListSort, ListSortBy, Pop3Settings, ServerCertificate, ServerSettings, SignedInAccount, UpdateAvailable } from "./generated";
import type { CalendarApi } from "./calendarApi";
import type { AiHear } from "./hear";
export type { AppInfo, ListSort, ListSortBy, UpdateAvailable };
/** Narrows a list: unread, flagged, sent to me, or with files. */
export type ListOnly = "unread" | "flagged" | "to_me" | "files" | "priority" | "your_move";

/** Folder ids of the unified views across accounts (engine: db.rs). */
export const UNIFIED = { inbox: -1, flagged: -2, snoozed: -3, sent: -4, drafts: -5, archive: -6, trash: -7, priority: -9, followUp: -10, due: -11, screener: -12, newsletters: -14, notices: -15 } as const;

export type Unsubscribe = () => void;

/** Reading, moving and flagging mail. */
export interface MailApi {

  listFolders(): Promise<Folder[]>;
  setFavorite(folderId: number, favorite: boolean): Promise<void>;
  /** Marks every message of a folder as read; -1 means the inboxes of all accounts. */
  markFolderRead(folderId: number): Promise<void>;
  patchLabel?(id: number, label: string, add: boolean): Promise<string[] | null>;
  listMessages(folderId: number, focused: boolean | null, limit: number, offset: number, only: ListOnly | null, sort?: ListSort, by?: ListSortBy, peek?: boolean): Promise<MessageSummary[] & { revision?: number }>;
  /** Every message id of a folder under a filter, beyond the loaded page ("Select all"). */
  listMessageIds(folderId: number, focused: boolean | null, only: ListOnly | null): Promise<number[]>;
  listPinned(folderId: number, focused: boolean | null, only?: ListOnly | null): Promise<MessageSummary[]>;
  search(query: string, filters: SearchFilters, offset?: number): Promise<MessageSummary[] & { revision?: number }>;
  /** Searches message text on the mail servers and downloads matches. Returns how many were fetched. */
  searchServer(query: string, accountId: number | null): Promise<number>;
  /** Fetches the body from the server the first time. */
  getMessage(id: number): Promise<MessageDetail>;
  /** Other messages of the same conversation, oldest first. */
  threadMessages(id: number): Promise<MessageSummary[]>;

  setFlags(id: number, flags: Flags): Promise<void>;
  /** Read or flagged on several messages at once (pinning is per message). */
  setFlagsMany(ids: number[], flags: Omit<Flags, "pinned">): Promise<void>;
  /** Returns ids that `undoMoves` accepts for a few seconds. */
  moveMessages(ids: number[], target: MoveTarget): Promise<number[]>;
  messageMetadata(ids: number[], sender?: number): Promise<[number,number,boolean,string[]][]>;
  deleteMessages(ids: number[], targets?: [number,number,boolean][]): Promise<number[]>;
  undoMoves(ops: number[]): Promise<number>;
  /** Current IDs for a sender in the same folder, without changing mail. */
  sweep(id: number): Promise<number[]>;
  setCategories(id: number, categories: string[]): Promise<void>;
  /** Labels: those created, then any a message carries. */
  listLabels(): Promise<Label[]>;
  createLabel(name: string, colour: Label["colour"]): Promise<Label>;
  renameLabel(from: string, to: string): Promise<void>;
  setLabelColour(name: string, colour: Label["colour"]): Promise<void>;
  snooze(id: number, until: number | null): Promise<void>;
  /**
   * Blocks the sender of a message, or everyone at their domain: their inbox mail
   * moves to Junk now and as it arrives. Returns undo ids for the moves.
   */
  blockSender(id: number, wholeDomain: boolean): Promise<number[]>;
  /** Always show this sender in Focused (or Other). */
  setSenderFocus(id: number, focused: boolean): Promise<void>;
  /**
   * Asks a mailing's sender to stop: "posted" (request sent directly),
   * "mailed" (an unsubscribe message was queued) or "opened" (their web page was opened).
   */
  unsubscribe(id: number): Promise<"posted" | "mailed" | "opened">;
  /** Asks where to save, then writes the attachment. False when the user cancelled. */
  saveAttachment(id: number, index: number, name: string): Promise<boolean>;
  /** Opens the attachment in the program this computer uses for its type. */
  openAttachment(id: number, index: number, name: string): Promise<void>;
  saveMessage(id: number, name: string): Promise<boolean>;
  /** The complete message as it arrived, headers included. */
  messageSource(id: number): Promise<string>;
}

/** Mail accounts and their sync. */
export interface AccountApi {

  listAccounts(): Promise<Account[]>;
  addAccount(account: NewAccount): Promise<Account>;
  /** The certificate a server presents when it is not publicly trusted (self-signed or the
   * user's own), for the user to accept; null when it is publicly trusted. */
  serverCertificate(server: ServerSettings, outgoing: boolean): Promise<ServerCertificate | null>;
  /** Change an account's name, password, ports or outgoing server. Its address and mail stay. */
  updateAccount(id: number, account: AccountUpdate): Promise<Account>;
  /** Try one account again now, after a failed sync. */
  retryAccount(id: number): Promise<void>;
  /** A POP3 account's incoming server and its delete-on-server choice; null for other accounts. */
  pop3Settings(id: number): Promise<Pop3Settings | null>;
  /** Whether a POP3 message put in Trash here is also deleted on the server. */
  setDeleteFromServer(id: number, on: boolean): Promise<void>;
  /** Opens the system browser to sign in with Google or Microsoft, then adds the account. */
  /** A new account passes no address or name: both come from the provider's sign-in. A reconnect passes its own. */
  oauthSignIn(provider: Provider, address: string | null, displayName: string | null, requestId: string, reconnectId?: number): Promise<SignedInAccount>;
  /** Cancel this dialog's pending browser sign-in before an account is saved. */
  oauthCancelSignIn(requestId: string): Promise<void>;
  /** The providers whose browser sign-in works now: a client ID is built in or entered in Settings. */
  signInProviders(): Promise<Provider[]>;
  removeAccount(id: number): Promise<void>;
  /** Put the accounts in this order, given as their ids. */
  reorderAccounts(ids: number[]): Promise<void>;
  /** What the app calls the account; a blank name goes back to its provider or address. */
  renameAccount(id: number, name: string): Promise<void>;
  /** The name recipients see on mail sent from the account. */
  setSenderName(id: number, name: string): Promise<void>;
  syncNow(): Promise<void>;
}

/** Writing and sending: drafts, the outbox, signatures, contacts, files. */
export interface ComposeApi {

  /** Queues a message; returns its outbox id. */
  sendMessage(message: Outgoing & { editable?: string }, followUpAt?: number | null): Promise<number | [number, number]>;
  /** Takes a queued message back. False when it has already been sent. */
  cancelSend(id: number, draftId?: number): Promise<boolean | string>;
  /** What waits in the outbox: queued, sending, or failed with the reason. */
  listOutbox(): Promise<OutboxItem[]>;
  /** Send a queued or failed message now. False when it has already left. */
  sendNow(id: number, filing?: boolean): Promise<boolean>;
  /** Saves a draft on this computer; `id` is null for a new one. Returns its id. */
  saveDraft(id: number | null, accountId: number, content: string, messageId: string | null): Promise<number>;
  listDrafts(): Promise<LocalDraft[]>;
  deleteDraft(id: number, mode?: "discard" | "expire"): Promise<void>;
  suggestContacts(typed: string): Promise<Contact[]>;
  /** Lets the user choose files to attach; returns their paths. */
  pickFiles(): Promise<string[]>;
  /** Opens a file attached to a message being written, in the program for its type. */
  openPickedFile(path: string): Promise<void>;

  listSignatures(): Promise<SavedSignature[]>;
  saveSignature(signature: SavedSignature): Promise<number>;
  deleteSignature(id: number): Promise<void>;
  signatureDefaults(): Promise<SignatureDefaults[]>;
  setSignatureDefaults(defaults: SignatureDefaults): Promise<void>;
}

/** Settings and rules. */
export interface SettingsApi {

  listRules(): Promise<Rule[]>;
  saveRule(rule: Rule): Promise<number>;
  deleteRule(id: number): Promise<void>;
  getSetting(key: string): Promise<string | null>;
  setSetting(key: string, value: string): Promise<void>;
}

export type { AiHear } from "./hear";

/** AI: the connection, requests and the memory. */
export interface AiApi {
  /** Whether a model server is entered, and whether its key is saved. */
  aiStatus(): Promise<AiStatus>;
  /** Keeps the model server's key in the system keyring; an empty key removes it. */
  aiSetKey(key: string): Promise<void>;
  /** Whether a saved provider that is not in use has a key in the keyring. */
  aiProviderHasKey(id: string): Promise<boolean>;
  /** Keeps the key of a saved provider that is not in use; an empty key removes it. */
  aiSetProviderKey(id: string, key: string): Promise<void>;
  /** Puts the key in use away under `from` and takes the key of `to` into use. */
  aiSwitchKey(from: string, to: string): Promise<void>;
  /** Sends one short question that holds no mail, to check the server, the key and the model. */
  aiTest(): Promise<string>;
  /** Answers a question from the mail, all of it or one message's conversation. With requests reviewed, each waits for `aiAllow`. */
  aiAsk(question: string, messageId: number | null, earlier: AiEarlier[], token: string, hear: AiHear, resume?: string, persist?: boolean): Promise<AiAnswer>;
  aiPaused(): Promise<AiPaused[]>;
  aiScanDecide(token: string, number: number, approve: boolean): Promise<void>;
  aiAllow(token: string, upTo?: number): Promise<void>;
  /** What a request would send. Sends nothing. */
  aiPreview(request: AiRequestInput): Promise<AiPreview>;
  /** Sends a request to the model and lists it. `edited` is the text as changed in the preview. Only a reply that looks facts up tells `hear`. */
  aiRun(request: AiRequestInput, edited?: string, token?: string, hear?: AiHear): Promise<AiAnswer>;
  /** Ends the request with this token, if it still runs; it then rejects with "Stopped.". */
  aiStop(token: string): Promise<void>;
  /** The summary already made for a message, if any. */
  aiSummary(messageId: number): Promise<AiAnswer | null>;
  aiRequests(limit: number): Promise<AiRequests>;
  /** One request with the text that was sent; null once it is older than 30 days. */
  aiRequest(id: number): Promise<AiSent | null>;
  /** Replaces the notes on an address; with none, the address is forgotten. */
  setContactNotes(address: string, notes: string[]): Promise<void>;
  /** Every address the user wrote notes on. */
  contactsWithNotes(): Promise<ContactNotes[]>;
  /** notes the model proposed, waiting for Keep or Dismiss; not in any request until kept. */
  aiPendingNotes(): Promise<AiRemembered[]>;
  aiKeepNote(about: string, note: string): Promise<void>;
  aiDismissNote(about: string, note: string): Promise<void>;
  /** Put back one person's notes as they were before the last change. False when there is nothing to undo. */
  aiUndoMemory(): Promise<boolean>;
}

/** The app itself: version, updates, links and engine events. */
export interface SystemApi {
  /** The window: the header is its title bar on Windows and Linux. */
  windowAction(action: "minimise" | "maximise" | "close"): Promise<void>;
  /** True in the desktop app; false for the sample-mail browser preview. */
  real: boolean;
  appInfo(): Promise<AppInfo | null>;
  /** The newer version found by the last check, if any. */
  updateStatus(): Promise<UpdateAvailable | null>;
  /** Checks now; null when this version is the newest. */
  checkUpdate(): Promise<UpdateAvailable | null>;
  downloadUpdate(version: string, progress: (percent: number) => void): Promise<void>;
  installUpdate(version: string): Promise<void>;
  onUpdate(listener: (update: UpdateAvailable | null) => void): Unsubscribe;
  /** Tells the engine the first message list is on screen (used only for start-up timing). */
  markReady(): Promise<void>;
  /** A new-mail notification was clicked: the message it was about. */ onNoticeOpened(listener: (id: number) => void): Unsubscribe;
  openLink(url: string): Promise<void>;
  /** Folders or messages of an account changed. */
  onChanged(listener: (accountId: number) => void): Unsubscribe;
  onProgress(listener: (progress: Progress) => void): Unsubscribe;
  onSendFailed(listener: (failure: SendFailed) => void): Unsubscribe;
  /** A message left the outbox, or was put back in it. */
  onOutboxChanged(listener: (id: number) => void): Unsubscribe;
  /** A message went out, but its copy could not be saved in the Sent folder. */
  onSentCopyFailed(listener: (failure: SendFailed) => void): Unsubscribe;
}

/** Everything the interface asks of the mail engine. */
export interface Backend extends MailApi, AccountApi, ComposeApi, SettingsApi, AiApi, FilesApi, ChangesApi, SystemApi, CalendarApi {}
