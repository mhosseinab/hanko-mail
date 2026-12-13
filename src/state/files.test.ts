// Attached files: their text goes to the AI only after the user agreed to that.
import { afterEach, beforeEach, expect, it, vi, type MockInstance } from "vitest";
import { backend } from "../backend";
import type { FilesProgress } from "../types";
import { createAppStore } from "./index";

let write: MockInstance<typeof backend.setSetting>;
beforeEach(() => void (write = vi.spyOn(backend, "setSetting").mockResolvedValue(undefined)));
afterEach(() => void vi.restoreAllMocks());

it("asks before the AI may read attached files", async () => {
  const store = createAppStore();
  store.getState().askReadFiles();
  expect(store.getState().readFilesAsked).toBe(true);
  expect(write).not.toHaveBeenCalled();
  await store.getState().agreeReadFiles();
  expect(write.mock.calls).toEqual([["ai_files", "on"]]);
  expect(store.getState()).toMatchObject({ readFilesAsked: false, settings: { ai_files: "on" } });
});

it("changes nothing when the user declines, or agrees without being asked", async () => {
  const store = createAppStore();
  await store.getState().agreeReadFiles();
  store.getState().askReadFiles();
  store.getState().declineReadFiles();
  await store.getState().agreeReadFiles();
  expect(write).not.toHaveBeenCalled();
  expect(store.getState()).toMatchObject({ readFilesAsked: false, settings: {} });
});

it("asks again after it was switched off", async () => {
  const store = createAppStore();
  store.setState({ settings: { ai_files: "on" } });
  await store.getState().stopReadFiles();
  expect(write.mock.calls).toEqual([["ai_files", "off"]]);
  expect(store.getState().settings.ai_files).toBe("off");
  await store.getState().agreeReadFiles();
  expect(write).toHaveBeenCalledTimes(1);
});

it("shows only what was stored", async () => {
  write.mockRejectedValue("The settings cannot be written.");
  const store = createAppStore();
  store.setState({ settings: { ai_files: "on" } });
  await store.getState().stopReadFiles();
  expect(store.getState()).toMatchObject({ settings: { ai_files: "on" }, toast: { text: "The settings cannot be written." } });
});

it("has no other way in: the plain setting is refused", async () => {
  const store = createAppStore();
  await expect(store.getState().setSetting("ai_files", "on")).rejects.toThrow();
  expect(write).not.toHaveBeenCalled();
  expect(store.getState().settings).toEqual({});
});

it("is read at start with the other preferences", async () => {
  vi.spyOn(backend, "getSetting").mockImplementation(async (key) => (key === "ai_files" ? "on" : null));
  const store = createAppStore();
  await store.getState().loadPreferences();
  expect(store.getState().settings.ai_files).toBe("on");
});

it("shows how far the reading of files is, and follows it", async () => {
  const reading: FilesProgress = { state: "reading", read: 3, total: 9, reason: null };
  let tell!: (p: FilesProgress) => void;
  vi.spyOn(backend, "filesProgress").mockResolvedValue(reading);
  vi.spyOn(backend, "onFilesProgress").mockImplementation((l) => ((tell = l), () => undefined));
  const store = createAppStore();
  await store.getState().loadFilesProgress();
  expect(store.getState().filesProgress).toEqual(reading);
  store.getState().listen();
  tell({ ...reading, state: "paused", reason: "The limit for today is reached." });
  expect(store.getState().filesProgress).toMatchObject({ state: "paused" });
});

it("reads at start whether older mail is downloaded again for its files, and for which dates", async () => {
  const stored: Record<string, string> = { files_older: "on", files_older_from: "2024-01-01", files_older_to: "2024-12-31" };
  vi.spyOn(backend, "getSetting").mockImplementation(async (key) => stored[key] ?? null);
  const store = createAppStore();
  await store.getState().loadPreferences();
  expect(store.getState().settings).toEqual(stored);
});
