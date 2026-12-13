import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";

afterEach(() => void vi.restoreAllMocks());

it("knows from the start that search by meaning is at work", async () => {
  const status = await backend.meaningStatus();
  vi.spyOn(backend, "meaningStatus").mockResolvedValue({ ...status, state: "indexing", indexed: 5, total: 9 });
  const store = createAppStore();
  store.getState().listen();
  await vi.waitFor(() => expect(store.getState().meaning).toMatchObject({ state: "indexing", indexed: 5 }));
});
