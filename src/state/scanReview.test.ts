import { expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";
import { review } from "./question";

it("requires a separate decision for each scan and keeps the report running on skip", async () => {
  const store = createAppStore();
  const run = { token: "ask-test", stopped: false };
  const decide = vi.spyOn(backend, "aiScanDecide").mockResolvedValue(undefined);
  for (const number of [1, 2]) {
    const scan = { stage: "send" as const, model: "sample", pictures: ["png"] };
    const done = review(store.getState, run, { token: run.token, number, host: "ai.example", instruction: "", text: "Check page", hidden: [], scan });
    await vi.waitFor(() => expect(store.getState().sendPreview?.scan).toEqual(scan));
    const preview = store.getState().sendPreview!;
    expect(preview.allowRest).toBeUndefined();
    preview.answer(number === 1 ? null : "approve");
    await done;
    expect(decide).toHaveBeenLastCalledWith(run.token, number, number === 2);
    expect(run.stopped).toBe(false);
  }
  decide.mockRestore();
});
