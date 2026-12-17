// The sample backend's Other tab with the Newsletters and Notifications views on, as the engine.
import { afterEach, expect, it } from "vitest";
import { sampleBackend as b } from "./index";

afterEach(() => b.setSetting("kind_views", "off"));

it("the Other tab keeps its newsletters and notifications with the views on", async () => {
  await b.setSetting("kind_views", "on");
  const other = (await b.listMessages(-1, false, 100, 0, null)).map((m) => m.subject);
  expect(other).toContain("Product notes for December");
  expect((await b.listMessageIds(-1, false, null)).length).toBe(other.length);
  const all = (await b.listMessages(-1, null, 100, 0, null)).map((m) => m.subject);
  expect(all).not.toContain("Product notes for December");
});
