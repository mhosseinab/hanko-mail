// The preview's address can ask for a state: "?meaning=ready&files=paused".
import { afterEach, beforeEach, expect, it, vi } from "vitest";

beforeEach(() => vi.resetModules());
afterEach(() => void vi.unstubAllGlobals());

it.each([["?meaning=ready&files=paused", "ready", "paused"], ["", "off", "idle"], ["?meaning=toString&files=toString", "off", "idle"]])("starts as %s asks", async (query, meaning, files) => {
  vi.stubGlobal("location", { search: query });
  const { sampleBackend } = await import("./index");
  expect(await sampleBackend.meaningStatus()).toMatchObject({ state: meaning });
  expect(await sampleBackend.filesProgress()).toMatchObject({ state: files });
});
