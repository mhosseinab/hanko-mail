// Allowing a first-time sender that cannot be stored says why, and the sender keeps waiting.
import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

it("says why when a sender cannot be allowed", async () => {
  const error = "The mail store is busy.";
  vi.spyOn(backend, "allowSender").mockRejectedValue(error);
  const store = createAppStore();
  await expect(store.getState().allowSender("kai@lumen-labs.example")).resolves.toBeUndefined();
  expect(store.getState()).toMatchObject({ toast: { text: error } });
});
