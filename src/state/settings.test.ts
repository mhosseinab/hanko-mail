// A setting shows what is stored: one that could not be written goes back, and nothing goes on as if it had been.
import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

const error = "The settings cannot be written.";
const refuse = () => vi.spyOn(backend, "setSetting").mockRejectedValue(error);

it("says whether it was stored", async () => {
  vi.spyOn(backend, "setSetting").mockResolvedValue(undefined);
  expect(await createAppStore().getState().setSetting("density", "compact")).toBe(true);
});

it.each([[{ files_older: "on" }], [{}]])("goes back to %j and says why when it cannot be stored", async (settings: Record<string, string>) => {
  refuse();
  const store = createAppStore();
  store.setState({ settings });
  expect(await store.getState().setSetting("files_older", "off")).toBe(false);
  expect(store.getState()).toMatchObject({ toast: { text: error } });
  expect(store.getState().settings).toEqual(settings);
});

it("keeps a newer choice when an older one fails late", async () => {
  let fail!: (e: string) => void;
  vi.spyOn(backend, "setSetting").mockImplementationOnce(() => new Promise((_, no) => (fail = no))).mockResolvedValue(undefined);
  const store = createAppStore();
  const first = store.getState().setSetting("density", "compact");
  await store.getState().setSetting("density", "roomy");
  fail(error);
  expect(await first).toBe(false);
  expect(store.getState().settings.density).toBe("roomy");
});

it("sends no key and tests nothing when the server's address could not be stored", async () => {
  refuse();
  const key = vi.spyOn(backend, "aiSetKey").mockResolvedValue(undefined);
  const test = vi.spyOn(backend, "aiTest").mockResolvedValue("ok");
  const store = createAppStore();
  const own = { server: "https://new.example/v1", model: "m1", key: "k" };
  await store.getState().aiTest(own);
  await store.getState().aiSaveOwn(own.server, own.model, own.key);
  expect(key).not.toHaveBeenCalled();
  expect(test).not.toHaveBeenCalled();
  expect(store.getState().toasts.map((t) => t.text)).not.toContain("Your model is saved.");
});

it("reads the list again when the priority senders change, since their mail is Focused", async () => {
  vi.spyOn(backend, "setSetting").mockResolvedValue(undefined);
  const store = createAppStore();
  const reload = vi.fn().mockResolvedValue(undefined);
  store.setState({ reloadList: reload });
  await store.getState().togglePriority("lena@work.example");
  expect(reload).toHaveBeenCalledWith(true);
});
