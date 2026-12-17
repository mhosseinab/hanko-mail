// Send to in the sample backend refuses what the engine refuses.
import { describe, expect, it } from "vitest";
import { sampleBackend as b } from "./index";

describe("sample send to", () => {
  it("saves only usable places and posts only to one of them, with the text shown", async () => {
    await expect(b.setSetting("send_to_places", JSON.stringify([{ name: "Old", url: "http://old.example/in" }]))).rejects.toThrow("https://");
    await b.setSetting("send_to_places", JSON.stringify([{ name: "Slack", url: "https://hooks.slack.example/T0" }]));
    const shown = await b.sendToPreview(1, false);
    await expect(b.sendTo(1, "https://hooks.slack.example/T0", false, shown)).resolves.toBeUndefined();
    await expect(b.sendTo(1, "http://old.example/in", false, shown)).rejects.toThrow("no longer in Settings");
    await expect(b.sendTo(1, "https://hooks.slack.example/T0", true, shown)).rejects.toThrow("Look at it again");
  });
});
