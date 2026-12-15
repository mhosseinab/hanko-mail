// The preview's address can ask for a state: "?files=paused".
import { afterEach, beforeEach, expect, it, vi } from "vitest";

beforeEach(() => vi.resetModules());
afterEach(() => void vi.unstubAllGlobals());

it.each([["?files=paused", "paused"], ["", "idle"], ["?files=toString", "idle"]])("starts as %s asks", async (query, files) => {
  vi.stubGlobal("location", { search: query });
  const { sampleBackend } = await import("./index");
  expect(await sampleBackend.filesProgress()).toMatchObject({ state: files });
});
