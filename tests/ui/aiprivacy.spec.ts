// R5-7: what AI may receive — adding and removing a rule changes ai_never_send; the sample preview sends nothing.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { settings: Record<string, string> } } }; runs: number };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });
const rules = (page: Page) => page.evaluate(() => JSON.parse((window as unknown as Win).hankomail.store.getState().settings.ai_never_send ?? "[]"));

test("ai privacy: adding and removing exclusions changes ai_never_send", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-ai-privacy&theme=light");
  await expect(settings(page).getByRole("heading", { name: "Never send" })).toBeVisible();
  await expect.poll(() => rules(page).then((r) => r.length)).toBe(3);
  const add = async (what: string, value: string, pick: boolean) => {
    await settings(page).getByRole("button", { name: "Add exclusion" }).click();
    const d = page.getByRole("dialog", { name: "Add exclusion" });
    await d.getByRole("button", { name: "What" }).click();
    await page.getByRole("menuitem", { name: what, exact: true }).click();
    if (pick) {
      await d.getByRole("button", { name: /^(Account|Folder)$/ }).click();
      await page.getByRole("menuitem").nth(1).click();
    }
    else await d.getByRole("textbox").fill(value);
    await d.getByRole("button", { name: "Add", exact: true }).click();
  };
  await add("A whole domain", "shop.example", false);
  await expect.poll(() => rules(page)).toContainEqual({ kind: "domain", value: "shop.example" });
  await add("A sender", "boss@corp.example", false);
  await expect.poll(() => rules(page)).toContainEqual({ kind: "sender", value: "boss@corp.example" });
  await add("An account", "", true);
  await add("A folder", "", true);
  await expect.poll(() => rules(page).then((r) => r.filter((x: { kind: string }) => x.kind === "folder").length)).toBeGreaterThan(0);
  const before = (await rules(page)).length;
  await settings(page).getByRole("button", { name: "Remove" }).first().click();
  await expect.poll(() => rules(page).then((r) => r.length)).toBe(before - 1);
});

test("ai privacy: Preview a request shows the review and sends nothing", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-ai-privacy&theme=light");
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.runs = 0;
    w.hankomail.backend.aiRun = async () => void w.runs++;
  });
  await settings(page).getByRole("button", { name: "Preview a request" }).click();
  const review = page.getByRole("dialog", { name: "Review AI request" });
  await expect(review).toBeVisible();
  await review.getByRole("button", { name: "Generate summary" }).click();
  await expect(review).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as Win).runs)).toBe(0);
  await settings(page).getByRole("button", { name: "Request history" }).click();
  await expect(page.getByRole("dialog", { name: "Request history" })).toBeVisible();
});
