// The shape of the one store, assembled from its slices.
import type { StateCreator } from "zustand";
import type { AccountsSlice } from "./accounts";
import type { AiSlice } from "./ai";
import type { ComposeSlice } from "./compose";
import type { OutboxSlice } from "./outbox";
import type { AssistantSlice } from "./assistant";
import type { ReadAllSlice } from "./readAll";
import type { RewriteSlice } from "./rewrite";
import type { AiConnectionSlice } from "./aiConnection";
import type { FilesSlice } from "./files";
import type { MeaningSlice } from "./meaning";
import type { MemorySlice } from "./memory";
import type { SetupSlice } from "./setup";
import type { MailActions } from "./mailActions";
import type { MailSlice } from "./mail";
import type { SearchSlice } from "./search";
import type { SelectionSlice } from "./selection";
import type { SettingsSlice } from "./settings";
import type { UiSlice } from "./ui";
import type { WorkSlice } from "./work";

export type AppState = AccountsSlice & MailSlice & MailActions & SelectionSlice & ComposeSlice & OutboxSlice & AssistantSlice & ReadAllSlice & RewriteSlice & AiConnectionSlice & FilesSlice & MeaningSlice & MemorySlice & SetupSlice & SearchSlice & AiSlice & SettingsSlice & UiSlice & WorkSlice;

/** One slice: its own state and actions, with the whole store to call other slices' actions. */
export type Slice<T> = StateCreator<AppState, [], [], T>;

export type Tab = "focused" | "other";
/** Narrows a folder's list: unread, flagged, sent to me, or with files. */
export type Only = "all" | "unread" | "flagged" | "to_me" | "files";
export type SettingsPage = "accounts" | "signatures" | "mail" | "sync" | "appearance" | "privacy" | "ai" | "rules" | "notifications" | "startup" | "about" | "sponsor";

export interface Toast {
  id: number;
  text: string;
  /** Optional button, such as Undo. */
  action?: { label: string; run: () => void };
  /** When set (milliseconds), the text is a countdown to this moment: "Sending in 7 seconds". */
  sendsAt?: number;
}

export const plural = (n: number, one: string) => (n === 1 ? `1 ${one}` : `${n} ${one}s`);
export const nowSeconds = () => Math.floor(Date.now() / 1000);
