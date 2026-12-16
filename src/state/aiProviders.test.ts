// Switching between saved AI providers keeps every key, and requests follow the one in use.
import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

function setup(initial: Record<string, string>) {
  const saved = new Map(Object.entries(initial));
  vi.spyOn(backend, "setSetting").mockImplementation(async (k, v) => void saved.set(k, v));
  vi.spyOn(backend, "aiStatus").mockResolvedValue(null as never);
  vi.spyOn(backend, "aiProviderHasKey").mockResolvedValue(true);
  const store = createAppStore();
  store.setState({ settings: Object.fromEntries(saved) });
  return { saved, store };
}

it("switching puts the key in use away and takes out the chosen provider's settings and key", async () => {
  const local = { id: "p2", name: "Local", server: "http://localhost:11434/v1", model: "llama", thinking: "off" };
  const { saved, store } = setup({ ai_server: "https://api.example.com/v1", ai_model: "small", ai_thinking: "plan", ai_providers: JSON.stringify([{ id: "p1", name: "Work", server: "", model: "", thinking: "on" }, local]), ai_provider: "p1" });
  const swap = vi.spyOn(backend, "aiSwitchKey").mockResolvedValue(undefined);
  await store.getState().switchAiProvider("p2");
  expect(swap).toHaveBeenCalledWith("p1", "p2");
  expect([saved.get("ai_provider"), saved.get("ai_server"), saved.get("ai_model"), saved.get("ai_thinking")]).toEqual(["p2", local.server, "llama", "off"]);
  expect(JSON.parse(saved.get("ai_providers")!)[0]).toEqual({ id: "p1", name: "Work", server: "https://api.example.com/v1", model: "small", thinking: "plan" });
});

it("a new provider keeps its key under its own name and does not take over", async () => {
  const { saved, store } = setup({ ai_server: "https://api.example.com/v1", ai_model: "small" });
  const key = vi.spyOn(backend, "aiSetProviderKey").mockResolvedValue(undefined);
  const live = vi.spyOn(backend, "aiSetKey").mockResolvedValue(undefined);
  await store.getState().saveAiProvider({ id: "", name: "OpenAI", server: "https://api.openai.com/v1", model: "gpt", thinking: "on" }, "k2");
  expect(key).toHaveBeenCalledWith("p2", "k2");
  expect(live).not.toHaveBeenCalled();
  expect(saved.get("ai_server")).toBe("https://api.example.com/v1");
  expect(JSON.parse(saved.get("ai_providers")!).map((p: { id: string }) => p.id)).toEqual(["p1", "p2"]);
});

it("removing a provider deletes its key; the one in use cannot be removed", async () => {
  const two = [{ id: "p1", name: "A", server: "https://a.example/v1", model: "a", thinking: "on" }, { id: "p2", name: "B", server: "https://b.example/v1", model: "b", thinking: "on" }];
  const { saved, store } = setup({ ai_server: "https://a.example/v1", ai_model: "a", ai_providers: JSON.stringify(two), ai_provider: "p1" });
  const key = vi.spyOn(backend, "aiSetProviderKey").mockResolvedValue(undefined);
  await store.getState().removeAiProvider("p1");
  expect(key).not.toHaveBeenCalled();
  await store.getState().removeAiProvider("p2");
  expect(key).toHaveBeenCalledWith("p2", "");
  expect(JSON.parse(saved.get("ai_providers")!).map((p: { id: string }) => p.id)).toEqual(["p1"]);
});
