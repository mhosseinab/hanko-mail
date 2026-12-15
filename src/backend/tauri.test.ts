import { beforeEach, expect, test, vi } from "vitest";

// The engine runs commands side by side; what it was asked is settled here by hand.
const calls: { command: string; settle: (error?: string) => void }[] = [];
vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: (command: string) =>
    new Promise((resolve, reject) => calls.push({ command, settle: (error) => (error ? reject(error) : resolve(null)) })),
}));

const { tauriBackend } = await import("./tauri");
const asked = async () => {
  await new Promise((r) => setTimeout(r));
  return calls.map((c) => c.command);
};

beforeEach(() => void (calls.length = 0));

test("a change starts when the one before it is stored, so the last one wins", async () => {
  const first = tauriBackend.setSetting("theme", "dark");
  const second = tauriBackend.saveDraft(1, 1, "{}", null);
  expect(await asked()).toEqual(["set_setting"]);
  calls[0].settle();
  await first;
  expect(await asked()).toEqual(["set_setting", "save_draft"]);
  calls[1].settle();
  await second;
});

test("a change that fails says so and does not stop the next", async () => {
  const first = tauriBackend.deleteMessages([1]);
  const second = tauriBackend.undoMoves([1]);
  await asked();
  calls[0].settle("The disk is full");
  await expect(first).rejects.toBe("The disk is full");
  expect(await asked()).toEqual(["delete_messages", "undo_moves"]);
  calls[1].settle();
  await second;
});

test("reading and work on the network wait for no change", async () => {
  const change = tauriBackend.renameLabel("Work", "Jobs");
  void tauriBackend.getMessage(1);
  void tauriBackend.syncNow();
  void tauriBackend.cancelSend(1);
  expect([...(await asked())].sort()).toEqual(["cancel_send", "get_message", "rename_label", "sync_now"]);
  calls.find((c) => c.command === "rename_label")?.settle();
  await change;
});
