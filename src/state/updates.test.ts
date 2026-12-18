import { afterEach, expect, it, vi } from "vitest";
import { backend, type UpdateAvailable } from "../backend";
import { createAppStore, SAVE_DELAY_MS } from "./index";

const update: UpdateAvailable = { version: "9.0.0", notes: "", how: "install", package: "appimage" };

function setup() {
  const store = createAppStore();
  store.setState({ update });
  const download = vi.spyOn(backend, "downloadUpdate").mockResolvedValue();
  const install = vi.spyOn(backend, "installUpdate").mockResolvedValue();
  const save = vi.spyOn(backend, "saveDraft").mockResolvedValue(45);
  return { store, get: store.getState, download, install, save };
}

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

it("waits for autosave, then saves the last edits under the same id before installing once", async () => {
  vi.useFakeTimers();
  const { get, save, install, download } = setup();
  let finish!: (id: number) => void;
  save.mockReturnValueOnce(new Promise((resolve) => { finish = resolve; }));
  get().compose({ accountId: 1 });
  get().touchDraft({ ...get().draft!, subject: "First" });
  await vi.advanceTimersByTimeAsync(SAVE_DELAY_MS);
  const updating = get().installUpdate();
  get().touchDraft({ ...get().draft!, subject: "Edited", html: "<p>Latest</p>", attachments: ["/a.txt"] });
  await get().installUpdate();
  await vi.advanceTimersByTimeAsync(1);
  expect(install).not.toHaveBeenCalled();
  finish(42);
  await updating;
  expect(download).toHaveBeenCalledTimes(1);
  expect(save).toHaveBeenCalledTimes(2);
  expect(save.mock.calls[1][0]).toBe(42);
  expect(JSON.parse(save.mock.calls[1][2])).toMatchObject({ subject: "Edited", html: "<p>Latest</p>", attachments: ["/a.txt"] });
  expect(install).toHaveBeenCalledExactlyOnceWith(update.version);
  expect(save.mock.invocationCallOrder[1]).toBeLessThan(install.mock.invocationCallOrder[0]);
});

it("cancels the restart on failed storage and retries without losing the open draft", async () => {
  const { get, save, install, download } = setup();
  get().compose({ accountId: 1 });
  get().touchDraft({ ...get().draft!, html: "<p>Keep this</p>" });
  save.mockRejectedValueOnce(new Error("storage full"));
  await get().installUpdate();
  expect(install).not.toHaveBeenCalled();
  expect(get().draft?.html).toBe("<p>Keep this</p>");
  expect(get().draftSaved).toBe(false);
  expect(get().updateError).toMatch(/draft/i);
  await get().installUpdate();
  expect(download).toHaveBeenCalledTimes(1);
  expect(install).toHaveBeenCalledTimes(1);
});

it("waits for a recently closed draft too, without assigning its id to the next draft", async () => {
  const { get, save, install } = setup();
  get().compose({ accountId: 1 });
  get().touchDraft({ ...get().draft!, subject: "First" });
  get().closeCompose();
  get().compose({ accountId: 2, subject: "Second" });
  await get().installUpdate();
  expect(save.mock.calls.map(([id, account]) => [id, account])).toEqual([[null, 1], [null, 2]]);
  expect(install).toHaveBeenCalledTimes(1);
});

it("keeps background downloads opt-in and waits for the user to request installation", async () => {
  const { get, store, download, install } = setup();
  await get().prepareUpdate();
  expect(download).not.toHaveBeenCalled();
  store.setState({ settings: { update_download: "on", update_check: "off" } });
  await get().prepareUpdate();
  expect(download).not.toHaveBeenCalled();
  store.setState({ settings: { update_download: "on" } });
  await get().prepareUpdate();
  expect(download).toHaveBeenCalledTimes(1);
  expect(install).not.toHaveBeenCalled();
  await get().installUpdate();
  expect(download).toHaveBeenCalledTimes(1);
  expect(install).toHaveBeenCalledTimes(1);
});

it("does not install a failed download, a superseded release or a system package", async () => {
  const { get, store, install, download } = setup();
  download.mockRejectedValueOnce(new Error("Bad signature"));
  await get().installUpdate();
  expect(get().updateError).toContain("Bad signature");
  download.mockImplementationOnce(async () => store.setState({ update: { ...update, version: "9.1.0" } }));
  await get().installUpdate();
  store.setState({ update: { ...update, how: "system", package: "deb" } });
  await get().installUpdate();
  expect(download).toHaveBeenCalledTimes(2);
  expect(install).not.toHaveBeenCalled();
});

it("Later during a download withdraws permission to restart", async () => {
  const { get, download, install } = setup();
  download.mockImplementationOnce(async () => get().dismissUpdate());
  await get().installUpdate();
  expect(install).not.toHaveBeenCalled();
  expect(get().downloadedVersion).toBe(update.version);
  expect(get().dismissedVersion).toBe(update.version);
});

it("a discarded draft stays discarded when the app restarts", async () => {
  const { get, save, install } = setup();
  get().compose({ accountId: 1 });
  get().touchDraft({ ...get().draft!, subject: "Discard this" });
  await get().discardOpen();
  await get().installUpdate();
  expect(install).toHaveBeenCalledTimes(1);
  expect(save).not.toHaveBeenCalled();
});

it("a send finishing during the download cannot clear the next draft", async () => {
  const { get, save, install } = setup();
  vi.spyOn(backend, "sendMessage").mockResolvedValue(12);
  get().compose({ accountId: 1, subject: "Sent" });
  const sent = get().send(get().draft!, undefined);
  get().compose({ accountId: 1 });
  get().touchDraft({ ...get().draft!, subject: "Keep me" });
  await sent;
  await get().installUpdate();
  expect(save.mock.calls.map((call) => JSON.parse(call[2]).subject)).toContain("Keep me");
  expect(install).toHaveBeenCalledTimes(1);
});
