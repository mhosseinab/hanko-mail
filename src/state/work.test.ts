// What goes on in the background, for the one line that shows it.
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { Account, Progress } from "../types";
import { createAppStore } from "./index";
import { backgroundWork } from "./work";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => (vi.useRealTimers(), vi.restoreAllMocks()));

const accounts = [{ id: 1, name: "Home" }, { id: 2, name: "Work" }] as Account[];
const sync = (accountId: number, phase: Progress["phase"], done = 0, total = 0): Progress => ({ accountId, phase, done, total, message: "" });

it("lists nothing when nothing goes on, or when work is paused or failed", () => {
  const store = createAppStore();
  expect(backgroundWork(store.getState())).toEqual([]);
  store.setState({ accounts, progress: { 1: sync(1, "idle"), 2: sync(2, "error") }, filesProgress: { state: "paused", read: 1, total: 2, reason: "" } });
  expect(backgroundWork(store.getState())).toEqual([]);
});

it("lists everything that goes on, with how far it is, what the user waits for first", () => {
  const store = createAppStore();
  store.setState({ accounts, saving: true, removing: [1], progress: { 1: sync(1, "bodies", 2, 9), 2: sync(2, "headers", 40, 900) }, filesProgress: { state: "reading", read: 3, total: 8, reason: null } });
  expect(backgroundWork(store.getState())).toEqual([
    { kind: "saving", account: null, done: 0, total: 0 },
    { kind: "removing", account: "Home", done: 0, total: 0 },
    { kind: "syncing", account: "Work", done: 40, total: 900 },
    { kind: "reading", account: null, done: 3, total: 8 },
  ]);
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

it("reply suggestions being written are background work", () => {
  expect(backgroundWork({ accounts: [], progress: {}, filesProgress: null, saving: false, removing: [], suggestionsProgress: { done: 1, total: 3 } })).toEqual([{ kind: "suggesting", account: null, done: 1, total: 3 }]);
});

it("replaces only the reconnected account's old warning while sync starts", async () => {
  const store = createAppStore();
  const warning = { ...sync(2, "error"), message: "Sign in again." };
  store.setState({ accounts, progress: { 1: sync(1, "error"), 2: warning }, refresh: async () => {} });
  vi.spyOn(backend, "oauthSignIn").mockRejectedValueOnce("Cancelled.").mockResolvedValue(accounts[1]);
  await store.getState().reconnectAccount(2);
  expect(store.getState().progress[2]).toBe(warning);
  await store.getState().reconnectAccount(2);
  expect(store.getState().progress).toEqual({ 1: sync(1, "error"), 2: sync(2, "folders") });
});

it("keeps a sync update that arrives before the browser sign-in returns", async () => {
  const store = createAppStore();
  store.setState({ accounts, progress: { 2: sync(2, "error") }, refresh: async () => {} });
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue(accounts[1]);
  const reconnect = store.getState().reconnectAccount(2);
  store.getState().setProgress(sync(2, "headers", 3, 10));
  await reconnect;
  expect(store.getState().progress[2]).toEqual(sync(2, "headers", 3, 10));
});

it("clears a repeated sign-in warning from retries while the browser was open", async () => {
  const store = createAppStore();
  const warning = { ...sync(2, "error"), message: "Sign in again." };
  store.setState({ accounts, progress: { 2: warning }, refresh: async () => {} });
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue(accounts[1]);
  const reconnect = store.getState().reconnectAccount(2);
  store.getState().setProgress({ ...warning });
  await reconnect;
  expect(store.getState().progress[2]).toEqual(sync(2, "folders"));
});

it("preserves a different sync failure received during reconnect", async () => {
  const store = createAppStore();
  const warning = { ...sync(2, "error"), message: "Sign in again." };
  store.setState({ accounts, progress: { 2: warning }, refresh: async () => {} });
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue(accounts[1]);
  const reconnect = store.getState().reconnectAccount(2);
  const failure = { ...warning, message: "The server closed the connection." };
  store.getState().setProgress(failure);
  await reconnect;
  expect(store.getState().progress[2]).toBe(failure);
});

it("discards differently worded and delayed failures from the previous sign-in", async () => {
  const store = createAppStore();
  const old = { ...sync(2, "error"), message: "Sign in again.", signInGeneration: 3 };
  store.setState({ accounts, progress: { 2: old }, refresh: async () => {} });
  const signedIn = { ...accounts[1], signInGeneration: 4 };
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue(signedIn);
  const reconnect = store.getState().reconnectAccount(2);
  store.getState().setProgress({ ...old, message: "Microsoft no longer accepts the saved sign-in." });
  await reconnect;
  expect(store.getState().progress[2].phase).toBe("folders");
  store.getState().setProgress(sync(2, "headers", 3, 10));
  store.getState().setProgress(old);
  expect(store.getState().progress[2].phase).toBe("headers");
});

it("keeps a genuine new failure even when its text matches the old warning", async () => {
  const store = createAppStore();
  const old = { ...sync(2, "error"), message: "Sign in again.", signInGeneration: 3 };
  store.setState({ accounts, progress: { 2: old }, refresh: async () => {} });
  const signedIn = { ...accounts[1], signInGeneration: 4 };
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue(signedIn);
  const reconnect = store.getState().reconnectAccount(2);
  const current = { ...old, signInGeneration: 4 };
  store.getState().setProgress(current);
  await reconnect;
  expect(store.getState().progress[2]).toBe(current);
});

const mailbox: Account = {
  id: 2, name: "Work", address: "work@outlook.com", displayName: "Person", kind: "outlook", oauth: true,
  imap: { host: "imap.example.com", port: 993, security: "tls", username: "person@example.com" }, smtp: null, authServer: null,
};

it("reconnects the requested account even if its display name changes while signing in", async () => {
  const store = createAppStore();
  store.setState({ accounts: [mailbox], progress: { 2: sync(2, "error") }, refresh: async () => {} });
  const signIn = vi.spyOn(backend, "oauthSignIn").mockResolvedValue({ ...mailbox, signInGeneration: 4 });
  const reconnect = store.getState().reconnectAccount(2);
  store.setState({ accounts: [{ ...mailbox, displayName: "New name" }] });
  await reconnect;
  expect(signIn).toHaveBeenCalledWith("microsoft", mailbox.address, mailbox.displayName, expect.any(String), 2);
  expect(store.getState().progress[2]).toMatchObject({ phase: "folders", signInGeneration: 4 });
});

it.each([
  { ...mailbox, id: 3 },
  { ...mailbox, address: "other@outlook.com" },
  { ...mailbox, kind: "gmail" as const },
  { ...mailbox, oauth: false },
  { ...mailbox, imap: { ...mailbox.imap!, username: "other@example.com" } },
])("ignores a reconnect result for a different account (%#)", async (other) => {
  const store = createAppStore();
  const warning = sync(2, "error");
  store.setState({ accounts: [mailbox], progress: { 2: warning }, refresh: vi.fn() });
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue({ ...other, signInGeneration: 4 });
  await store.getState().reconnectAccount(2);
  expect(store.getState().progress).toEqual({ 2: warning });
  expect(store.getState().refresh).not.toHaveBeenCalled();
});

it("does not restore progress after an account is removed during reconnect", async () => {
  const store = createAppStore();
  store.setState({ accounts: [mailbox], progress: { 2: sync(2, "error") }, refresh: vi.fn() });
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue({ ...mailbox, signInGeneration: 4 });
  const reconnect = store.getState().reconnectAccount(2);
  store.setState({ accounts: [], progress: {} });
  await reconnect;
  expect(store.getState().progress).toEqual({});
  expect(store.getState().refresh).not.toHaveBeenCalled();
});

it("keeps a replacement account's own sync progress when an earlier reconnect finishes", async () => {
  const store = createAppStore();
  store.setState({ accounts: [mailbox], refresh: vi.fn() });
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue({ ...mailbox, signInGeneration: 4 });
  const reconnect = store.getState().reconnectAccount(2);
  const current = { ...sync(2, "headers", 3, 10), signInGeneration: 1 };
  store.setState({ accounts: [{ ...mailbox, address: "new@outlook.com" }], progress: { 2: current } });
  await reconnect;
  expect(store.getState().progress[2]).toBe(current);
  expect(store.getState().refresh).not.toHaveBeenCalled();
});

it("ignores a reconnect failure after the account is removed", async () => {
  const store = createAppStore();
  store.setState({ accounts: [mailbox] });
  vi.spyOn(backend, "oauthSignIn").mockRejectedValue("Account removed.");
  const reconnect = store.getState().reconnectAccount(2);
  store.setState({ accounts: [] });
  await reconnect;
  expect(store.getState().toast).toBeNull();
});

it("keeps progress cleared while removal is refreshing the account list", async () => {
  const store = createAppStore();
  store.setState({ accounts: [mailbox], progress: { 2: sync(2, "error") }, refresh: vi.fn() });
  vi.spyOn(backend, "oauthSignIn").mockResolvedValue({ ...mailbox, signInGeneration: 4 });
  const reconnect = store.getState().reconnectAccount(2);
  store.setState({ removing: [2], progress: {} });
  await reconnect;
  expect(store.getState().progress).toEqual({});
});
