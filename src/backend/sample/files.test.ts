// Attached files in the sample backend: found by their text, and sent to a model only when that is allowed.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SearchFilters } from "../../types";
import { messages } from "./data";
import { showFiles } from "./files";
import { sampleBackend as b } from "./index";
import { settings } from "./state";

const ALL: SearchFilters = { accountId: null, hasAttachment: false, date: "any", after: null, before: null };
const QUESTION = "What is the notice period?";
const ONLY_IN_FILE = /six months/;

async function settled<T>(promise: Promise<T>): Promise<T> {
  await vi.advanceTimersByTimeAsync(20_000);
  return promise;
}
const planned = (question: string) => settled(b.aiPlan(question));
const preview = async (question: string) => b.aiPreview({ kind: "ask", question, plan: await planned(question) });
const ask = async (question: string) => settled(b.aiRun({ kind: "ask", question, plan: await planned(question) }));

beforeEach(() => void vi.useFakeTimers());
afterEach(() => {
  settings.delete("ai_files");
  showFiles("idle");
  settings.delete("files_older");
  vi.useRealTimers();
});

describe("the search box", () => {
  it.each([
    ["notice period lease", "Office lease papers", { name: "office-lease.pdf", page: 3 }],
    ["quay street", "Office lease papers", { name: "office-lease.pdf", page: 1 }],
    ["training", "Budget for 2027", { name: "budget-2027.xlsx", page: null }],
  ])("finds %s in a file and says where", async (query, subject, matchedFile) => {
    expect((await b.search(query, ALL)).find((m) => m.subject === subject)).toMatchObject({ matchedFile });
  });

  it("names no file when the mail says it itself, and counts the message once", async () => {
    const found = (await b.search("lease", ALL)).filter((m) => m.subject === "Office lease papers");
    expect(found).toHaveLength(1);
    expect(found[0].matchedFile).toBeNull();
  });

  it("names a file only in a search", async () => {
    const lease = messages.find((m) => m.subject === "Office lease papers")!;
    expect((await b.getMessage(lease.id)).attachments).toEqual([expect.objectContaining({ name: "office-lease.pdf", mimeType: "application/pdf" })]);
    expect((await b.listMessages(lease.folderId, null, 100, 0, null)).every((m) => !m.matchedFile)).toBe(true);
  });

  it("knows a sheet from a PDF", () => {
    expect(messages.find((m) => m.subject === "Budget for 2027")?.attachments[0].mimeType).toBe("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet");
  });
});

describe("a question", () => {
  it("finds a file, and counts the mail whose files could not be read", async () => {
    const found = await b.aiSearch(QUESTION, await planned(QUESTION));
    expect(found.messages.find((m) => m.subject === "Office lease papers")?.matchedFile).toEqual({ name: "office-lease.pdf", page: 3 });
    const unread = messages.filter((m) => m.attachments.some((a) => ["statement-november.pdf", "lease-signed-scan.pdf", "salary-bands.pdf"].includes(a.name)));
    expect(unread).toHaveLength(3);
    expect(found.filesUnread).toBe(3);
  });

  it("sends nothing of a file unless that is switched on", async () => {
    expect((await preview(QUESTION)).text).not.toMatch(ONLY_IN_FILE);
    const plan = await planned(QUESTION);
    expect((await b.aiReadAllPreview(QUESTION, plan)).text).not.toMatch(ONLY_IN_FILE);
    const answer = await ask(QUESTION);
    expect(answer.text + JSON.stringify(answer.checks)).not.toMatch(ONLY_IN_FILE);
    expect(answer.sources.every((s) => s.file === null && s.page === null)).toBe(true);
    expect((await b.aiRequest(answer.requestId))?.text).not.toMatch(ONLY_IN_FILE);
  });

  it("sends the matching page, masked, and names it as the source when it is on", async () => {
    settings.set("ai_files", "on");
    const { text, hidden } = await preview(QUESTION);
    expect(text).toMatch(ONLY_IN_FILE);
    expect(text).toContain("office-lease.pdf, page 3");
    expect(text).not.toContain("monthly rent"); // another page
    expect(text).not.toContain("clara.vogt@vogtproperty.example");
    expect(hidden.map((h) => h.value)).toContain("clara.vogt@vogtproperty.example");
    const answer = await ask(QUESTION);
    expect(answer.sources).toContainEqual(expect.objectContaining({ subject: "Office lease papers", file: "office-lease.pdf", page: 3 }));
    const n = answer.sources.findIndex((s) => s.file) + 1;
    expect(answer.checks.find((c) => c.source === n)).toMatchObject({ quote: "The notice period is six months.", confirmed: true });
    expect((await b.aiRequest(answer.requestId))?.text).toMatch(ONLY_IN_FILE);
    expect(answer.sources.some((s) => JSON.stringify(s).includes("six months"))).toBe(false);
  });

  it("still keeps back the files of mail on the never-send list", async () => {
    settings.set("ai_files", "on");
    const found = await b.aiSearch(QUESTION, await planned(QUESTION));
    expect(found.messages.map((m) => m.subject)).toContain("Home insurance policy");
    expect(found.heldBack).toBeGreaterThan(0);
    expect((await preview(QUESTION)).text).not.toMatch(/three months/);
  });
});

describe("the reading of files", () => {
  it.each([["idle", null], ["reading", null], ["paused", expect.any(String)]] as const)("shows %s", async (state, reason) => {
    const heard: string[] = [];
    const off = b.onFilesProgress((p) => heard.push(p.state));
    showFiles(state);
    off();
    expect(heard).toEqual([state]);
    expect(await b.filesProgress()).toMatchObject({ state, reason });
  });

  it("shows nothing to read while older mail is not downloaded again, and tells it at once", async () => {
    showFiles("reading");
    expect(await b.getSetting("files_older")).toBe("on");
    const heard: string[] = [];
    const off = b.onFilesProgress((p) => heard.push(p.state));
    await b.setSetting("files_older", "off");
    expect(await b.filesProgress()).toEqual({ state: "idle", read: 0, total: 0, reason: null });
    await b.setSetting("files_older", "on");
    off();
    expect(heard).toEqual(["idle", "reading"]);
  });
});
