// Moving mail from Junk to the Inbox takes its sender off the block list, as the engine does.
import { expect, it } from "vitest";
import { sampleBackend as b } from "./index";
import { settings } from "./state";

it("not junk: a move from Junk to the Inbox unblocks the sender, but not a blocked domain", async () => {
  settings.set("blocked_senders", JSON.stringify(["@other.example"]));
  await b.blockSender(1, false);
  const blocked = JSON.parse(settings.get("blocked_senders")!) as string[];
  expect(blocked).toHaveLength(2);
  await b.moveMessages([1], { role: "inbox" });
  expect(JSON.parse(settings.get("blocked_senders")!)).toEqual(["@other.example"]);
});
