// Saved AI providers: the list as stored, with the one in use read from the live settings.
import { describe, expect, it } from "vitest";
import { activeProvider, newProviderId, providers } from "./aiProviders";

describe("providers", () => {
  it("makes the model set up before providers existed the first provider, in use", () => {
    const s = { ai_server: "https://api.example.com/v1", ai_model: "small", ai_thinking: "off" };
    expect(providers(s)).toEqual([{ id: "p1", name: "api.example.com", server: "https://api.example.com/v1", model: "small", thinking: "off" }]);
    expect(activeProvider(s)).toBe("p1");
  });

  it("shows the one in use as the live settings have it, and the others as saved", () => {
    const saved = [{ id: "p1", name: "Work", server: "https://old.example/v1", model: "old", thinking: "on" }, { id: "p2", name: "Local", server: "http://localhost:11434/v1", model: "llama", thinking: "off" }];
    const s = { ai_providers: JSON.stringify(saved), ai_provider: "p1", ai_server: "https://new.example/v1", ai_model: "new", ai_thinking: "plan" };
    expect(providers(s)).toEqual([{ ...saved[0], server: "https://new.example/v1", model: "new", thinking: "plan" }, saved[1]]);
  });

  it("has none when nothing is set up, and new ids never repeat", () => {
    expect(providers({})).toEqual([]);
    expect(activeProvider({})).toBe("");
    expect(newProviderId([{ id: "p1" }, { id: "p4" }])).toBe("p5");
    expect(newProviderId([])).toBe("p1");
  });
});
