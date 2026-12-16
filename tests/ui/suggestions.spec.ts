// Auto-Drafts (plan item 11): a suggested reply under mail from a person.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<boolean>; draft: { html: string } | null } } } };
const set = (page: Page, k: string, v: string) => page.evaluate(([k, v]) => (window as unknown as Win).hankomail.store.getState().setSetting(k, v), [k, v]);

test("suggested replies need previews off, and are chosen in AI & privacy", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-ai&theme=light");
  const select = page.getByRole("button", { name: /Suggested replies/ });
  await expect(select).toBeDisabled();
  await set(page, "ai_preview", "off");
  await expect(select).toBeEnabled();
});

test("with suggestions on, opening mail from a person shows one; Use this reply opens a reply with it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store);
  await set(page, "ai_preview", "off");
  await set(page, "ai_auto_drafts", "focused");
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Nina Park" }).first().click();
  const card = page.getByRole("region", { name: "Suggested reply" });
  await expect(card.getByRole("button", { name: "Use this reply" })).toBeVisible({ timeout: 10_000 });
  await card.getByRole("button", { name: "Use this reply" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().draft?.html ?? "")).toMatch(/<p>/);
  await expect(card).toBeHidden();
});
