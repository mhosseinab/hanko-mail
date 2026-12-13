// What goes on in the background, for the one line that shows it.
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { Account, MeaningStatus, Progress } from "../types";
import { createAppStore } from "./index";
import { backgroundWork } from "./work";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => (vi.useRealTimers(), vi.restoreAllMocks()));

const accounts = [{ id: 1, name: "Home" }, { id: 2, name: "Work" }] as Account[];
const sync = (accountId: number, phase: Progress["phase"], done = 0, total = 0): Progress => ({ accountId, phase, done, total, message: "" });
const meaning = (state: MeaningStatus["state"]) => ({ state, downloaded: 5, downloadBytes: 50, indexed: 7, total: 70 }) as MeaningStatus;

it("lists nothing when nothing goes on, or when work is paused or failed", () => {
  const store = createAppStore();
  expect(backgroundWork(store.getState())).toEqual([]);
  store.setState({ accounts, progress: { 1: sync(1, "idle"), 2: sync(2, "error") }, filesProgress: { state: "paused", read: 1, total: 2, reason: "" }, meaning: meaning("paused") });
  expect(backgroundWork(store.getState())).toEqual([]);
});

it("lists everything that goes on, with how far it is, what the user waits for first", () => {
  const store = createAppStore();
  store.setState({ accounts, saving: true, removing: [1], meaningChanging: true, progress: { 1: sync(1, "bodies", 2, 9), 2: sync(2, "headers", 40, 900) }, filesProgress: { state: "reading", read: 3, total: 8, reason: null }, meaning: meaning("indexing") });
  expect(backgroundWork(store.getState())).toEqual([
    { kind: "saving", account: null, done: 0, total: 0 },
    { kind: "removing", account: "Home", done: 0, total: 0 },
    { kind: "meaning", account: null, done: 0, total: 0 },
    { kind: "syncing", account: "Work", done: 40, total: 900 },
    { kind: "reading", account: null, done: 3, total: 8 },
    { kind: "indexing", account: null, done: 7, total: 70 },
  ]);
  store.setState({ meaning: meaning("downloading") });
  expect(backgroundWork(store.getState())[5]).toEqual({ kind: "downloading", account: null, done: 5, total: 50 });
});

it("shows an account as being removed until it is gone, and nothing of it afterwards", async () => {
  let finish!: () => void;
  vi.spyOn(backend, "removeAccount").mockReturnValue(new Promise((r) => (finish = r)));
  const store = createAppStore();
  store.setState({ accounts, progress: { 2: sync(2, "error") } });
  const removal = store.getState().removeAccount(2);
  expect(store.getState().removing).toEqual([2]);
  finish();
  await removal;
  expect(store.getState().removing).toEqual([]);
  expect(store.getState().progress).toEqual({});
});

it("keeps an account's state when it could not be removed", async () => {
  vi.spyOn(backend, "removeAccount").mockRejectedValue("No.");
  const store = createAppStore();
  store.setState({ accounts, progress: { 2: sync(2, "error") } });
  await store.getState().removeAccount(2);
  expect(store.getState()).toMatchObject({ removing: [], progress: { 2: { phase: "error" } }, toast: { text: "No." } });
});

it("shows a change to search by meaning only when it takes long", async () => {
  let finish!: (s: MeaningStatus) => void;
  vi.spyOn(backend, "meaningReset").mockReturnValue(new Promise((r) => (finish = r)));
  const store = createAppStore();
  const reset = store.getState().meaningReset();
  expect(store.getState().meaningChanging).toBe(false);
  await vi.advanceTimersByTimeAsync(600);
  expect(store.getState().meaningChanging).toBe(true);
  finish(meaning("indexing"));
  await reset;
  expect(store.getState().meaningChanging).toBe(false);
});

it("follows whether a change is still being stored", () => {
  let tell!: (saving: boolean) => void;
  vi.spyOn(backend, "onSaving").mockImplementation((l) => ((tell = l), () => undefined));
  const store = createAppStore();
  store.getState().listen();
  tell(true);
  expect(store.getState().saving).toBe(true);
  tell(false);
  expect(store.getState().saving).toBe(false);
});
