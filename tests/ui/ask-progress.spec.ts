import { expect, test } from "@playwright/test";
import { ask, open, type Win } from "./askpage";

test("saved Ask Hanko progress is discoverable, resumes in place and keeps going when closed", async ({ page }) => {
  await open(page);
  await page.evaluate(async () => {
    const { backend, store } = (window as unknown as Win).hankomail;
    store.getState().toggleAsk();
    const step = { n: 1, token: "prior", tool: "collect", phase: "read", about: "", read: 36, saved: 36, total: 160, done: false };
    backend.aiPaused = async () => [{ token: "prior", question: "Which bills?", messageId: null, earlier: [], step }];
    backend.aiAsk = async (_question: string, _scope: number, _earlier: unknown, token: string, hear: { step: (s: object) => void }, resume?: string) => {
      if (resume !== "prior") throw "Unexpected restart";
      hear.step({ ...step, token, read: 48, saved: 48 });
      return new Promise(() => {});
    };
    await store.getState().restoreHanko();
  });
  const panel = ask(page);
  await page.getByRole("button", { name: /Ask Hanko.*paused/i }).click();
  await expect(panel.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "36");
  await expect(panel.getByRole("list", { name: "Question plan" }).locator('[aria-current="step"]')).toHaveText("Read");
  await panel.getByRole("button", { name: "Resume" }).click();
  await expect(panel.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "48");
  await expect(panel.getByText(/saved.*48|48.*saved/i)).toBeVisible();
  await expect(panel.getByText(/^0:0[1-9]$/)).toBeVisible();
  await panel.getByRole("button", { name: "Run in background" }).click();
  await expect(panel).toBeHidden();
  await page.getByRole("button", { name: /Ask Hanko.*48 of 160/ }).click();
  await expect(panel.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "48");
  await panel.getByRole("button", { name: "Stop" }).click();
});

test("the progress panel also opens after switching to a two-pane window", async ({ page }) => {
  await open(page, { width: 900, height: 700 });
  await expect(ask(page)).toBeVisible();
  await expect(page.getByRole("region", { name: "Reading" })).toBeVisible();
  await ask(page).getByRole("button", { name: "Close Ask Hanko" }).click();
  await expect(page.getByRole("region", { name: "Messages" })).toBeVisible();
});
