import { expect, test } from "@playwright/test";
import { ask, open, type Win } from "./askpage";

test("Ask Hanko shows progress and resumes the same question after an interruption", async ({ page }) => {
  await open(page);
  await page.evaluate(async () => {
    const { backend, store } = (window as unknown as Win).hankomail;
    let paused = "";
    backend.aiAsk = async (_question: string, _scope: number, _earlier: unknown, token: string, hear: { step: (s: object) => void }, resume?: string) => {
      if (!paused) {
        paused = token;
        hear.step({ token, n: 1, tool: "collect", read: 23, total: 160, done: false, about: "" });
        throw { message: "The model disconnected.", resumable: true };
      }
      if (resume !== paused || token === paused) throw "Wrong run";
      hear.step({ token, n: 1, tool: "collect", read: 48, total: 160, done: false, about: "" });
      return new Promise(() => {});
    };
    await store.getState().askHanko("What did I spend?");
  });
  const panel = ask(page);
  await expect(panel.getByText(/23 of 160/).first()).toBeVisible();
  await expect(panel.getByRole("button", { name: "Start over" })).toBeVisible();
  await panel.getByRole("button", { name: "Resume" }).click();
  await expect(panel.getByRole("status")).toContainText("Reading 48 of 160 messages");
  await expect(panel.getByRole("heading", { name: "What did I spend?" })).toHaveCount(1);
  await panel.getByRole("button", { name: "Stop" }).click();
  await expect(panel.getByRole("button", { name: "Resume" })).toHaveCount(0);
});
