// Test connection checks what is in the form, saved or not.
import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

it("tests the server and model in the form, saving them first", async () => {
  const saved = new Map<string, string>();
  vi.spyOn(backend, "setSetting").mockImplementation(async (k, v) => void saved.set(k, v));
  const key = vi.spyOn(backend, "aiSetKey").mockResolvedValue(undefined);
  vi.spyOn(backend, "aiStatus").mockResolvedValue(null as never);
  const test = vi.spyOn(backend, "aiTest").mockImplementation(async () => {
    if (!saved.get("ai_server") || !saved.get("ai_model")) throw new Error("Enter the server's address and a model first.");
    return "ok";
  });
  const store = createAppStore();
  await store.getState().aiTest({ server: " https://example.test/v1 ", model: "m1", key: "k" });
  expect(test).toHaveBeenCalledOnce();
  expect(store.getState().aiTested?.ok).toBe(true);
  expect(saved.get("ai_server")).toBe("https://example.test/v1");
  expect(key).toHaveBeenCalledWith("k");
});
