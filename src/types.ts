// Types that cross the command boundary are generated from the engine (src/backend/generated.ts,
// written by `pnpm gen:types`). They are re-exported here, with the few shapes of the interface's own.
export type { AppInfo, ListSort, ListSortBy } from "./backend/api";
export type { Account, AccountUpdate, AiAnswer, AiRemembered, AiCheck, AiFound, AiHidden, AiPreview, AiProgress, AiReadAll, AiRequest, AiRequests, AiRow, AiSent, AiSource, AiStatus, AiTotal, Attachment, Contact, ContactNotes, FilesProgress, Folder, Label, LocalDraft, MatchedFile, MeaningChoice, MeaningEstimate, MeaningModel, MeaningSavedServer, MeaningStatus, MeaningTested, MessageDetail, MessageSummary, NeverSend, NewAccount, OutboxItem, Outgoing, Pop3Settings, Progress, Provider, Rule, SavedSignature, SearchFilters, SearchPlan, Security, SendFailed, ServerCertificate, ServerSettings, SignatureDefaults } from "./backend/generated";
import type { MeaningChoice, MeaningSavedServer, SearchPlan } from "./backend/generated";

/** Shapes shared with the Rust core (src-tauri/src/model.rs). */

export type FolderRole = "inbox" | "drafts" | "sent" | "trash" | "junk" | "archive" | "custom";





export type DateFilter = "any" | "past-year" | "older-1y" | "older-2y" | "custom";






/** A message being written. */
export interface Draft {
  /** Set once the draft has been saved on this computer. */
  id?: number;
  /** Message-ID of the draft on the server that this one continues and replaces. */
  messageId?: string | null;
  accountId: number;
  to: string;
  cc: string;
  bcc: string;
  subject: string;
  /** What the user typed, as HTML. */
  html: string;
  /** Set on the copy kept while the message waits in the outbox: Edit brings it back. */
  outboxId?: number;
  /** The quoted original for replies and forwards, as HTML. */
  quote: string;
  /** The line over the quote: "On 10 Dec 2026 at 10:24, Lena Meyer wrote:". */
  quoteFrom?: string;
  inReplyTo: string | null;
  references: string | null;
  /**
   * When replying: the message answered. Finds the draft again when that message has no Message-ID.
   * The id is the one on this computer, which a later message can get once this one is deleted,
   * so the date and the sender are kept to tell them apart.
   */
  replyTo?: { id: number; date: number; from: string };
  /** Paths of files to attach. */
  attachments: string[];
  /** True for replies and forwards, which may use a different default signature. */
  isReply: boolean;
  /** The signature chosen for this draft (null: none). Unset: the account's default. */
  signatureId?: number | null;
  /** When forwarding: the original message and which of its attachments go along. */
  forwarded?: { messageId: number; items: { index: number; name: string; size: number }[] };
}


/** A saved draft, ready to open in the composer. */
export type StoredDraft = Draft & { id: number; updatedAt: number };








/** Where to move messages: a folder, or a role such as "archive". */
export type MoveTarget = { folderId: number } | { role: "archive" | "trash" | "junk" | "inbox" };


export interface Flags {
  unread?: boolean;
  flagged?: boolean;
  pinned?: boolean;
}


/** What is asked of a model. The engine builds the text that is sent. */
export type AiRequestInput =
  | { kind: "summary"; messageId: number; warned: boolean; /** "Use AI anyway" was chosen for this message. */ allowed?: boolean }
  | { kind: "reply"; messageId: number; note: string; warned: boolean; allowed?: boolean; signed: boolean }
  | { kind: "draft"; accountId: number; to: string; note: string; signed: boolean }
  | { kind: "rewrite"; text: string; instruction: string; /** The whole mail being written. */ context?: string; /** The message a reply answers, whose conversation goes along. */ messageId?: number; warned?: boolean; allowed?: boolean }
  | { kind: "ask"; question: string; plan?: SearchPlan };

/** The server that is asked instead of a model on this computer. */
export type MeaningServer = Omit<MeaningSavedServer, "hasKey">;
/** A choice that waits for the user's agreement. A null key means the saved one. */
export type MeaningProposal =
  | Extract<MeaningChoice, { kind: "local" }>
  | Omit<Extract<MeaningChoice, { kind: "server" }>, "agreed">;
