// The sample backend's Newsletters and Notifications views, by the engine's rule (frame 7).
import { afterEach, describe, expect, it } from "vitest";
import { sampleBackend as b } from "./index";

afterEach(() => b.setSetting("kind_views", "off"));

describe("sample Newsletters and Notifications", () => {
  it("list inbox mail of their kind; All inboxes keeps it until the views are switched on", async () => {
    const subjects = async (id: number) => (await b.listMessages(id, null, 100, 0, null)).map((m) => m.subject);
    expect(await subjects(-14)).toEqual(["Product notes for December"]);
    expect(await subjects(-15)).toEqual(["Your monthly receipt"]);
    expect(await subjects(-1)).toContain("Your monthly receipt");
    await b.setSetting("kind_views", "on");
    expect(await subjects(-1)).not.toContain("Your monthly receipt");
    expect(await subjects(-1)).not.toContain("Product notes for December");
    expect(await b.listMessageIds(-15, null, "unread")).toHaveLength(1);
  });
});
