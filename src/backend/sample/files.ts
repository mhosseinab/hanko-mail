// The text of attached files in the sample backend: what a search finds in it, and how far its reading is.
import type { AiSource, FilesProgress, MatchedFile, MessageDetail } from "../../types";
import type { FilesApi } from "../files";
import { holds } from "./askWords";
import { FILE_TEXT, type FilePage } from "./fileMail";
import { find, named, settings } from "./state";

const pages = (m: MessageDetail): (FilePage & { name: string })[] =>
  m.attachments.flatMap(({ name }) => {
    const read = FILE_TEXT[name];
    return Array.isArray(read) ? read.map((p) => ({ ...p, name })) : [];
  });

/** All that could be read of a message's files. */
export const fileText = (m: MessageDetail) => pages(m).map((p) => p.text).join("\n");

/** The page with the most of the words that the message itself does not have. */
function bestPage(m: MessageDetail, words: string[]) {
  const own = `${m.fromName}\n${m.fromAddress}\n${m.to}\n${m.subject}\n${m.plain}`;
  const missing = words.filter((w) => !holds(own, [w]));
  const best = [...pages(m)].sort((a, b) => holds(b.text, missing) - holds(a.text, missing) || holds(b.text, words) - holds(a.text, words))[0];
  return best && holds(best.text, missing) > 0 ? best : null;
}

/** The file that a message was found by; null when it has the words itself. */
export function matchedFile(m: MessageDetail, words: string[]): MatchedFile | null {
  const best = bestPage(m, words);
  return best && { name: best.name, page: best.page };
}

/** A message as a model may read it: with the page that matched only when the AI may read attached files. */
export type Readable = MessageDetail & Required<Pick<AiSource, "file" | "page">>;
export function readable(m: MessageDetail, words: string[]): Readable {
  const best = settings.get("ai_files") === "on" ? bestPage(m, words) : null;
  if (!best) return { ...m, file: null, page: null };
  const where = `From the attached file ${best.name}${best.page === null ? "" : `, page ${best.page}`}:`;
  return { ...m, plain: [m.plain, where, best.text].filter(Boolean).join("\n\n"), file: best.name, page: best.page };
}

/** A message as an answer names it: as it was sent, without the text of its file. */
export const sourceOf = (m: MessageDetail | Readable): Readable => ({ ...named(find(m.id) ?? m), file: "file" in m ? m.file : null, page: "page" in m ? m.page : null });

const SHOWN: Record<FilesProgress["state"], FilesProgress> = {
  idle: { state: "idle", read: 0, total: 0, reason: null },
  reading: { state: "reading", read: 140, total: 620, reason: null },
  paused: { state: "paused", read: 410, total: 620, reason: "The limit for today is reached. Reading goes on tomorrow." },
};
const asked = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("files");
let progress = asked && Object.hasOwn(SHOWN, asked) ? SHOWN[asked as FilesProgress["state"]] : SHOWN.idle;
if (progress.state !== "idle") settings.set("files_older", "on");
const listeners = new Set<(progress: FilesProgress) => void>();
/** With older mail left alone there is nothing to read. */
const current = () => (settings.get("files_older") === "on" ? progress : SHOWN.idle);
/** The setting for older mail was changed. */
export const filesSettingChanged = () => listeners.forEach((l) => l(current()));

/** Puts the reading of files in a state, for a test or a screen. In the preview, "?files=reading" starts in it. */
export function showFiles(state: FilesProgress["state"]): void {
  progress = SHOWN[state];
  if (state !== "idle") settings.set("files_older", "on");
  filesSettingChanged();
}

/** An empty sheet of paper: the sample files have no look of their own. */
const BLANK_PAGE = "iVBORw0KGgoAAAANSUhEUgAAANIAAAEpAQAAAADOwEGBAAAAL0lEQVR42u3JQREAAAwCIPuX1gS7FYAv6S3OOeecc84555xzzjnnnHPOOeecc88NJ+s1f08PbwYAAAAASUVORK5CYII=";

export const filesApi: FilesApi = {
  filesProgress: async () => current(),
  onFilesProgress: (listener) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
  attachmentPage: async (id, index) => {
    const read = FILE_TEXT[find(id)?.attachments[index]?.name ?? ""];
    if (read === "locked") throw "This PDF needs a password. Open it in the default app to enter it.";
    return { pages: Array.isArray(read) ? read.length : 1, picture: BLANK_PAGE };
  },
  attachmentText: async (id, index) => {
    const read = FILE_TEXT[find(id)?.attachments[index]?.name ?? ""];
    const pieces = Array.isArray(read) ? read.map((p) => p.text.split("\n").map((line) => `<p>${line}</p>`).join("")) : [];
    return { webPage: false, pieces, note: pieces.length > 0 ? "" : "This file could not be shown.", openable: true };
  },
  closeAttachment: async () => {},
};
